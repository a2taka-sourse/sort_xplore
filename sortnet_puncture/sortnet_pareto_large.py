"""
24-Hour Pareto (Size, Depth) Hunter for n=25..32 Sorting Networks.
Combines:
  - Exact 0-1 Principle SAT Verifier (CaDiCaL 1.9.5, O(m) vars/clauses, exact for any n)
  - Fast bit-sliced smoke filter (fast_bitverify.fast_smoke_check) with learned counterexample injection
  - Strategy A: Wire-Subset Restricted Sparse-Puncture & Critical-Path SAT Repair (optional depth cap)
  - Strategy B: CEGAR (Exact SAT Oracle) + Equal-Size Blocking-Clause Plateau Walk
  - Strategy C: Frontier-aware basins (70% shallow-basin slack-assisted size reduction,
                30% deep-basin critical-path cut compression)
  - Strategy D: Automatic Lean 4 bv_decide certificate emission on every Pareto hit
"""
from __future__ import annotations

import argparse
import os
import random
import re
import time
from concurrent.futures import ProcessPoolExecutor, as_completed
from typing import Dict, List, Optional, Sequence, Set, Tuple

import numpy as np
from pysat.card import CardEnc, EncType
from pysat.solvers import Cadical195

from fast_bitverify import fast_smoke_check
from sortnet_puncture import compute_depth, emit_lean_sorting_certificate, load_network_from_text

Comp = Tuple[int, int]
Network = List[Comp]

RID_RE = re.compile(r"^N(\d+)L(\d+)D(\d+)$")


def parse_rid(rid: str) -> Optional[Tuple[int, int, int]]:
    """Parse 'N<n>L<size>D<depth>' -> (n, size, depth); None if it does not match."""
    m = RID_RE.match(rid)
    if not m:
        return None
    return int(m.group(1)), int(m.group(2)), int(m.group(3))


def load_full_pareto_frontier(targets_dir: str) -> Dict[int, List[Tuple[int, int]]]:
    """Scan targets_dir for N<n>L<size>D<depth>.txt and return per-n Pareto-minimal (size, depth) points."""
    pts: Dict[int, Set[Tuple[int, int]]] = {}
    if not os.path.isdir(targets_dir):
        return {}
    for fn in os.listdir(targets_dir):
        if not fn.endswith(".txt"):
            continue
        parsed = parse_rid(os.path.splitext(fn)[0])
        if parsed is None:
            continue
        n, size, depth = parsed
        pts.setdefault(n, set()).add((size, depth))
    frontier: Dict[int, List[Tuple[int, int]]] = {}
    for n, s in pts.items():
        keep = [
            (l, d)
            for (l, d) in s
            if not any((l0 <= l and d0 <= d) and (l0, d0) != (l, d) for (l0, d0) in s)
        ]
        frontier[n] = sorted(keep)
    return frontier


def is_strictly_nondominated(frontier: Sequence[Tuple[int, int]], size: int, depth: int) -> bool:
    """True iff no frontier point weakly dominates (size, depth)."""
    return not any(l0 <= size and d0 <= depth for l0, d0 in frontier)


def verify_exact_sat(n: int, net: Sequence[Comp], forbidden_vecs: Optional[Set[int]] = None) -> Optional[int]:
    """
    Exact 0-1 Principle verifier via CaDiCaL 1.9.5.
    Returns None iff `net` sorts ALL 2^n binary inputs (100% mathematically proven).
    Otherwise returns a concrete failing 0-1 input bitmask `x` (0 <= x < 2^n).
    """
    solver = Cadical195()
    # Wire state variables: start with 1..n
    cur = list(range(1, n + 1))
    next_var = n + 1

    for i, j in net:
        vi, vj = cur[i], cur[j]
        lo = next_var
        hi = next_var + 1
        next_var += 2
        # lo <-> (vi AND vj)
        solver.add_clause([-lo, vi])
        solver.add_clause([-lo, vj])
        solver.add_clause([-vi, -vj, lo])
        # hi <-> (vi OR vj)
        solver.add_clause([hi, -vi])
        solver.add_clause([hi, -vj])
        solver.add_clause([vi, vj, -hi])
        cur[i] = lo
        cur[j] = hi

    # Output is unsorted iff exists i in 0..n-2 with cur[i] == 1 and cur[i+1] == 0
    inv_vars = []
    for i in range(n - 1):
        iv = next_var
        next_var += 1
        # iv -> (cur[i] AND NOT cur[i+1])
        solver.add_clause([-iv, cur[i]])
        solver.add_clause([-iv, -cur[i + 1]])
        inv_vars.append(iv)
    solver.add_clause(inv_vars)

    if forbidden_vecs:
        for fv in forbidden_vecs:
            # Block input == fv
            cl = [-(i + 1) if ((fv >> i) & 1) else (i + 1) for i in range(n)]
            solver.add_clause(cl)

    sat = solver.solve()
    if not sat:
        solver.delete()
        return None
    model = set(l for l in solver.get_model() if l > 0)
    x = 0
    for i in range(n):
        if (i + 1) in model:
            x |= 1 << i
    solver.delete()
    return x


def _set_smoke_slot(wires: np.ndarray, n: int, slot: int, x: int) -> None:
    """Write input bitmask x into vector slot `slot` (= word*64 + bit) of a bit-sliced (n, W) array."""
    wi, b = divmod(slot, 64)
    mask = np.uint64(1) << np.uint64(b)
    for i in range(n):
        if (x >> i) & 1:
            wires[i, wi] |= mask
        else:
            wires[i, wi] &= ~mask


def build_smoke_vectors(n: int, num_words: int = 64, seed: int = 12345) -> np.ndarray:
    """Build 64*num_words diverse binary test vectors (uint64 bit-sliced, shape (n, num_words))."""
    rng = np.random.default_rng(seed)
    wires = rng.integers(0, np.iinfo(np.uint64).max, size=(n, num_words), dtype=np.uint64, endpoint=True)
    full = (1 << n) - 1
    specials: List[int] = []
    # all n-1 single adjacent inversions of a sorted vector: 0^p 1 0 1^(n-p-2)
    for p in range(n - 1):
        specials.append((1 << p) | ((full >> (p + 2)) << (p + 2)))
    # all n-2 distance-2 single inversions: 0^p 1 m 0 1^(n-p-3), middle bit m alternates with p
    for p in range(n - 2):
        specials.append((1 << p) | ((p & 1) << (p + 1)) | ((full >> (p + 3)) << (p + 3)))
    # alternating masks 0101... and 1010...
    odd = sum(1 << i for i in range(1, n, 2))
    specials.append(odd)
    specials.append(full ^ odd)
    cap = 64 * min(3, num_words)
    for slot, x in enumerate(specials[:cap]):
        _set_smoke_slot(wires, n, slot, x)
    return wires


def inject_learned_smoke_vec(n: int, smoke_wires: np.ndarray, x: int, cursor: int) -> int:
    """
    Store a learned counterexample x into a rotating slot of the random region (words 3.., or the last
    word if there are <= 3 words), never touching the structured vectors. Returns the next cursor.
    """
    words = smoke_wires.shape[1]
    start_word = 3 if words > 3 else words - 1
    region = (words - start_word) * 64
    slot = start_word * 64 + (cursor % region)
    _set_smoke_slot(smoke_wires, n, slot, x)
    return (cursor + 1) % region


def eval_net_on_vec(net: Sequence[Comp], x: int) -> int:
    for i, j in net:
        bi = (x >> i) & 1
        bj = (x >> j) & 1
        if bi > bj:
            x ^= (1 << i) | (1 << j)
    return x


def is_sorted_int(n: int, x: int) -> bool:
    return ((x & ~(x >> 1)) & ((1 << (n - 1)) - 1)) == 0


def comparator_slacks(n: int, net: Sequence[Comp]) -> List[int]:
    """Per-comparator depth slack (0 = on a longest critical path)."""
    m = len(net)
    wd = [0] * n
    fd = [0] * m
    for idx, (i, j) in enumerate(net):
        d = max(wd[i], wd[j]) + 1
        fd[idx] = d
        wd[i] = wd[j] = d
    max_d = max(fd) if fd else 0
    wt = [0] * n
    tail = [0] * m
    for idx in range(m - 1, -1, -1):
        i, j = net[idx]
        t = max(wt[i], wt[j]) + 1
        tail[idx] = t
        wt[i] = wt[j] = t
    return [max_d - (fd[idx] + tail[idx] - 1) for idx in range(m)]


def critical_path_indices(n: int, net: Sequence[Comp]) -> List[int]:
    """Return comparator indices lying on any longest critical path (depth-defining)."""
    return [idx for idx, s in enumerate(comparator_slacks(n, net)) if s == 0]


def critical_path_weights(n: int, net: Sequence[Comp]) -> List[float]:
    """Sampling weight per comparator for mode='critical': critical comps ~1, decaying with slack."""
    return [1.0 / (1.0 + s) ** 2 + 0.02 for s in comparator_slacks(n, net)]


def sample_puncture_large(
    n: int,
    net: Sequence[Comp],
    k: int,
    rng: random.Random,
    mode: str = "wire_coupled",
    max_active_wires: int = 15,
) -> Tuple[List[int], List[int]]:
    """
    Sample k comparator indices to puncture, keeping the touched wire set W compact (<= max_active_wires).
    Modes:
      - 'wire_coupled': non-contiguous sparse puncture sharing wires
      - 'critical': weighted toward the longest critical path (for depth reduction)
      - 'slack': weighted toward high-slack comparators (for size reduction at fixed depth)
      - 'window': contiguous window in the second half (high-flexibility tail)
    """
    m = len(net)
    if mode == "window":
        start = rng.randrange(max(0, m // 3), max(1, m - k))
        idxs = list(range(start, start + k))
        wires = sorted({w for idx in idxs for w in net[idx]})
        if len(wires) <= max_active_wires:
            return idxs, wires

    weights: Optional[List[float]] = None
    if mode == "critical":
        weights = critical_path_weights(n, net)
    elif mode == "slack":
        weights = [1.0 + s for s in comparator_slacks(n, net)]

    if weights is not None:
        seed_idx = rng.choices(range(m), weights=weights)[0]
    else:
        seed_idx = rng.randrange(m)

    chosen = [seed_idx]
    chosen_set = {seed_idx}
    active_wires: Set[int] = set(net[seed_idx])

    # Candidate pool: comparators near seed_idx (within +/- 45 positions) sharing at least 1 wire
    lo_pos = max(0, seed_idx - 45)
    hi_pos = min(m, seed_idx + 45)
    for _ in range(k - 1):
        cands = [
            idx
            for idx in range(lo_pos, hi_pos)
            if idx not in chosen_set
            and (net[idx][0] in active_wires or net[idx][1] in active_wires)
            and len(active_wires | {net[idx][0], net[idx][1]}) <= max_active_wires
        ]
        if not cands:
            cands = [
                idx
                for idx in range(lo_pos, hi_pos)
                if idx not in chosen_set
                and len(active_wires | {net[idx][0], net[idx][1]}) <= max_active_wires
            ]
        if not cands:
            break
        if weights is not None:
            pick = rng.choices(cands, weights=[weights[c] for c in cands])[0]
        else:
            pick = rng.choice(cands)
        chosen.append(pick)
        chosen_set.add(pick)
        active_wires.update(net[pick])

    chosen.sort()
    return chosen, sorted(active_wires)


def prune_redundant_exact(n: int, net: Network, smoke_wires: np.ndarray) -> Network:
    """Remove any comparator whose deletion still passes exact SAT 0-1 verification."""
    cur = list(net)
    idx = len(cur) - 1
    while idx >= 0:
        cand = cur[:idx] + cur[idx + 1 :]
        if fast_smoke_check(n, cand, smoke_wires) is None:
            if verify_exact_sat(n, cand) is None:
                cur = cand
        idx -= 1
    return cur


def repair_puncture_large_sat(
    n: int,
    net: Sequence[Comp],
    puncture_idxs: Sequence[int],
    active_wires: Sequence[int],
    num_slots: int,
    smoke_wires: np.ndarray,
    block_exact_old: bool = False,
    conf_budget: int = 12000,
    max_cegar_iters: int = 40,
    time_limit_s: float = 4.0,
    rng: Optional[random.Random] = None,
    max_depth_cap: Optional[int] = None,
    block_multiset_old: bool = False,
    smoke_cursor: Optional[List[int]] = None,
) -> Optional[Network]:
    """
    Wire-Subset Restricted Sparse-Puncture SAT Repair using Exact CaDiCaL 0-1 Oracle.
    Replaces `len(puncture_idxs)` punctured comparators with `num_slots` comparators
    chosen from pairs over `active_wires`.

    rng: used to pick which punctured index is dropped when num_slots == k-1.
    max_depth_cap: if given, the repaired network must have depth <= cap (encoded with monotone unary
        wire-arrival literals dep_ge[w][d]).
    block_multiset_old: forbid choosing exactly the original set of punctured comparators (num_slots == k).
    smoke_cursor: optional one-element list holding the rotating index for learned smoke vectors.
    """
    t0 = time.perf_counter()
    k = len(puncture_idxs)
    if num_slots <= 0 or len(active_wires) < 2:
        return None
    rng = rng if rng is not None else random

    # Allowed comparator pairs restricted to active_wires (huge CNF compression!)
    pairs: List[Comp] = []
    aw = sorted(active_wires)
    for a_i in range(len(aw)):
        for b_i in range(a_i + 1, len(aw)):
            pairs.append((aw[a_i], aw[b_i]))
    P = len(pairs)
    pair_to_idx = {p: idx for idx, p in enumerate(pairs)}

    # Slot positions: when exactly one comparator is removed, drop a RANDOM punctured index.
    punc_set = set(puncture_idxs)
    if num_slots == k - 1:
        drop = rng.choice(list(puncture_idxs))
        slot_positions = sorted(p for p in puncture_idxs if p != drop)
    else:
        slot_positions = sorted(puncture_idxs)[:num_slots]
    slot_pos_map = {pos: s_idx for s_idx, pos in enumerate(slot_positions)}

    # Fast depth pre-filter: adding comparators never lowers depth, so skeleton depth is a lower bound.
    skel_only = [c for idx, c in enumerate(net) if idx not in punc_set]
    if max_depth_cap is not None and compute_depth(n, skel_only) > max_depth_cap:
        return None

    # Sequence of steps: ('fixed', (i, j)) or ('slot', s_idx)
    steps: List[Tuple[str, object]] = []
    for idx, comp in enumerate(net):
        if idx in slot_pos_map:
            steps.append(("slot", slot_pos_map[idx]))
        elif idx in punc_set:
            continue  # Removed comparator!
        else:
            steps.append(("fixed", comp))

    # Split steps into prefix (before first slot), middle (first slot..last slot), suffix (after last slot)
    slot_step_idxs = [i for i, st in enumerate(steps) if st[0] == "slot"]
    first_s, last_s = slot_step_idxs[0], slot_step_idxs[-1]
    prefix_comps: List[Comp] = [st[1] for st in steps[:first_s]]  # type: ignore
    mid_steps = steps[first_s : last_s + 1]
    suffix_comps: List[Comp] = [st[1] for st in steps[last_s + 1 :]]  # type: ignore

    solver = Cadical195()
    next_var = 1

    def new_var() -> int:
        nonlocal next_var
        v = next_var
        next_var += 1
        return v

    # Decision variables: sel[s][p_idx] = slot s chooses pairs[p_idx]
    sel: List[List[int]] = [[new_var() for _ in range(P)] for _ in range(num_slots)]
    for s in range(num_slots):
        # Exactly one pair per slot: at-least-one clause + sequential-counter at-most-one
        solver.add_clause(sel[s])
        amo = CardEnc.atmost(lits=sel[s], bound=1, top_id=next_var - 1, encoding=EncType.seqcounter)
        for cl in amo.clauses:
            solver.add_clause(cl)
        next_var = max(next_var, amo.nv + 1)

    # touched[s][w] <-> slot s uses wire w (created once; exact in both directions)
    touched: List[Dict[int, int]] = []
    for s in range(num_slots):
        tw = {w: new_var() for w in aw}
        for p_idx, (i, j) in enumerate(pairs):
            solver.add_clause([-sel[s][p_idx], tw[i]])
            solver.add_clause([-sel[s][p_idx], tw[j]])
        for w in aw:
            solver.add_clause([-tw[w]] + [sel[s][p_idx] for p_idx, (i, j) in enumerate(pairs) if w in (i, j)])
        touched.append(tw)

    if block_exact_old and num_slots == k:
        old_lits = []
        for s, pos in enumerate(slot_positions):
            oc = net[pos]
            if oc in pair_to_idx:
                old_lits.append(-sel[s][pair_to_idx[oc]])
        if len(old_lits) == num_slots:
            solver.add_clause(old_lits)

    if block_multiset_old and num_slots == k:
        old_set = {net[idx] for idx in puncture_idxs}
        if all(c in pair_to_idx for c in old_set):
            used_neg = []
            for c in old_set:
                u = new_var()
                for s in range(num_slots):
                    solver.add_clause([-sel[s][pair_to_idx[c]], u])  # chosen anywhere -> u
                used_neg.append(-u)
            solver.add_clause(used_neg)  # not every original comparator is chosen

    # ---- Depth cap: monotone unary wire-arrival literals dep_ge[w][d] (d=1..cap, index 0 unused) ----
    if max_depth_cap is not None:
        cap = int(max_depth_cap)
        if cap < 1:
            solver.delete()
            return None

        def neg(l):
            return (not l) if isinstance(l, bool) else -l

        def addc(*lits) -> None:
            out = []
            for l in lits:
                if l is True:
                    return
                if l is False:
                    continue
                out.append(l)
            solver.add_clause(out)

        def const_dep(c: int) -> list:
            return [None] + [d <= c for d in range(1, cap + 1)]

        def dep_or(a: list, b: list) -> list:
            out: list = [None, True]
            for d in range(2, cap + 1):
                x, y = a[d - 1], b[d - 1]
                if x is True or y is True:
                    out.append(True)
                elif x is False:
                    out.append(y)
                elif y is False or x == y:
                    out.append(x)
                else:
                    o = new_var()
                    solver.add_clause([-x, o])
                    solver.add_clause([-y, o])
                    out.append(o)
            return out

        wd = [0] * n
        for i, j in prefix_comps:
            wd[i] = wd[j] = max(wd[i], wd[j]) + 1
        dep_ge: List[list] = [const_dep(wd[w]) for w in range(n)]

        def depth_fixed(i: int, j: int) -> None:
            addc(neg(dep_ge[i][cap]))
            addc(neg(dep_ge[j][cap]))
            out = dep_or(dep_ge[i], dep_ge[j])
            dep_ge[i] = out
            dep_ge[j] = out

        for kind, payload in mid_steps:
            if kind == "fixed":
                depth_fixed(*payload)  # type: ignore
            else:
                s_idx = payload  # type: ignore
                nd = {w: [None] + [new_var() for _ in range(cap)] for w in aw}
                for w in aw:
                    for d in range(1, cap + 1):
                        # untouched wire keeps its arrival depth
                        addc(touched[s_idx][w], neg(dep_ge[w][d]), nd[w][d])
                for p_idx, (i, j) in enumerate(pairs):
                    sv = sel[s_idx][p_idx]
                    addc(-sv, neg(dep_ge[i][cap]))
                    addc(-sv, neg(dep_ge[j][cap]))
                    for w in (i, j):
                        addc(-sv, nd[w][1])
                        for d in range(2, cap + 1):
                            addc(-sv, neg(dep_ge[i][d - 1]), nd[w][d])
                            addc(-sv, neg(dep_ge[j][d - 1]), nd[w][d])
                for w in aw:
                    dep_ge[w] = nd[w]
        for i, j in suffix_comps:
            depth_fixed(i, j)

    def encode_cegar_vector(x: int) -> None:
        # Propagate x through prefix_comps deterministically!
        x_pre = eval_net_on_vec(prefix_comps, x)
        # Wire vars at start of mid_steps: constant literals!
        # Represent each wire as (is_const, val_or_var)
        cur_state: List[Tuple[bool, int]] = [(True, (x_pre >> i) & 1) for i in range(n)]

        def materialize(w_idx: int) -> int:
            is_c, val = cur_state[w_idx]
            if not is_c:
                return val
            v = new_var()
            solver.add_clause([v] if val else [-v])
            cur_state[w_idx] = (False, v)
            return v

        def fixed_comp(i: int, j: int) -> None:
            ci, vi = cur_state[i]
            cj, vj = cur_state[j]
            if ci and cj:
                cur_state[i] = (True, vi & vj)
                cur_state[j] = (True, vi | vj)
            else:
                ui = materialize(i)
                uj = materialize(j)
                lo, hi = new_var(), new_var()
                solver.add_clause([-lo, ui])
                solver.add_clause([-lo, uj])
                solver.add_clause([-ui, -uj, lo])
                solver.add_clause([hi, -ui])
                solver.add_clause([hi, -uj])
                solver.add_clause([ui, uj, -hi])
                cur_state[i] = (False, lo)
                cur_state[j] = (False, hi)

        for kind, payload in mid_steps:
            if kind == "fixed":
                i, j = payload  # type: ignore
                fixed_comp(i, j)
            else:
                s_idx: int = payload  # type: ignore
                # Only wires in `aw` can change at this slot!
                old_vars = {w: materialize(w) for w in aw}
                new_vars = {w: new_var() for w in aw}
                for w in aw:
                    # 2 ternary clauses per wire: untouched wires pass through unchanged
                    t = touched[s_idx][w]
                    solver.add_clause([t, -old_vars[w], new_vars[w]])
                    solver.add_clause([t, old_vars[w], -new_vars[w]])
                for p_idx, (i, j) in enumerate(pairs):
                    sv = sel[s_idx][p_idx]
                    # For (i, j): lo = min, hi = max
                    ui, uj = old_vars[i], old_vars[j]
                    ni, nj = new_vars[i], new_vars[j]
                    solver.add_clause([-sv, -ni, ui])
                    solver.add_clause([-sv, -ni, uj])
                    solver.add_clause([-sv, -ui, -uj, ni])
                    solver.add_clause([-sv, nj, -ui])
                    solver.add_clause([-sv, nj, -uj])
                    solver.add_clause([-sv, ui, uj, -nj])
                for w in aw:
                    cur_state[w] = (False, new_vars[w])

        # Propagate through suffix_comps
        for i, j in suffix_comps:
            fixed_comp(i, j)

        # Final output must equal sorted(x)
        ones = x.bit_count()
        zeros = n - ones
        for i in range(n):
            target = 1 if i >= zeros else 0
            is_c, val = cur_state[i]
            if is_c:
                if val != target:
                    solver.add_clause([])  # Immediate UNSAT
                    return
            else:
                solver.add_clause([val] if target else [-val])

    def learn(cex_x: int) -> None:
        if smoke_cursor is not None:
            smoke_cursor[0] = inject_learned_smoke_vec(n, smoke_wires, cex_x, smoke_cursor[0])

    # Initial seed counterexamples: find failing inputs of the skeleton with punctured holes deleted
    encoded: Set[int] = set()
    for _ in range(4):
        cex = verify_exact_sat(n, skel_only, forbidden_vecs=encoded)
        if cex is None:
            # Already valid with ALL k comparators deleted!!
            solver.delete()
            return skel_only
        learn(cex)
        encode_cegar_vector(cex)
        encoded.add(cex)

    for _ in range(max_cegar_iters):
        if time.perf_counter() - t0 > time_limit_s:
            solver.delete()
            return None
        solver.conf_budget(conf_budget)
        res = solver.solve_limited(expect_interrupt=True)
        if res is not True:
            solver.delete()
            return None

        model = set(l for l in solver.get_model() if l > 0)
        chosen_comps: List[Comp] = []
        for s in range(num_slots):
            for p_idx, v in enumerate(sel[s]):
                if v in model:
                    chosen_comps.append(pairs[p_idx])
                    break

        # Reconstruct candidate network
        cand: Network = []
        for kind, payload in steps:
            if kind == "fixed":
                cand.append(payload)  # type: ignore
            else:
                cand.append(chosen_comps[payload])  # type: ignore

        # Fast smoke check first, then Exact SAT 0-1 verification!
        cex = fast_smoke_check(n, cand, smoke_wires)
        if cex is None:
            cex = verify_exact_sat(n, cand)
            if cex is None:
                solver.delete()
                if max_depth_cap is not None and compute_depth(n, cand) > max_depth_cap:
                    return None
                return cand
            learn(cex)
        if cex in encoded:
            solver.delete()
            return None
        encode_cegar_vector(cex)
        encoded.add(cex)

    solver.delete()
    return None


def try_save_hit(
    n: int,
    rid: str,
    net: Sequence[Comp],
    seed: int,
    hit_dir: str,
    frontier_n: List[Tuple[int, int]],
    tag: str = "PARETO",
) -> bool:
    """Save to hit_dir ONLY IF strictly nondominated AND a fresh exact SAT verification passes."""
    size = len(net)
    depth = compute_depth(n, net)
    if not is_strictly_nondominated(frontier_n, size, depth):
        return False
    if verify_exact_sat(n, net) is not None:  # fresh Cadical195 solver inside
        print(f"[warn {rid}] candidate ({size},{depth}) failed fresh exact verification; not saved", flush=True)
        return False
    os.makedirs(hit_dir, exist_ok=True)
    base_name = f"HIT_{rid}_L{size}_D{depth}_s{seed}"
    txt_path = os.path.join(hit_dir, base_name + ".txt")
    lean_path = os.path.join(hit_dir, base_name + ".lean")
    with open(txt_path, "w", encoding="utf-8") as f:
        for a, b in net:
            f.write(f"({a}, {b})\n")
    cert = emit_lean_sorting_certificate(n, list(net), name=f"hit_{rid}_L{size}_D{depth}")
    with open(lean_path, "w", encoding="utf-8") as f:
        f.write(cert)
    frontier_n.append((size, depth))
    print(f"*** {tag} HIT [{rid}] -> ({size},{depth}) saved {txt_path} ***", flush=True)
    return True


def _load_partner_net(n: int, targets_dir: str, pt: Tuple[int, int]) -> Optional[Network]:
    path = os.path.join(targets_dir, f"N{n}L{pt[0]}D{pt[1]}.txt")
    try:
        with open(path, "r", encoding="utf-8") as f:
            net = load_network_from_text(f.read())
        if verify_exact_sat(n, net) is not None:
            return None
        return list(net)
    except Exception:
        return None


def worker_hunt(
    target_path: str,
    rid: str,
    n: int,
    k_choices: List[int],
    time_limit_s: float,
    hit_dir: str,
    seed: int,
    frontier_n: Optional[List[Tuple[int, int]]] = None,
) -> Dict[str, object]:
    rng = random.Random(seed)
    parsed = parse_rid(rid)
    if parsed is not None:
        n = parsed[0]
    with open(target_path, "r", encoding="utf-8") as f:
        init_net = load_network_from_text(f.read())

    # Sanity-check initial network with Exact SAT Verifier
    assert verify_exact_sat(n, init_net) is None, f"Initial network {rid} failed exact SAT verification!"
    init_size = len(init_net)
    init_depth = compute_depth(n, init_net)
    smoke_wires = build_smoke_vectors(n, num_words=64, seed=seed)
    cursor = [0]

    frontier_n = list(frontier_n) if frontier_n is not None else []
    if not any(l0 <= init_size and d0 <= init_depth for l0, d0 in frontier_n):
        frontier_n.append((init_size, init_depth))

    # Auto-detect deeper / shallower partners (closest in depth) on the frontier
    targets_dir = os.path.dirname(target_path) or "."
    deeper_cands = [p for p in frontier_n if p[1] > init_depth and p[0] < init_size]
    shallower_cands = [p for p in frontier_n if p[1] < init_depth and p[0] > init_size]
    deeper = min(deeper_cands, key=lambda p: (p[1], p[0])) if deeper_cands else None
    shallower = min(shallower_cands, key=lambda p: (-p[1], p[0])) if shallower_cands else None

    shallow_net: Network = list(init_net)
    deep_net: Network = list(init_net)
    role = "solo"
    if deeper is not None:
        pn = _load_partner_net(n, targets_dir, deeper)
        if pn is not None:
            deep_net = pn
            role = f"shallow(partner deeper={deeper})"
    if role == "solo" and shallower is not None:
        pn = _load_partner_net(n, targets_dir, shallower)
        if pn is not None:
            shallow_net = pn
            role = f"deep(partner shallower={shallower})"

    best_size = init_size
    best_depth = init_depth
    t0 = time.perf_counter()
    trials = 0
    plateau_moves = 0
    hits = 0
    stagnant = 0

    print(f"[start {rid}] n={n}, init=({init_size}, {init_depth}), seed={seed}, role={role}", flush=True)

    while time.perf_counter() - t0 < time_limit_s:
        trials += 1
        k = rng.choice(k_choices)

        if rng.random() < 0.7:
            # ---- 70%: shallow-basin slack-assisted size reduction (depth held at current) ----
            d_cap = compute_depth(n, shallow_net)
            mode = rng.choices(["slack", "wire_coupled"], weights=[0.8, 0.2])[0]
            punc, aw = sample_puncture_large(n, shallow_net, k, rng, mode=mode, max_active_wires=15)
            if len(punc) < 3:
                continue
            repaired = repair_puncture_large_sat(
                n,
                shallow_net,
                punc,
                aw,
                num_slots=len(punc) - 1,
                smoke_wires=smoke_wires,
                block_exact_old=False,
                conf_budget=10000,
                time_limit_s=3.0,
                rng=rng,
                max_depth_cap=d_cap,
                smoke_cursor=cursor,
            )
            if repaired is not None:
                repaired = prune_redundant_exact(n, repaired, smoke_wires)
                shallow_net = repaired
                stagnant = 0
                best_size = min(best_size, len(repaired))
                if try_save_hit(n, rid, repaired, seed, hit_dir, frontier_n, "PARETO"):
                    hits += 1
            else:
                stagnant += 1
                # Strategy B: equal-size plateau walk along the critical path
                if stagnant >= 4:
                    punc_p, aw_p = sample_puncture_large(
                        n, shallow_net, min(6, k), rng, mode="critical", max_active_wires=16
                    )
                    if len(punc_p) >= 3:
                        plat = repair_puncture_large_sat(
                            n,
                            shallow_net,
                            punc_p,
                            aw_p,
                            num_slots=len(punc_p),
                            smoke_wires=smoke_wires,
                            block_multiset_old=True,
                            conf_budget=8000,
                            time_limit_s=2.0,
                            rng=rng,
                            max_depth_cap=d_cap,
                            smoke_cursor=cursor,
                        )
                        if plat is not None:
                            plat = prune_redundant_exact(n, plat, smoke_wires)
                            if len(plat) <= len(shallow_net) and compute_depth(n, plat) <= d_cap:
                                shallow_net = plat
                                plateau_moves += 1
                                stagnant = 0
                                best_size = min(best_size, len(plat))
                                if try_save_hit(n, rid, plat, seed, hit_dir, frontier_n, "PLATEAU PARETO"):
                                    hits += 1
        else:
            # ---- 30%: deep-basin critical-path cut compression (depth - 1) ----
            d_deep = compute_depth(n, deep_net)
            if d_deep <= 1:
                continue
            punc, aw = sample_puncture_large(n, deep_net, k, rng, mode="critical", max_active_wires=16)
            if len(punc) < 3:
                continue
            slots = len(punc) - 1 if rng.random() < 0.3 else len(punc)
            repaired = repair_puncture_large_sat(
                n,
                deep_net,
                punc,
                aw,
                num_slots=slots,
                smoke_wires=smoke_wires,
                block_multiset_old=(slots == len(punc)),
                conf_budget=10000,
                time_limit_s=3.0,
                rng=rng,
                max_depth_cap=d_deep - 1,
                smoke_cursor=cursor,
            )
            if repaired is not None:
                repaired = prune_redundant_exact(n, repaired, smoke_wires)
                deep_net = repaired
                best_depth = min(best_depth, compute_depth(n, repaired))
                if try_save_hit(n, rid, repaired, seed, hit_dir, frontier_n, "PARETO"):
                    hits += 1

        if trials % 50 == 0:
            print(
                f"[prog {rid}] trials={trials} shallow=({len(shallow_net)},{compute_depth(n, shallow_net)}) "
                f"deep=({len(deep_net)},{compute_depth(n, deep_net)}) "
                f"best=({best_size},{best_depth}) plateau={plateau_moves} hits={hits} elapsed={time.perf_counter()-t0:.0f}s",
                flush=True,
            )

    return {
        "rid": rid,
        "init": (init_size, init_depth),
        "best": (best_size, best_depth),
        "trials": trials,
        "plateau": plateau_moves,
        "hits": hits,
    }


def main() -> None:
    ap = argparse.ArgumentParser(description="24h Pareto (Size, Depth) Hunter for n=25..32")
    ap.add_argument("--targets-dir", type=str, default="targets_25_32")
    ap.add_argument("--targets", type=str, nargs="*", default=None, help="Specific target IDs (e.g. N27L147D16)")
    ap.add_argument("--workers", type=int, default=4)
    ap.add_argument("--time-limit", type=float, default=86400.0)
    ap.add_argument("--hit-dir", type=str, default="hits")
    ap.add_argument("--k-choices", type=int, nargs="+", default=[6, 7, 8, 9, 10])
    ap.add_argument("--seed", type=int, default=2026)
    args = ap.parse_args()

    files = sorted(f for f in os.listdir(args.targets_dir) if f.endswith(".txt"))
    if args.targets:
        want = set(args.targets)
        files = [f for f in files if os.path.splitext(f)[0] in want]

    frontier = load_full_pareto_frontier(args.targets_dir)

    jobs = []
    for idx, fn in enumerate(files):
        rid = os.path.splitext(fn)[0]
        parsed = parse_rid(rid)
        if parsed is None:
            print(f"[skip] {fn}: name does not match ^N(\\d+)L(\\d+)D(\\d+)$", flush=True)
            continue
        n = parsed[0]
        jobs.append(
            (
                os.path.join(args.targets_dir, fn),
                rid,
                n,
                args.k_choices,
                args.time_limit,
                args.hit_dir,
                args.seed + idx * 101,
                list(frontier.get(n, [])),
            )
        )

    print(f"[launch] {len(jobs)} targets on {args.workers} workers, time_limit={args.time_limit:.0f}s", flush=True)
    if args.workers <= 1 or len(jobs) == 1:
        for j in jobs:
            res = worker_hunt(*j)
            print("[done]", res, flush=True)
    else:
        with ProcessPoolExecutor(max_workers=args.workers) as ex:
            futs = [ex.submit(worker_hunt, *j) for j in jobs]
            for fut in as_completed(futs):
                print("[done]", fut.result(), flush=True)


if __name__ == "__main__":
    main()
