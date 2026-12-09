"""
sortnet-puncture:
  - Strategy A: Wire-Coupled Sparse-Puncture Asymmetric SAT Repair (T31 + T04)
  - Strategy B: CEGAR Bit-Parallel 64-bit Counterexample Loop (M05 + T23)
              + Equal-Size Plateau Walk / Perturbation (T18)
  - Strategy D: Lean 4 `bv_decide` Certificate Emitter

Uses CaDiCaL 1.9.5 via PySAT (incremental SAT) and 64-bit NumPy bit-slicing
for exact 0-1 principle verification.
"""
from __future__ import annotations

import argparse
import itertools
import os
import random
import time
from concurrent.futures import ProcessPoolExecutor, as_completed
from typing import List, Optional, Sequence, Tuple

import numpy as np
from pysat.card import CardEnc, EncType
from pysat.solvers import Cadical195

from networks import Comparator, Network, batcher_odd_even_network, load_network_from_text

try:  # C-accelerated (libfastbit.so) with its own NumPy fallback
    from fast_bitverify import fast_verify_bitsliced as _fast_verify_bitsliced
except Exception:  # pragma: no cover - module missing/broken
    _fast_verify_bitsliced = None

CONF_BUDGET = 15000       # CaDiCaL conflict budget per solve_limited() call
MAX_ACTIVE_WIRES = 13     # cap on the wire subset a repair may use
DD_N, DD_LEN = 17, 71     # defect-descent burst applies to n=17, 71 CEs
DD_EVERY = 15             # ... every this many stagnant trials
DD_STEPS = 25             # k=5 (70->70) repair steps per burst


# ---------------------------------------------------------------------------
# 1. Exact 64-bit Bit-Parallel 0-1 Verifier (NumPy uint64 lanes)
# ---------------------------------------------------------------------------

def build_all_binary_inputs_bitsliced(n: int) -> np.ndarray:
    total = 1 << n
    num_words = (total + 63) // 64
    wires = np.zeros((n, num_words), dtype=np.uint64)

    for w in range(min(n, 6)):
        mask = np.uint64(0)
        for b in range(64):
            if (b >> w) & 1:
                mask |= np.uint64(1) << np.uint64(b)
        wires[w, :] = mask

    if n > 6:
        word_ids = np.arange(num_words, dtype=np.uint64)
        for w in range(6, n):
            bit_set = ((word_ids >> np.uint64(w - 6)) & np.uint64(1)) != 0
            wires[w, bit_set] = np.uint64(0xFFFFFFFFFFFFFFFF)

    return wires


def verify_network_bitsliced(
    n: int,
    net: Sequence[Comparator],
    base_wires: np.ndarray,
    max_counterexamples: int = 8,
) -> List[int]:
    wires = base_wires.copy()
    for i, j in net:
        lo = wires[i] & wires[j]
        hi = wires[i] | wires[j]
        wires[i] = lo
        wires[j] = hi

    bad_mask = np.zeros(wires.shape[1], dtype=np.uint64)
    for w in range(n - 1):
        bad_mask |= wires[w] & (~wires[w + 1])

    total = 1 << n
    if total < 64:
        valid_bits = (np.uint64(1) << np.uint64(total)) - np.uint64(1)
        bad_mask[0] &= valid_bits

    bad_words = np.flatnonzero(bad_mask)
    if bad_words.size == 0:
        return []

    cex: List[int] = []
    for wi in bad_words:
        word = int(bad_mask[wi])
        while word and len(cex) < max_counterexamples:
            lsb = word & -word
            bit_pos = lsb.bit_length() - 1
            cex.append(int(wi) * 64 + bit_pos)
            word ^= lsb
        if len(cex) >= max_counterexamples:
            break
    return cex


def verify_bits(
    n: int,
    net: Sequence[Comparator],
    base_wires: np.ndarray,
    max_counterexamples: int = 8,
) -> List[int]:
    """fast_verify_bitsliced (C or NumPy) with fallback to verify_network_bitsliced."""
    if _fast_verify_bitsliced is None:
        return verify_network_bitsliced(n, net, base_wires, max_counterexamples)
    total = 1 << n
    vlb = total if total < 64 else 0
    return _fast_verify_bitsliced(n, net, base_wires, max_counterexamples, vlb)


def verify_network_scalar_crosscheck(n: int, net: Sequence[Comparator], max_n: int = 20) -> bool:
    """Independent pure-Python scalar check over all 2^n inputs (skipped, i.e. True, if n > max_n)."""
    if n > max_n:
        return True
    for x in range(1 << n):
        v = x
        for i, j in net:
            bi = (v >> i) & 1
            bj = (v >> j) & 1
            if bi > bj:
                v ^= (1 << i) | (1 << j)
        # Sorted: low bits 0..zeros-1 are 0, high bits zeros..n-1 are 1.
        ones = v.bit_count()
        expected = ((1 << ones) - 1) << (n - ones)
        if v != expected:
            return False
    return True


def verify_network_exact_sat(n: int, net: Sequence[Comparator]) -> bool:
    """Exact check: UNSAT of 'some output pair is out of order' over symbolic inputs."""
    cur = list(range(1, n + 1))
    nv = n
    clauses: List[List[int]] = []
    for i, j in net:
        a, b = cur[i], cur[j]
        nv += 2
        lo, hi = nv - 1, nv
        clauses += [[-lo, a], [-lo, b], [lo, -a, -b], [-a, hi], [-b, hi], [-hi, a, b]]
        cur[i], cur[j] = lo, hi
    # violation: some w with out[w]=1 and out[w+1]=0
    sel = []
    for w in range(n - 1):
        nv += 1
        sel.append(nv)
        clauses += [[-nv, cur[w]], [-nv, -cur[w + 1]]]
    clauses.append(sel)
    with Cadical195(bootstrap_with=clauses) as s:
        return not s.solve()


def independent_verify(n: int, net: Sequence[Comparator]) -> bool:
    """Scalar check for n <= 20, exact SAT check beyond."""
    if n <= 20:
        return verify_network_scalar_crosscheck(n, net, max_n=20)
    return verify_network_exact_sat(n, net)


def prune_redundant_comparators(
    n: int, net: Network, base_wires: np.ndarray
) -> Network:
    wires = base_wires.copy()
    pruned: Network = []
    for i, j in net:
        lo = wires[i] & wires[j]
        hi = wires[i] | wires[j]
        if np.any(wires[i] & (~wires[j])):
            wires[i] = lo
            wires[j] = hi
            pruned.append((i, j))
    return pruned


def compute_depth(n: int, net: Sequence[Comparator]) -> int:
    wire_d = [0] * n
    for i, j in net:
        d = max(wire_d[i], wire_d[j]) + 1
        wire_d[i] = d
        wire_d[j] = d
    return max(wire_d) if wire_d else 0


# ---------------------------------------------------------------------------
# 2. Sparse-Puncture Asymmetric SAT Repair (CEGAR + CaDiCaL 1.9.5)
# ---------------------------------------------------------------------------

def sparse_puncture_sat_repair(
    n: int,
    net: Network,
    puncture_indices: Sequence[int],
    repair_positions: Sequence[int],
    base_wires: np.ndarray,
    forbid_exact: Optional[Sequence[Comparator]] = None,
    max_cegar_iters: int = 80,
    cex_batch: int = 8,
    seed_cex_count: int = 16,
    active_wires: Optional[Sequence[int]] = None,
    conf_budget: int = CONF_BUDGET,
    seed_vectors: Optional[Sequence[int]] = None,
    improve_over: Optional[int] = None,
) -> Optional[Network]:
    """
    Replace `puncture_indices` by holes (at `repair_positions`) and SAT-search the holes.

    active_wires: holes may only use comparators among these wires (<= MAX_ACTIVE_WIRES);
        every other wire is a pure frame (nxt == cur, no variables).
    forbid_exact: blocks every assignment of the holes that equals this comparator
        multiset (any order), used by the plateau walk.
    conf_budget: CaDiCaL conflict budget per solve (solve_limited); exhausted => give up.
    seed_vectors / improve_over: defect-descent mode. The CEGAR loop is seeded with these
        failing inputs (instead of the skeleton's), and returns the first candidate that is
        either fully sorting or has strictly fewer than `improve_over` failing inputs.
    """
    punc_set = set(puncture_indices)
    skeleton: List[Optional[Comparator]] = [
        comp for idx, comp in enumerate(net) if idx not in punc_set
    ]

    template: List[Optional[Comparator]] = list(skeleton)
    for pos in sorted(repair_positions):
        template.insert(pos, None)

    hole_steps = [t for t, c in enumerate(template) if c is None]
    r = len(hole_steps)
    first_hole = hole_steps[0]

    if active_wires is not None:
        act = sorted(set(active_wires))
        if len(act) > MAX_ACTIVE_WIRES:
            raise ValueError(f"active_wires has {len(act)} > {MAX_ACTIVE_WIRES} wires")
    else:
        act = list(range(n))
    act_set = set(act)

    broken_net = [c for c in skeleton if c is not None]
    defect_mode = improve_over is not None
    if defect_mode:
        initial_cex = list(seed_vectors or [])[:seed_cex_count]
    else:
        initial_cex = verify_bits(n, broken_net, base_wires, max_counterexamples=seed_cex_count)
        if not initial_cex:
            return broken_net
    if not initial_cex:
        return None

    next_var = 1

    def new_var() -> int:
        nonlocal next_var
        v = next_var
        next_var += 1
        return v

    pairs: List[Comparator] = [(i, j) for i in act for j in act if i < j]
    pair_to_idx = {p: idx for idx, p in enumerate(pairs)}
    num_pairs = len(pairs)
    if num_pairs == 0:
        return None

    g_vars: List[List[int]] = [[new_var() for _ in range(num_pairs)] for _ in range(r)]
    solver = Cadical195()

    for h in range(r):
        solver.add_clause(g_vars[h])
        amo = CardEnc.atmost(lits=g_vars[h], bound=1, top_id=next_var - 1, encoding=EncType.seqcounter)
        for cl in amo.clauses:
            solver.add_clause(cl)
        if amo.nv >= next_var:
            next_var = amo.nv + 1

    # Equal-size plateau walk: forbid the original comparator multiset in any hole order.
    if forbid_exact is not None and len(forbid_exact) == r:
        if all(c in pair_to_idx for c in forbid_exact):
            for perm in set(itertools.permutations(forbid_exact)):
                solver.add_clause([-g_vars[h][pair_to_idx[perm[h]]] for h in range(r)])

    wire_pairs: dict = {w: [] for w in act}
    for p_idx, (i, j) in enumerate(pairs):
        wire_pairs[i].append(p_idx)
        wire_pairs[j].append(p_idx)

    # touched[h][w] <-> some selected comparator of hole h touches wire w
    touched: List[dict] = []
    for h in range(r):
        th = {}
        for w in act:
            t = new_var()
            th[w] = t
            for p_idx in wire_pairs[w]:
                solver.add_clause([-g_vars[h][p_idx], t])
            solver.add_clause([-t] + [g_vars[h][p_idx] for p_idx in wire_pairs[w]])
        touched.append(th)

    def eval_prefix(inp: int) -> List[int]:
        bits = [(inp >> w) & 1 for w in range(n)]
        for t in range(first_hole):
            i, j = template[t]  # type: ignore[misc]
            if bits[i] > bits[j]:
                bits[i], bits[j] = bits[j], bits[i]
        return bits

    def add_counterexample_clauses(inp: int) -> None:
        bits = eval_prefix(inp)
        ones = sum(bits)
        zeros = n - ones

        cur = [new_var() for _ in range(n)]
        for w in range(n):
            solver.add_clause([cur[w] if bits[w] == 1 else -cur[w]])

        hole_cursor = 0
        for t in range(first_hole, len(template)):
            comp = template[t]
            if comp is not None:
                i, j = comp
                ai, aj = cur[i], cur[j]
                oi, oj = new_var(), new_var()
                solver.add_clause([-oi, ai])
                solver.add_clause([-oi, aj])
                solver.add_clause([oi, -ai, -aj])
                solver.add_clause([-ai, oj])
                solver.add_clause([-aj, oj])
                solver.add_clause([-oj, ai, aj])
                cur[i], cur[j] = oi, oj
            else:
                h = hole_cursor
                hole_cursor += 1
                nxt = list(cur)  # wires outside active_wires are a free frame
                for w in act:
                    nxt[w] = new_var()
                    # frame: untouched wire keeps its value (2 clauses / wire)
                    solver.add_clause([touched[h][w], -cur[w], nxt[w]])
                    solver.add_clause([touched[h][w], cur[w], -nxt[w]])

                for p_idx, (i, j) in enumerate(pairs):
                    gv = g_vars[h][p_idx]
                    ai, aj = cur[i], cur[j]
                    oi, oj = nxt[i], nxt[j]
                    solver.add_clause([-gv, -oi, ai])
                    solver.add_clause([-gv, -oi, aj])
                    solver.add_clause([-gv, oi, -ai, -aj])
                    solver.add_clause([-gv, -ai, oj])
                    solver.add_clause([-gv, -aj, oj])
                    solver.add_clause([-gv, -oj, ai, aj])
                cur = nxt

        for w in range(n):
            solver.add_clause([-cur[w] if w < zeros else cur[w]])

    seen_cex = set()
    for c in initial_cex:
        if c not in seen_cex:
            seen_cex.add(c)
            add_counterexample_clauses(c)

    result: Optional[Network] = None
    full_cap = 1 << n
    for _ in range(max_cegar_iters):
        solver.conf_budget(conf_budget)
        status = solver.solve_limited()
        if not status:  # UNSAT (False) or budget exhausted (None)
            break

        model = set(l for l in solver.get_model() if l > 0)
        repaired: Network = []
        hole_cursor = 0
        for comp in template:
            if comp is not None:
                repaired.append(comp)
            else:
                chosen = None
                for p_idx, pair in enumerate(pairs):
                    if g_vars[hole_cursor][p_idx] in model:
                        chosen = pair
                        break
                assert chosen is not None
                repaired.append(chosen)
                hole_cursor += 1

        if defect_mode:
            cex_list = verify_bits(n, repaired, base_wires, max_counterexamples=full_cap)
            if not cex_list or len(cex_list) < improve_over:
                result = repaired
                break
            cex_list = cex_list[:cex_batch]
        else:
            cex_list = verify_bits(n, repaired, base_wires, max_counterexamples=cex_batch)
            if not cex_list:
                result = repaired
                break

        added = False
        for c in cex_list:
            if c not in seen_cex:
                seen_cex.add(c)
                add_counterexample_clauses(c)
                added = True
        if not added:
            break

    solver.delete()
    return result


# ---------------------------------------------------------------------------
# 3. Wire-Coupled Sparse Puncture Sampler (T31 + T04)
# ---------------------------------------------------------------------------

def sample_wire_coupled_puncture(
    net: Network, k: int, rng: random.Random
) -> Tuple[List[int], List[int]]:
    """
    Pick `k` comparators that are either:
      - a contiguous window (30%)
      - wire-coupled sparse punctures sharing wires across distant layers (70%)
    and drop 1 randomly chosen slot for `k - 1` repair positions.
    """
    m = len(net)
    mode = rng.random()
    if mode < 0.30:
        start = rng.randint(0, m - k)
        punc = list(range(start, start + k))
    else:
        # Start from a seed comparator and expand by preferring comparators sharing a wire
        seed_idx = rng.randint(0, m - 1)
        chosen = [seed_idx]
        active_wires = {net[seed_idx][0], net[seed_idx][1]}
        while len(chosen) < k:
            coupled = [
                idx
                for idx in range(m)
                if idx not in chosen
                and (net[idx][0] in active_wires or net[idx][1] in active_wires)
            ]
            if coupled and rng.random() < 0.85:
                nxt = rng.choice(coupled)
            else:
                rem = [idx for idx in range(m) if idx not in chosen]
                nxt = rng.choice(rem)
            chosen.append(nxt)
            active_wires.add(net[nxt][0])
            active_wires.add(net[nxt][1])
        punc = sorted(chosen)

    # Drop one random slot from punc to form k - 1 repair positions
    drop_i = rng.randrange(k)
    kept_orig = [p for idx, p in enumerate(punc) if idx != drop_i]
    # Map original indices into post-removal skeleton insertion indices
    repair_pos = []
    for p in kept_orig:
        removed_before = sum(1 for q in punc if q < p)
        repair_pos.append(p - removed_before)
    # Shift sequential insertions so they land at the right final slots
    final_repair_pos = [pos + i for i, pos in enumerate(sorted(repair_pos))]
    return punc, final_repair_pos


# ---------------------------------------------------------------------------
# 4. Lean 4 Certificate Emitter (Strategy D)
# ---------------------------------------------------------------------------

def emit_lean_sorting_certificate(n: int, net: Network, name: str = "repaired") -> str:
    comp_list = ", ".join(f"({i}, {j})" for i, j in net)
    return (
        f"-- Auto-generated by sortnet-puncture (n={n}, comparators={len(net)}, depth={compute_depth(n, net)})\n"
        f"namespace SortNetCert\n\n"
        f"def cmpStep (i j : Nat) (x : BitVec {n}) : BitVec {n} :=\n"
        f"  let bi := x.getLsbD i\n"
        f"  let bj := x.getLsbD j\n"
        f"  if bi && !bj then\n"
        f"    (x &&& ~~~(1#({n}) <<< i)) ||| (1#({n}) <<< j)\n"
        f"  else x\n\n"
        f"def applyNet (net : List (Nat × Nat)) (x : BitVec {n}) : BitVec {n} :=\n"
        f"  net.foldl (fun acc (i, j) => cmpStep i j acc) x\n\n"
        f"def isSorted (x : BitVec {n}) : Bool :=\n"
        f"  (List.range {n - 1}).all (fun w => !(x.getLsbD w) || x.getLsbD (w + 1))\n\n"
        f"def net_{name} : List (Nat × Nat) := [{comp_list}]\n\n"
        f"-- Machine-checkable via Lean 4.12+ `bv_decide` (embedded CaDiCaL + LRAT)\n"
        f"theorem net_{name}_sorts (x : BitVec {n}) : isSorted (applyNet net_{name} x) = true := by\n"
        f"  bv_decide\n\n"
        f"end SortNetCert\n"
    )


# ---------------------------------------------------------------------------
# 5. Search Driver (Single & Multi-Worker)
# ---------------------------------------------------------------------------

def save_hit(
    n: int, net: Network, seed: int, hit_dir: str, start_len: int, verbose: bool = False
) -> Optional[str]:
    """
    If `net` is shorter than the starting network and passes BOTH the fast bit-sliced
    verifier and an independent scalar (n<=20) / exact-SAT check, write
    HIT_N{n}_L{len}_D{depth}_s{seed}.{txt,lean} into hit_dir. Returns the stem or None.
    """
    if len(net) >= start_len:
        return None
    base = build_all_binary_inputs_bitsliced(n)
    if verify_bits(n, net, base, 1):
        return None
    if not independent_verify(n, net):
        return None
    depth = compute_depth(n, net)
    os.makedirs(hit_dir, exist_ok=True)
    stem = os.path.join(hit_dir, f"HIT_N{n}_L{len(net)}_D{depth}_s{seed}")
    with open(stem + ".txt", "w", encoding="utf-8") as f:
        f.write("[" + ",".join(f"({i},{j})" for i, j in net) + "]\n")
    with open(stem + ".lean", "w", encoding="utf-8") as f:
        f.write(emit_lean_sorting_certificate(n, net, name=f"n{n}_m{len(net)}_s{seed}"))
    if verbose:
        print(f"  [SAVED HIT] {stem}.{{txt,lean}}")
    return stem


def _failing_inputs(n: int, net: Sequence[Comparator], base_wires: np.ndarray) -> List[int]:
    return verify_bits(n, net, base_wires, max_counterexamples=1 << n)


def defect_descent_step(
    n: int,
    cur: Network,
    base_wires: np.ndarray,
    rng: random.Random,
    steps: int = DD_STEPS,
    verbose: bool = False,
) -> Optional[Network]:
    """
    Fixed-Size-70 Few-Exception Defect-Descent burst (n=17, len(cur)==71).
    Delete the one comparator whose removal leaves the fewest failing inputs |U|, then run
    up to `steps` k=5 (70->70) SAT repairs seeded with failing vectors from U. A candidate
    with strictly smaller |U_cand| replaces the 70-CE base; |U_cand|==0 is returned at once
    (a 70-CE sorting network). Returns None if the burst never reaches |U|==0.
    """
    best_u: Optional[List[int]] = None
    base70: Optional[Network] = None
    for idx in range(len(cur)):
        cand = cur[:idx] + cur[idx + 1:]
        u = _failing_inputs(n, cand, base_wires)
        if not u:
            return cand
        if best_u is None or len(u) < len(best_u):
            best_u, base70 = u, cand
    assert best_u is not None and base70 is not None
    U = best_u
    if verbose:
        print(f"  [DD] start |U|={len(U)} on 70-CE base")

    k = 5
    for step in range(steps):
        punc, _ = sample_wire_coupled_puncture(base70, k, rng)
        # keep all k slots -> same size (70 -> 70)
        wires = sorted({w for p in punc for w in base70[p]})
        act = wires if len(wires) <= MAX_ACTIVE_WIRES else None
        seeds = rng.sample(U, min(16, len(U)))
        cand70 = sparse_puncture_sat_repair(
            n=n,
            net=base70,
            puncture_indices=punc,
            repair_positions=list(punc),
            base_wires=base_wires,
            max_cegar_iters=12,
            active_wires=act,
            seed_vectors=seeds,
            improve_over=len(U),
        )
        if cand70 is None:
            continue
        u_cand = _failing_inputs(n, cand70, base_wires)
        if not u_cand:
            return cand70
        if len(u_cand) < len(U):
            base70, U = cand70, u_cand
            if verbose:
                print(f"  [DD step {step}] |U| -> {len(U)}")
    return None


def run_worker(
    n: int,
    start_net: Network,
    trials: int,
    puncture_k: int,
    seed: int,
    plateau_walk_every: int = 8,
    verbose: bool = False,
    hit_dir: str = "hits",
) -> Network:
    rng = random.Random(seed)
    base_wires = build_all_binary_inputs_bitsliced(n)
    cur = prune_redundant_comparators(n, start_net, base_wires)
    best = list(cur)
    stagnant = 0        # resets on any accepted move (plateau walk or shrink)
    since_improve = 0   # resets only when the network gets shorter
    start_len = len(start_net)

    def note_hit(net: Network) -> None:
        if len(net) < start_len:
            save_hit(n, net, seed, hit_dir, start_len, verbose=verbose)

    for trial in range(1, trials + 1):
        m = len(cur)
        if m <= puncture_k:
            break

        # Fixed-Size-70 few-exception defect-descent burst
        if (
            n == DD_N and m == DD_LEN and since_improve > 0 and since_improve % DD_EVERY == 0
        ):
            since_improve += 1  # avoid re-firing if this trial falls through
            found = defect_descent_step(n, cur, base_wires, rng, verbose=verbose)
            if found is not None:
                found = prune_redundant_comparators(n, found, base_wires)
                if len(found) < len(cur):
                    cur = found
                    stagnant = since_improve = 0
                    if len(cur) < len(best):
                        best = list(cur)
                        if verbose:
                            print(f"  [DD HIT seed={seed} t={trial}] -> {len(best)} CEs (depth={compute_depth(n, best)})")
                    note_hit(cur)
                    continue

        # Equal-size plateau walk (T18 perturbation) to escape local rigidity
        if plateau_walk_every > 0 and stagnant >= plateau_walk_every:
            wk = min(rng.choice((4, 5)), m - 1)
            punc, _ = sample_wire_coupled_puncture(cur, wk, rng)
            orig_comps = [cur[p] for p in punc]  # multiset blocked inside the repair
            rep_pos = list(punc)  # keep all wk positions
            wires = sorted({w for p in punc for w in cur[p]})
            walked = sparse_puncture_sat_repair(
                n=n,
                net=cur,
                puncture_indices=punc,
                repair_positions=rep_pos,
                base_wires=base_wires,
                forbid_exact=orig_comps,
                max_cegar_iters=40,
                active_wires=wires if (n > MAX_ACTIVE_WIRES and len(wires) <= MAX_ACTIVE_WIRES) else None,
            )
            if walked is not None:
                cur = prune_redundant_comparators(n, walked, base_wires)
                stagnant = 0
                since_improve += 1
                if len(cur) < len(best):
                    assert independent_verify(n, cur)
                    best = list(cur)
                    since_improve = 0
                    if verbose:
                        print(f"  [WALK HIT seed={seed} t={trial}] -> {len(best)} CEs (depth={compute_depth(n, best)})")
                    note_hit(cur)
                continue

        punc, repair_pos = sample_wire_coupled_puncture(cur, puncture_k, rng)
        wires = sorted({w for p in punc for w in cur[p]})
        repaired = sparse_puncture_sat_repair(
            n=n,
            net=cur,
            puncture_indices=punc,
            repair_positions=repair_pos,
            base_wires=base_wires,
            active_wires=wires if (n > MAX_ACTIVE_WIRES and len(wires) <= MAX_ACTIVE_WIRES) else None,
        )
        if repaired is not None:
            repaired = prune_redundant_comparators(n, repaired, base_wires)
            if len(repaired) < len(cur):
                assert independent_verify(n, repaired), "Independent cross-check failed!"
                cur = repaired
                stagnant = since_improve = 0
                if len(cur) < len(best):
                    best = list(cur)
                    if verbose:
                        print(
                            f"  [HIT seed={seed} t={trial}/{trials}] punctured {punc} -> {len(best)} CEs (depth={compute_depth(n, best)})"
                        )
                note_hit(cur)
            else:
                stagnant += 1
                since_improve += 1
        else:
            stagnant += 1
            since_improve += 1

    return best


def main() -> None:
    ap = argparse.ArgumentParser(description="Sparse-Puncture Asymmetric SAT Repair for Sorting Networks")
    ap.add_argument("--n", type=int, default=10)
    ap.add_argument("--trials", type=int, default=60)
    ap.add_argument("--k", type=int, default=4, help="Comparators to puncture (repairs with k-1)")
    ap.add_argument("--workers", type=int, default=1)
    ap.add_argument("--seed", type=int, default=42)
    ap.add_argument("--input-file", type=str, default=None)
    ap.add_argument("--input-files", type=str, nargs="+", default=None,
                    help="1+ seed network files; worker w uses file w %% len(files)")
    ap.add_argument("--hit-dir", type=str, default="hits")
    ap.add_argument("--emit-lean", type=str, default=None)
    args = ap.parse_args()

    files = list(args.input_files or [])
    if args.input_file:
        files.insert(0, args.input_file)
    if files:
        nets = []
        for path in files:
            with open(path, "r", encoding="utf-8") as f:
                nets.append(load_network_from_text(f.read()))
    else:
        nets = [batcher_odd_even_network(args.n)]
    net = nets[0]
    nw = max(1, args.workers)

    t0 = time.perf_counter()
    sizes = "/".join(str(len(x)) for x in nets)
    print(f"[start] n={args.n}, initial={sizes} CEs (depth={compute_depth(args.n, net)}), k={args.k}, "
          f"workers={args.workers}, hit_dir={args.hit_dir}")

    if args.workers <= 1:
        best = run_worker(args.n, net, args.trials, args.k, args.seed, verbose=True, hit_dir=args.hit_dir)
    else:
        best = list(net)
        with ProcessPoolExecutor(max_workers=args.workers) as ex:
            futs = [
                ex.submit(run_worker, args.n, nets[w % len(nets)], args.trials, args.k,
                          args.seed + w * 997, 8, False, args.hit_dir)
                for w in range(nw)
            ]
            for fut in as_completed(futs):
                cand = fut.result()
                if len(cand) < len(best) or (
                    len(cand) == len(best) and compute_depth(args.n, cand) < compute_depth(args.n, best)
                ):
                    best = cand
                    print(f"  [WORKER BEST] {len(best)} CEs (depth={compute_depth(args.n, best)})")

    dt = time.perf_counter() - t0
    print(f"[done] n={args.n}: {len(net)} -> {len(best)} CEs (depth={compute_depth(args.n, best)}) in {dt:.2f}s")
    print(f"Network: {best}")

    if args.emit_lean:
        cert = emit_lean_sorting_certificate(args.n, best, name=f"n{args.n}_m{len(best)}")
        with open(args.emit_lean, "w", encoding="utf-8") as f:
            f.write(cert)
        print(f"[lean] wrote certificate to {args.emit_lean}")


if __name__ == "__main__":
    main()
