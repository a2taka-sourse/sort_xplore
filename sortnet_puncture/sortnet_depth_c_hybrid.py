"""
Strategy C-Hybrid:
  - Strategy C: Reflection-Symmetric Prefix + Parallel-Layer Suffix SAT
  - fleetingnote (df-pn): Proof-Number / Disproof-Number (pn/dn) Prefix-Tree Search
    with bounded-conflict CaDiCaL probes & canonical output-set Transposition Table
  - Strategy B: Vectorized NumPy bit-sliced 0-1 verifier + diverse-span CEGAR
  - Strategy A + fleetingnote (Transverse-Field Tunneling): Layer-compression
    puncture SAT (compressing k+1 layers of a depth-(d+1) seed into k layers)
"""
from __future__ import annotations

import argparse
import hashlib
import math
import os
import random
import time
from dataclasses import dataclass, field
from typing import Dict, List, Optional, Sequence, Set, Tuple

import numpy as np
from pysat.solvers import Cadical195

from sortnet_puncture import (
    build_all_binary_inputs_bitsliced as build_base_wires,
    compute_depth,
    emit_lean_sorting_certificate,
    load_network_from_text,
    verify_network_bitsliced,
    verify_network_scalar_crosscheck,
)

Comp = Tuple[int, int]
Layer = List[Comp]


def mirror_comp(n: int, c: Comp) -> Comp:
    i, j = c
    a, b = n - 1 - j, n - 1 - i
    return (a, b) if a < b else (b, a)


def reflection_symmetric_orbits(n: int) -> List[List[Comp]]:
    """Disjoint reflection orbits (i,j) <-> (n-1-j, n-1-i) valid in a single parallel layer."""
    seen: Set[Comp] = set()
    orbits: List[List[Comp]] = []
    for i in range(n):
        for j in range(i + 1, n):
            if (i, j) in seen:
                continue
            m = mirror_comp(n, (i, j))
            if m == (i, j):
                orbits.append([(i, j)])
                seen.add((i, j))
            else:
                if i not in m and j not in m:
                    orbits.append([(i, j), m])
                seen.add((i, j))
                seen.add(m)
    return orbits


def apply_layers_bitsliced(n: int, layers: Sequence[Layer], base_wires: np.ndarray) -> np.ndarray:
    wires = base_wires.copy()
    for layer in layers:
        for i, j in layer:
            lo = wires[i] & wires[j]
            hi = wires[i] | wires[j]
            wires[i] = lo
            wires[j] = hi
    return wires


def extract_unsorted_fast(n: int, wires: np.ndarray) -> np.ndarray:
    """
    Vectorized extraction of unique unsorted 0-1 output vectors (uint32 bitmasks).
    10x-50x faster than Python bit-loop for n=16..18.
    """
    unsorted_mask = np.zeros_like(wires[0])
    for i in range(n - 1):
        unsorted_mask |= wires[i] & (~wires[i + 1])

    nz_words = np.nonzero(unsorted_mask)[0]
    if len(nz_words) == 0:
        return np.empty(0, dtype=np.uint32)

    # Unpack only words that have at least one unsorted bit
    sub_mask = unsorted_mask[nz_words]  # shape (W,) uint64
    # Convert uint64 -> 8 bytes -> 64 bits (little-endian bit order)
    mask_bytes = sub_mask.view(np.uint8).reshape(-1, 8)
    mask_bits = np.unpackbits(mask_bytes, axis=1, bitorder="little").reshape(-1)
    active_idx = np.nonzero(mask_bits)[0]

    # Build uint32 output vector for each active position
    vals = np.zeros(len(active_idx), dtype=np.uint32)
    for i in range(n):
        w_bytes = wires[i, nz_words].view(np.uint8).reshape(-1, 8)
        w_bits = np.unpackbits(w_bytes, axis=1, bitorder="little").reshape(-1)
        vals |= w_bits[active_idx].astype(np.uint32) << np.uint32(i)

    return np.unique(vals)


def eval_layers_on_vecs_np(n: int, layers: Sequence[Layer], vecs: np.ndarray) -> np.ndarray:
    """Vectorized evaluation of a layer sequence on a uint32 array of 0-1 vectors."""
    v = vecs.copy()
    for layer in layers:
        for i, j in layer:
            bi = (v >> np.uint32(i)) & np.uint32(1)
            bj = (v >> np.uint32(j)) & np.uint32(1)
            swap = bi & (~bj & np.uint32(1))
            v ^= swap * np.uint32((1 << i) | (1 << j))
    return v


def find_failing_vecs_np(n: int, layers: Sequence[Layer], vecs: np.ndarray) -> np.ndarray:
    """Return subset of `vecs` not sorted by `layers` (vectorized)."""
    out = eval_layers_on_vecs_np(n, layers, vecs)
    # A bitmask `out` is sorted iff no bit i=1 has bit (i+1)=0:
    # i.e. (out & ~(out >> 1)) & ((1 << (n-1)) - 1) == 0
    mask_n1 = np.uint32((1 << (n - 1)) - 1)
    unsorted = (out & (~(out >> np.uint32(1)))) & mask_n1
    return vecs[unsorted != 0]


def inversion_span(n: int, v: int) -> int:
    """Max distance (j - i) with bit i = 1 and bit j = 0 (measures sorting hardness)."""
    first_one = -1
    last_zero = -1
    for i in range(n):
        if (v >> i) & 1:
            if first_one == -1:
                first_one = i
        else:
            last_zero = i
    if first_one == -1 or last_zero == -1 or last_zero <= first_one:
        return 0
    return last_zero - first_one


def vector_window(n: int, vec: int) -> Tuple[int, int]:
    """
    Active window [a, hi) of a 0-1 vector: wires < a are leading zeros already in their
    final (0) slots, wires >= hi are trailing ones already in their final (1) slots.
    Comparators touching a settled wire never change any value of this vector.
    """
    vec = int(vec)
    ones = vec.bit_count()
    zeros = n - ones
    a = 0
    while a < zeros and not (vec >> a) & 1:
        a += 1
    t = 0
    while t < ones and (vec >> (n - 1 - t)) & 1:
        t += 1
    return a, n - t


def window_cost(n: int, vecs: np.ndarray) -> int:
    """sum(ws*(ws-1)//2) over vectors, ws = window size."""
    tot = 0
    for v in vecs:
        a, hi = vector_window(n, int(v))
        ws = hi - a
        tot += ws * (ws - 1) // 2
    return tot


def select_diverse_hard_vecs(n: int, vecs: np.ndarray, k: int, already: Set[int]) -> List[int]:
    """Select up to k diverse counterexamples (minimal-window-first CEGAR)."""
    cands = [int(v) for v in vecs if int(v) not in already]
    if not cands:
        return []
    # Minimal window first, then proximity to n/2 Hamming weight
    half = n / 2.0

    def _ws(v: int) -> int:
        a, hi = vector_window(n, v)
        return hi - a

    cands.sort(key=lambda v: (+_ws(v), abs(v.bit_count() - half), v))
    chosen: List[int] = []
    seen_hw: Dict[int, int] = {}
    for v in cands:
        hw = v.bit_count()
        if seen_hw.get(hw, 0) < max(1, k // 3):
            chosen.append(v)
            seen_hw[hw] = seen_hw.get(hw, 0) + 1
            if len(chosen) >= k:
                break
    if len(chosen) < k:
        chosen_set = set(chosen)
        for v in cands:
            if v not in chosen_set:
                chosen.append(v)
                chosen_set.add(v)
                if len(chosen) >= k:
                    break
    return chosen


def solve_suffix_sat_bounded(
    n: int,
    d_rem: int,
    unsorted_vecs: np.ndarray,
    symmetric_suffix: bool = False,
    conf_budget: int = 8000,
    max_cegar_iters: int = 60,
    batch_add: int = 12,
    time_limit_s: float = 8.0,
    codish: bool = True,
) -> Tuple[str, Optional[List[Layer]], Dict[str, float]]:
    """
    Bounded-conflict CEGAR CaDiCaL 1.9.5 suffix solver for df-pn probes.
    Returns (status: 'SAT' | 'UNSAT' | 'UNKNOWN', suffix_layers or None, stats).
    """
    t0 = time.perf_counter()
    stats: Dict[str, float] = {
        "unsorted_total": float(len(unsorted_vecs)),
        "cegar_iters": 0.0,
        "vecs_encoded": 0.0,
        "clauses": 0.0,
        "vars": 0.0,
    }
    if len(unsorted_vecs) == 0:
        stats["elapsed_s"] = time.perf_counter() - t0
        return "SAT", [], stats
    if d_rem == 0:
        stats["elapsed_s"] = time.perf_counter() - t0
        return "UNSAT", None, stats

    solver = Cadical195()
    next_var = 1

    def new_var() -> int:
        nonlocal next_var
        v = next_var
        next_var += 1
        return v

    cvar: List[Dict[Comp, int]] = [{} for _ in range(d_rem)]
    used_var: List[List[int]] = [[0] * n for _ in range(d_rem)]
    clause_count = 0

    def add_cl(cl: List[int]) -> None:
        nonlocal clause_count
        solver.add_clause(cl)
        clause_count += 1

    for l in range(d_rem):
        for i in range(n):
            for j in range(i + 1, n):
                cvar[l][(i, j)] = new_var()
        if symmetric_suffix:
            for i in range(n):
                for j in range(i + 1, n):
                    m = mirror_comp(n, (i, j))
                    if (i, j) < m:
                        v1, v2 = cvar[l][(i, j)], cvar[l][m]
                        add_cl([-v1, v2])
                        add_cl([v1, -v2])
        for w in range(n):
            inc = [cvar[l][(min(w, u), max(w, u))] for u in range(n) if u != w]
            for a_idx in range(len(inc)):
                for b_idx in range(a_idx + 1, len(inc)):
                    add_cl([-inc[a_idx], -inc[b_idx]])
            uv = new_var()
            used_var[l][w] = uv
            for cv in inc:
                add_cl([-cv, uv])
            add_cl([-uv] + inc)

    # ---- structural pruning -------------------------------------------------
    u_list = [int(v) for v in unsorted_vecs]
    u_set = set(u_list)
    u_arr = np.asarray(unsorted_vecs, dtype=np.uint32)
    ones_arr = np.array([v.bit_count() for v in u_list], dtype=np.int64)
    zeros_arr = n - ones_arr
    min_zeros = int(zeros_arr.min())
    max_zeros = int(zeros_arr.max())

    # globally settled wires: constant-0 and always target-0 / constant-1 and always target-1
    settled: Set[int] = set()
    ordered_pairs: Set[Comp] = set()
    bits = [((u_arr >> np.uint32(i)) & np.uint32(1)).astype(bool) for i in range(n)]
    for i in range(n):
        if not bits[i].any() and i < min_zeros:
            settled.add(i)
        elif bits[i].all() and i >= max_zeros:
            settled.add(i)
    # already-ordered pairs: no vector has bit_i=1 & bit_j=0
    for i in range(n):
        for j in range(i + 1, n):
            if not (bits[i] & ~bits[j]).any():
                ordered_pairs.add((i, j))

    for l in range(d_rem):
        for (i, j), cv in cvar[l].items():
            if i in settled or j in settled:
                add_cl([-cv])
            elif l == 0 and (i, j) in ordered_pairs:
                add_cl([-cv])
            elif codish and l == d_rem - 1 and j - i != 1:
                add_cl([-cv])  # Codish Lemma 3: last layer only adjacent pairs
            elif codish and d_rem >= 2 and l == d_rem - 2 and j - i > 3:
                add_cl([-cv])  # Codish Corollary 2: penultimate layer j-i <= 3

    if codish and d_rem >= 2:
        pen, last = cvar[d_rem - 2], cvar[d_rem - 1]
        for i in range(n):
            if i + 2 < n:  # (i,i+2) => last layer touches the gap wire i+1 (no psi1)
                add_cl([-pen[(i, i + 2)], last[(i, i + 1)], last[(i + 1, i + 2)]])
            if i + 3 < n:  # (i,i+3) => last layer has an adjacent comparator inside the span
                add_cl([-pen[(i, i + 3)], last[(i, i + 1)], last[(i + 1, i + 2)], last[(i + 2, i + 3)]])

    # sigma_3: single adjacent inversion vectors need that adjacent comparator somewhere
    full = (1 << n) - 1
    for z in range(1, n):
        sig = (full ^ ((1 << z) - 1)) ^ (1 << z) ^ (1 << (z - 1))
        if sig in u_set:
            add_cl([cvar[l][(z - 1, z)] for l in range(d_rem)])

    def encode_vector(vec: int) -> None:
        a, hi = vector_window(n, vec)
        win = range(a, hi)
        w: List[List[int]] = [[0] * n for _ in range(d_rem + 1)]
        for l in range(d_rem + 1):
            for i in win:
                w[l][i] = new_var()
        zeros = n - int(vec).bit_count()
        for i in win:
            add_cl([w[0][i]] if ((vec >> i) & 1) else [-w[0][i]])
            add_cl([w[d_rem][i]] if i >= zeros else [-w[d_rem][i]])
        for l in range(d_rem):
            for i in win:
                inc = [cvar[l][(min(i, u), max(i, u))] for u in win if u != i]
                add_cl(inc + [-w[l][i], w[l + 1][i]])
                add_cl(inc + [w[l][i], -w[l + 1][i]])
            for i in win:
                for j in range(i + 1, hi):
                    cv = cvar[l][(i, j)]
                    add_cl([-cv, -w[l + 1][i], w[l][i]])
                    add_cl([-cv, -w[l + 1][i], w[l][j]])
                    add_cl([-cv, -w[l][i], -w[l][j], w[l + 1][i]])
                    add_cl([-cv, w[l + 1][j], -w[l][i]])
                    add_cl([-cv, w[l + 1][j], -w[l][j]])
                    add_cl([-cv, w[l][i], w[l][j], -w[l + 1][j]])

    encoded: Set[int] = set()
    initial = select_diverse_hard_vecs(n, unsorted_vecs, batch_add, encoded)
    for v in initial:
        encode_vector(v)
        encoded.add(v)

    for it in range(1, max_cegar_iters + 1):
        if time.perf_counter() - t0 > time_limit_s:
            stats["elapsed_s"] = time.perf_counter() - t0
            solver.delete()
            return "UNKNOWN", None, stats

        stats["cegar_iters"] = float(it)
        stats["vecs_encoded"] = float(len(encoded))
        stats["vars"] = float(next_var - 1)
        stats["clauses"] = float(clause_count)

        solver.conf_budget(conf_budget)
        res = solver.solve_limited(expect_interrupt=True)
        if res is False:
            stats["elapsed_s"] = time.perf_counter() - t0
            solver.delete()
            return "UNSAT", None, stats
        if res is None:
            stats["elapsed_s"] = time.perf_counter() - t0
            solver.delete()
            return "UNKNOWN", None, stats

        model = set(lit for lit in solver.get_model() if lit > 0)
        suffix: List[Layer] = []
        for l in range(d_rem):
            layer = [pair for pair, v in cvar[l].items() if v in model]
            layer.sort()
            suffix.append(layer)

        failed = find_failing_vecs_np(n, suffix, unsorted_vecs)
        if len(failed) == 0:
            stats["elapsed_s"] = time.perf_counter() - t0
            solver.delete()
            return "SAT", suffix, stats

        to_add = select_diverse_hard_vecs(n, failed, batch_add, encoded)
        for v in to_add:
            encode_vector(v)
            encoded.add(v)

    stats["elapsed_s"] = time.perf_counter() - t0
    solver.delete()
    return "UNKNOWN", None, stats


@dataclass
class PrefixNode:
    layers: List[Layer]
    unsorted: np.ndarray
    pn: float
    dn: float
    probes: int = 0
    proven_unsat: bool = False
    children_expanded: bool = False
    children: List["PrefixNode"] = field(default_factory=list)


def sample_symmetric_layer(n: int, orbits: List[List[Comp]], rng: random.Random, mode: int = -1) -> Layer:
    order = list(orbits)
    if mode == 0:
        order.sort(key=lambda orb: orb[0][1] - orb[0][0])
    elif mode == 1:
        half = n // 2
        order.sort(key=lambda orb: abs((orb[0][1] - orb[0][0]) - half))
    elif mode == 2:
        order.sort(key=lambda orb: -(orb[0][1] - orb[0][0]))
    else:
        rng.shuffle(order)
    used: Set[int] = set()
    layer: Layer = []
    for orb in order:
        ws = {x for c in orb for x in c}
        if ws.isdisjoint(used):
            used.update(ws)
            layer.extend(orb)
    layer.sort()
    return layer


def green_hypercube_layers(offset: int, size: int, max_layers: int) -> List[Layer]:
    """Generate Green / Parberry stride-doubling hypercube layers on [offset, offset+size)."""
    layers: List[Layer] = []
    stride = 1
    while stride < size and len(layers) < max_layers:
        layer: Layer = []
        used: Set[int] = set()
        for x in range(size):
            if x in used:
                continue
            y = x + stride
            if y < size and y not in used and ((x // stride) % 2 == 0):
                layer.append((offset + x, offset + y))
                used.add(x)
                used.add(y)
        layer.sort()
        layers.append(layer)
        stride *= 2
    return layers


def build_green_parberry_seeds(n: int, prefix_layers: int) -> List[List[Layer]]:
    """
    Construct structured reflection-symmetric Green/Parberry hypercube prefixes
    to slash initial |U| before df-pn suffix probing.
    """
    seeds: List[List[Layer]] = []

    # 1. Exact power-of-2 hypercube (e.g. Green's 4-layer prefix for n=16 -> |U|=151)
    if (n & (n - 1)) == 0:
        hc = green_hypercube_layers(0, n, prefix_layers)
        if len(hc) == prefix_layers:
            seeds.append(hc)

    # 2. Direct stride-doubling + half-stride cross layer for general even n (e.g. n=18: 1,2,4,9)
    if n % 2 == 0 and prefix_layers >= 3:
        half = n // 2
        # Two (n//2)-wire blocks or centered 8+2+8 for n=18
        if n >= 16:
            # 2a. Centered (1 + Green16 + 1) for n=18 (or general outer-pad + Green16)
            pad = (n - 16) // 2
            if pad >= 1 and prefix_layers >= 4:
                g16 = green_hypercube_layers(pad, 16, 4)
                l1 = sorted(g16[0] + [(i, n - 1 - i) for i in range(pad)])
                # Couple outer wires symmetrically into inner block on L2..L4 via full stride-half on L4
                pref_a = [l1, g16[1], g16[2], g16[3]]
                # Also variant where L4 is full half-stride cross (0, half), (1, half+1), ...
                l4_half = [(i, i + half) for i in range(half)]
                pref_b = [l1, g16[1], g16[2], l4_half]
                if prefix_layers == 4:
                    seeds.extend([pref_a, pref_b])
                elif prefix_layers > 4:
                    seeds.extend([pref_a, pref_b])  # Will be extended by beam below

            # 2b. Split two-half hypercube (size = half on left & right) + full stride-half cross
            left_hc = green_hypercube_layers(0, half, min(3, prefix_layers - 1))
            right_hc = green_hypercube_layers(half, half, min(3, prefix_layers - 1))
            if len(left_hc) >= 3 and len(right_hc) >= 3:
                merged: List[Layer] = []
                for k in range(3):
                    # Mirror right_hc[k] to preserve reflection symmetry!
                    mir = [mirror_comp(n, c) for c in left_hc[k]]
                    lay = sorted(set(left_hc[k] + mir))
                    # Ensure vertex-disjoint
                    used: Set[int] = set()
                    clean: Layer = []
                    for a, b in lay:
                        if a not in used and b not in used:
                            clean.append((a, b))
                            used.add(a)
                            used.add(b)
                    merged.append(clean)
                l4_half = [(i, i + half) for i in range(half)]
                merged.append(l4_half)
                seeds.append(merged)

    if n == 18 and prefix_layers >= 3:
        seeds.extend(_n18_block_seeds(prefix_layers))

    return seeds


def _symmetrize_layer(n: int, layer: Layer) -> Layer:
    """Union of a layer with its mirror image, keeping comparators wire-disjoint."""
    used: Set[int] = set()
    out: Layer = []
    for c in sorted(layer):
        for cc in (c, mirror_comp(n, c)):
            if cc[0] not in used and cc[1] not in used:
                out.append(cc)
                used.update(cc)
    return sorted(out)


def _block_layers(wires: Sequence[int], max_layers: int) -> List[Layer]:
    """Green hypercube layers on an arbitrary ordered wire list."""
    return [
        sorted((wires[a], wires[b]) for a, b in lay)
        for lay in green_hypercube_layers(0, len(wires), max_layers)
    ]


def _zip_layers(groups: Sequence[List[Layer]], depth: int) -> List[Layer]:
    out: List[Layer] = []
    for k in range(depth):
        lay: Layer = []
        for g in groups:
            if k < len(g):
                lay.extend(g[k])
        out.append(sorted(lay))
    return out


def _n18_block_seeds(prefix_layers: int) -> List[List[Layer]]:
    n = 18
    seeds: List[List[Layer]] = []

    def finish(layers: List[Layer], sym_upto: int) -> List[Layer]:
        res = [_symmetrize_layer(n, lay) if k < sym_upto else sorted(lay) for k, lay in enumerate(layers)]
        return res[:prefix_layers]

    # 6+6+6 symmetric 3-block: blocks [0,6) [6,12) [12,18), 3 hypercube layers each
    blocks666 = [_block_layers(list(range(s, s + 6)), 3) for s in (0, 6, 12)]
    base = _zip_layers(blocks666, 3)
    seeds.append(finish(base, 3))
    if prefix_layers >= 4:
        # + stride-6 cross layers (blocks 0-1, or blocks 1-2)
        cross_a = [(i, i + 6) for i in range(6)]
        cross_b = [(i + 6, i + 12) for i in range(6)]
        seeds.append(finish(base + [cross_a], 3))
        seeds.append(finish(base + [cross_b], 3))

    # 5+8+5 block seeds: left5 [0,5), middle8 [5,13), right5 [13,18)
    left5, mid8, right5 = list(range(0, 5)), list(range(5, 13)), list(range(13, 18))
    g5l, g5r, g8 = _block_layers(left5, 3), _block_layers(right5, 3), _block_layers(mid8, 3)
    base585 = _zip_layers([g5l, g5r, g8], 3)
    seeds.append(finish(base585, 3))
    if prefix_layers >= 4:
        # cross layer: pair left5/right5 wires with middle edge wires
        cross = [(i, 5 + i) for i in range(5)] + [(8 + i, 13 + i) for i in range(5)]
        used: Set[int] = set()
        cl: Layer = []
        for a, b in cross:
            if a not in used and b not in used:
                cl.append((a, b))
                used.update((a, b))
        seeds.append(finish(base585 + [cl], 3))

    # (10+8): outer 10 wires (left5+right5) as one virtual Green-10 block + centered 8
    outer10 = left5 + right5
    g10 = _block_layers(outer10, 4)
    seeds.append(finish(_zip_layers([g10, g8], 4), 4))
    return [s for s in seeds if s]


def untangle_permuted_prefix(n: int, layers: Sequence[Layer]) -> Tuple[List[Layer], List[int]]:
    """
    Knuth untangling: comparators (a, b) put min on `a` and max on `b`; if a > b
    (a "reversed" comparator) swap the wire labels a<->b in all later comparators so the
    network is in standard form. Returns (standard_layers, perm) where perm[k] is the
    original wire whose value ends up on standard wire k.
    """
    perm = list(range(n))  # label map applied to later comparators
    flat: List[Tuple[int, Comp]] = []
    for li, lay in enumerate(layers):
        for a, b in lay:
            flat.append((li, (a, b)))
    out_layers: List[Layer] = [[] for _ in layers]
    relabel = list(range(n))  # relabel[x] = current label for original wire x
    for li, (a, b) in flat:
        a2, b2 = relabel[a], relabel[b]
        if a2 < b2:
            out_layers[li].append((a2, b2))
        else:
            out_layers[li].append((b2, a2))
            # min lands on a2 (higher index) -> relabel so min is on the lower index
            for x in range(n):
                if relabel[x] == a2:
                    relabel[x] = b2
                elif relabel[x] == b2:
                    relabel[x] = a2
    for lay in out_layers:
        lay.sort()
    inv = [0] * n
    for x in range(n):
        inv[relabel[x]] = x
    return out_layers, inv


def optimize_prefix_window(
    n: int,
    layers: Sequence[Layer],
    base_wires: np.ndarray,
    iters: int = 200,
    seed: int = 0,
    keep_symmetric: bool = True,
    max_u_growth: float = 1.0,
) -> Tuple[List[Layer], int]:
    """
    Hill-climb on comparator re-pairings inside layers to minimise
    cost = sum(ws*(ws-1)//2) over the prefix's unsorted vectors (small windows => cheap CEGAR).
    A move is accepted only if cost strictly drops and |U| <= max_u_growth * |U0|.
    Returns (layers, cost).
    """
    rng = random.Random(seed)
    cur = [list(l) for l in layers]
    wc = apply_layers_bitsliced(n, cur, base_wires)
    u0 = extract_unsorted_fast(n, wc)
    best_cost = window_cost(n, u0)
    u_cap = max_u_growth * len(u0)

    for _ in range(iters):
        li = rng.randrange(len(cur))
        lay = cur[li]
        if len(lay) < 2:
            continue
        (a, b), (c, d) = rng.sample(lay, 2)
        a, b, c, d = int(a), int(b), int(c), int(d)
        alt = rng.choice([((a, c), (b, d)), ((a, d), (b, c))])
        new_lay = [x for x in lay if x not in ((a, b), (c, d))]
        new_lay.extend(tuple(sorted(p)) for p in alt)
        new_lay.sort()
        if keep_symmetric and sorted(mirror_comp(n, x) for x in new_lay) != new_lay:
            continue
        trial = cur[:li] + [new_lay] + cur[li + 1:]
        u = extract_unsorted_fast(n, apply_layers_bitsliced(n, trial, base_wires))
        if len(u) > u_cap:
            continue
        cost = window_cost(n, u)
        if cost < best_cost:
            best_cost = cost
            cur = trial
    return cur, best_cost


def extend_layer_incremental(
    n: int,
    w_cur: np.ndarray,
    rng: random.Random,
    orbits: Optional[List[List[Comp]]] = None,
    base_layer: Optional[Layer] = None,
    stochastic: float = 0.0,
) -> Tuple[Layer, np.ndarray, np.ndarray]:
    """
    Build one layer orbit-by-orbit: at each step try every wire-disjoint reflection orbit,
    keep the one minimising |U| (greedy); with probability `stochastic` pick uniformly from
    the best 3 instead. Stops when no orbit fits. Returns (layer, wires_after, unsorted_after).
    """
    if orbits is None:
        orbits = reflection_symmetric_orbits(n)
    layer: Layer = list(base_layer) if base_layer else []
    used: Set[int] = {x for c in layer for x in c}
    wires = apply_layers_bitsliced(n, [layer], w_cur) if layer else w_cur
    remaining = [orb for orb in orbits if not ({x for c in orb for x in c} & used)]
    while remaining:
        scored = []
        for orb in remaining:
            w_try = apply_layers_bitsliced(n, [orb], wires)
            scored.append((len(extract_unsorted_fast(n, w_try)), rng.random(), orb, w_try))
        scored.sort(key=lambda x: (x[0], x[1]))
        pick = rng.choice(scored[:3]) if (stochastic > 0 and rng.random() < stochastic) else scored[0]
        _, _, orb, wires = pick
        layer.extend(orb)
        used.update(x for c in orb for x in c)
        remaining = [o for o in remaining if not ({x for c in o for x in c} & used)]
    layer.sort()
    return layer, wires, extract_unsorted_fast(n, wires)


def apply_layer_to_unsorted_vecs(n: int, layer: Layer, u_vecs: np.ndarray) -> np.ndarray:
    """Apply one layer to unsorted vectors; return unique still-unsorted outputs."""
    out = eval_layers_on_vecs_np(n, [layer], u_vecs)
    mask_n1 = np.uint32((1 << (n - 1)) - 1)
    unsorted = (out & (~(out >> np.uint32(1)))) & mask_n1
    return np.unique(out[unsorted != 0])


def extend_layer_incremental_vecs(
    n: int,
    u_cur: np.ndarray,
    rng: random.Random,
    orbits: List[List[Comp]],
    stochastic: float = 0.5,
    sample_orbits: int = 16,
) -> Tuple[Layer, np.ndarray]:
    """Like extend_layer_incremental but works directly on the unsorted-vector array,
    scoring at most `sample_orbits` random disjoint orbits per step."""
    layer: Layer = []
    used: Set[int] = set()
    u = u_cur
    remaining = list(orbits)
    while remaining:
        cand = remaining if len(remaining) <= sample_orbits else rng.sample(remaining, sample_orbits)
        scored = []
        for orb in cand:
            u_try = apply_layer_to_unsorted_vecs(n, orb, u)
            scored.append((len(u_try), rng.random(), orb, u_try))
        scored.sort(key=lambda x: (x[0], x[1]))
        pick = rng.choice(scored[:3]) if (stochastic > 0 and rng.random() < stochastic) else scored[0]
        _, _, orb, u = pick
        layer.extend(orb)
        used.update(x for c in orb for x in c)
        remaining = [o for o in remaining if not ({x for c in o for x in c} & used)]
    layer.sort()
    return layer, u


def dfpn_prefix_search(
    n: int,
    target_depth: int,
    prefix_layers: int,
    base_wires: np.ndarray,
    sym_suffix: bool = False,
    branch_factor: int = 8,
    max_probes: int = 40,
    init_conf_budget: int = 6000,
    time_limit_s: float = 30.0,
    seed: int = 42,
) -> Tuple[Optional[List[Layer]], Dict[str, float]]:
    """
    df-pn (Proof-Number / Disproof-Number) prefix tree search with canonical
    output-set Transposition Table and progressive conflict-budget deepening.
    """
    t0 = time.perf_counter()
    rng = random.Random(seed)
    orbits = reflection_symmetric_orbits(n)
    tt_seen: Set[bytes] = set()
    leaves: List[PrefixNode] = []

    def hash_unsorted(arr: np.ndarray) -> bytes:
        return hashlib.blake2b(arr.tobytes(), digest_size=16).digest()

    # Inject structured Green / Parberry hypercube seeds (4-layer or full prefix_layers)
    gp_seeds = build_green_parberry_seeds(n, prefix_layers)
    exact_gp_frontier: List[Tuple[List[Layer], np.ndarray, np.ndarray]] = []
    partial_gp_frontier: Dict[int, List[Tuple[List[Layer], np.ndarray, np.ndarray]]] = {}
    for spref in gp_seeds:
        w_s = apply_layers_bitsliced(n, spref, base_wires)
        u_s = extract_unsorted_fast(n, w_s)
        h_s = hash_unsorted(u_s)
        if h_s in tt_seen:
            continue
        tt_seen.add(h_s)
        if len(spref) == prefix_layers:
            exact_gp_frontier.append((spref, w_s, u_s))
        elif len(spref) < prefix_layers:
            partial_gp_frontier.setdefault(len(spref), []).append((spref, w_s, u_s))

    # Build diverse candidate prefix frontier of depth `prefix_layers`
    # Layer 1 fixed to standard reflection-symmetric matching (0,1),(2,3)... (WLOG up to wire permutation)
    l1 = sample_symmetric_layer(n, orbits, rng, mode=0)
    w1 = apply_layers_bitsliced(n, [l1], base_wires)
    u1 = extract_unsorted_fast(n, w1)
    frontier: List[Tuple[List[Layer], np.ndarray, np.ndarray]] = [([l1], w1, u1)]
    mid_depth = max(1, prefix_layers - 2)
    beam_mid: List[Tuple[List[Layer], np.ndarray, np.ndarray]] = list(frontier) if mid_depth == 1 else []

    for depth_idx in range(1, prefix_layers):
        next_frontier: List[Tuple[List[Layer], np.ndarray, np.ndarray]] = []
        for pref, w_cur, u_cur in frontier:
            cands = []
            for s in range(branch_factor * 3):
                lay = sample_symmetric_layer(n, orbits, rng, mode=s if s < 3 else -1)
                u_nxt = apply_layer_to_unsorted_vecs(n, lay, u_cur)
                h = hash_unsorted(u_nxt)
                if h in tt_seen:
                    continue
                tt_seen.add(h)
                # wires are no longer tracked in the beam (only u is used downstream)
                cands.append((len(u_nxt), pref + [lay], w_cur, u_nxt))
            cands.sort(key=lambda x: x[0])
            # Keep top half by smallest |U| + a few diverse runners-up (transverse diversity!)
            keep = cands[: max(2, branch_factor // 2)]
            if len(cands) > len(keep):
                keep.extend(rng.sample(cands[len(keep) :], min(2, len(cands) - len(keep))))
            for _, p_new, w_new, u_new in keep:
                next_frontier.append((p_new, w_new, u_new))
        # Inject any partial Green/Parberry seeds matching this depth (depth_idx + 1)
        if (depth_idx + 1) in partial_gp_frontier:
            next_frontier.extend(partial_gp_frontier[depth_idx + 1])
        # Cap beam width
        next_frontier.sort(key=lambda x: len(x[2]))
        frontier = next_frontier[: branch_factor * 2]
        if depth_idx + 1 == mid_depth:
            beam_mid = list(frontier[:16])

    seed_pool_mid: List[Tuple[List[Layer], np.ndarray]] = []
    for spref, _, su in partial_gp_frontier.get(min(4, prefix_layers - 1), []):
        seed_pool_mid.append((spref, su))
    for bpref, _, bu in beam_mid[:16]:
        seed_pool_mid.append((bpref, bu))

    if exact_gp_frontier:
        frontier = exact_gp_frontier + frontier
        frontier.sort(key=lambda x: len(x[2]))
        frontier = frontier[: branch_factor * 2]

    MAX_LEAF_PROBES = 4

    def make_leaf(pref: List[Layer], u_arr: np.ndarray) -> PrefixNode:
        # Initial df-pn heuristic: pn from window cost (small windows => cheap suffix SAT)
        pn_init = max(1.0, window_cost(n, u_arr) / 25.0)
        return PrefixNode(layers=pref, unsorted=u_arr, pn=pn_init, dn=1.0)

    def gen_fresh_batch(size: int) -> List[PrefixNode]:
        """New TT-deduplicated prefixes: random walk of stochastic incremental layers."""
        batch: List[PrefixNode] = []
        attempts = 0
        size = max(size, 24, branch_factor * 2)
        while len(batch) < size and attempts < size * 12:
            attempts += 1
            if time.perf_counter() - t0 > time_limit_s:
                break
            if seed_pool_mid and rng.random() < 0.75:
                base_pref, u_cur = rng.choice(seed_pool_mid)
                pref = list(base_pref)
                u_new = u_cur
                while len(pref) < prefix_layers:
                    lay, u_new = extend_layer_incremental_vecs(n, u_new, rng, orbits, stochastic=0.5)
                    pref.append(lay)
            else:
                pref = [l1]
                u_new = u1
                stop = max(1, prefix_layers - 2)
                while len(pref) < stop:
                    lay = sample_symmetric_layer(n, orbits, rng, mode=-1)
                    u_new = apply_layer_to_unsorted_vecs(n, lay, u_new)
                    pref.append(lay)
                while len(pref) < prefix_layers:
                    lay, u_new = extend_layer_incremental_vecs(n, u_new, rng, orbits, stochastic=0.5)
                    pref.append(lay)
            h = hash_unsorted(u_new)
            if h in tt_seen:
                continue
            tt_seen.add(h)
            batch.append(make_leaf(pref, u_new))
        return batch

    for pref, _, u_arr in frontier:
        leaves.append(make_leaf(pref, u_arr))

    d_rem = target_depth - prefix_layers
    telemetry = {
        "prefix_pool": float(len(leaves)),
        "probes": 0.0,
        "unsat_pruned": 0.0,
        "unknown_backtracks": 0.0,
        "tt_unique": float(len(tt_seen)),
    }
    print(f"[df-pn] built {len(leaves)} unique prefixes (p={prefix_layers}, min|U|={min(len(x.unsorted) for x in leaves)}, max|U|={max(len(x.unsorted) for x in leaves)}) in {time.perf_counter()-t0:.2f}s")

    telemetry["fresh_batches"] = 0.0
    probe_idx = 0
    while probe_idx < max_probes:
        if time.perf_counter() - t0 > time_limit_s:
            break
        # leaves are shelved after MAX_LEAF_PROBES probes; refill with fresh prefixes when exhausted
        alive = [nd for nd in leaves if not nd.proven_unsat and nd.probes < MAX_LEAF_PROBES]
        if not alive:
            fresh = gen_fresh_batch(max(24, branch_factor * 2))
            if not fresh:
                break
            leaves.extend(fresh)
            telemetry["fresh_batches"] += 1.0
            telemetry["tt_unique"] = float(len(tt_seen))
            print(f"[df-pn] leaves exhausted -> +{len(fresh)} fresh prefixes (min|U|={min(len(x.unsorted) for x in fresh)})")
            continue
        probe_idx += 1
        # df-pn OR-node selection: pick node with minimum proof number `pn`
        alive.sort(key=lambda nd: (nd.pn, nd.probes, len(nd.unsorted)))
        node = alive[0]
        node.probes += 1
        telemetry["probes"] = float(probe_idx)

        # Progressive conflict budget (increases as a node is revisited)
        budget = init_conf_budget * (2 ** (node.probes - 1))
        rem_time = max(1.0, time_limit_s - (time.perf_counter() - t0))
        status, suffix, st = solve_suffix_sat_bounded(
            n,
            d_rem,
            node.unsorted,
            symmetric_suffix=sym_suffix,
            conf_budget=budget,
            time_limit_s=min(rem_time, 6.0 * node.probes),
        )
        print(
            f"  [df-pn probe {probe_idx}] |U|={len(node.unsorted)} pn={node.pn:.1f} budget={budget} -> {status} "
            f"(cegar={int(st['cegar_iters'])}, vecs={int(st['vecs_encoded'])}, cl={int(st['clauses'])}, {st['elapsed_s']:.2f}s)"
        )
        if status == "SAT" and suffix is not None:
            telemetry["elapsed_s"] = time.perf_counter() - t0
            return node.layers + suffix, telemetry
        elif status == "UNSAT":
            node.proven_unsat = True
            node.pn = math.inf
            node.dn = 0.0
            telemetry["unsat_pruned"] += 1.0
        else:
            # df-pn update: failed to prove within budget -> penalize pn so search backtracks to sibling!
            node.pn = node.pn * 2.2 + 50.0
            node.dn += 1.0
            telemetry["unknown_backtracks"] += 1.0

    telemetry["elapsed_s"] = time.perf_counter() - t0
    return None, telemetry


def group_into_layers(n: int, net: Sequence[Comp]) -> List[Layer]:
    """Pack comparator list into minimum-depth parallel layers greedily."""
    layers: List[Layer] = []
    wire_layer = [0] * n
    for i, j in net:
        l = max(wire_layer[i], wire_layer[j])
        while len(layers) <= l:
            layers.append([])
        layers[l].append((i, j))
        wire_layer[i] = l + 1
        wire_layer[j] = l + 1
    return layers


def layer_compression_tunnel(
    n: int,
    seed_layers: List[Layer],
    base_wires: np.ndarray,
    window_size: int = 4,
    trials: int = 20,
    conf_budget: int = 15000,
    time_limit_s: float = 40.0,
    seed: int = 42,
) -> Optional[List[Layer]]:
    """
    Strategy A + Transverse-Field Tunneling:
    Given a valid depth-D network (`seed_layers`), pick a window of `window_size`
    layers (trying to compress `window_size` -> `window_size - 1` layers!) while
    keeping prefix [0..a) and suffix [b..D) intact.
    Actually even stronger: if suffix is empty (b == D), this compresses the tail
    directly into D-1 layers!
    """
    t0 = time.perf_counter()
    rng = random.Random(seed)
    D = len(seed_layers)
    print(f"[tunnel] n={n}, seed depth={D}, compressing window {window_size} -> {window_size-1}")

    # Try compressing tail first (b = D, a = D - window_size), then interior windows via full-suffix re-solve
    # Note: for interior window [a, b), we check if prefix [0..a) + new_mid (len window_size-1) + suffix [b..D) sorts all!
    # For fast exact SAT, tail compression (a = D - window_size, d_rem = window_size - 1) is exact!
    for w_sz in range(window_size, min(D, window_size + 3)):
        if time.perf_counter() - t0 > time_limit_s:
            break
        a = D - w_sz
        pref = seed_layers[:a]
        w_pref = apply_layers_bitsliced(n, pref, base_wires)
        u_pref = extract_unsorted_fast(n, w_pref)
        print(f"  [tunnel tail] keep first {a} layers, |U|={len(u_pref)}, solve {w_sz-1} layers...")
        status, new_tail, st = solve_suffix_sat_bounded(
            n,
            w_sz - 1,
            u_pref,
            symmetric_suffix=False,
            conf_budget=conf_budget,
            time_limit_s=max(2.0, time_limit_s - (time.perf_counter() - t0)),
        )
        print(f"    -> {status} (cegar={int(st['cegar_iters'])}, vecs={int(st['vecs_encoded'])}, cl={int(st['clauses'])}, {st['elapsed_s']:.2f}s)")
        if status == "SAT" and new_tail is not None:
            return pref + new_tail

        # Transverse-field perturbation: puncture 1 random layer inside prefix `pref` and replace with a new symmetric layer!
        orbits = reflection_symmetric_orbits(n)
        for tr in range(trials):
            if time.perf_counter() - t0 > time_limit_s:
                break
            if a <= 1:
                break
            p_mut = [list(lay) for lay in pref]
            idx = rng.randrange(1, a)
            # Perturb 2 comparators in layer idx
            p_mut[idx] = sample_symmetric_layer(n, orbits, rng)
            w_m = apply_layers_bitsliced(n, p_mut, base_wires)
            u_m = extract_unsorted_fast(n, w_m)
            if len(u_m) > len(u_pref) * 1.4:
                continue
            status, new_tail, st = solve_suffix_sat_bounded(
                n,
                w_sz - 1,
                u_m,
                symmetric_suffix=False,
                conf_budget=conf_budget // 2,
                time_limit_s=min(6.0, max(1.0, time_limit_s - (time.perf_counter() - t0))),
            )
            if status == "SAT" and new_tail is not None:
                print(f"  [TUNNEL HIT trial={tr}] compressed depth {D} -> {len(p_mut)+len(new_tail)}!")
                return p_mut + new_tail
    return None


def main() -> None:
    ap = argparse.ArgumentParser(description="Strategy C-Hybrid (df-pn + Vectorized CEGAR + Layer-Compression Tunneling)")
    ap.add_argument("--mode", choices=["dfpn", "tunnel"], default="dfpn")
    ap.add_argument("--n", type=int, default=12)
    ap.add_argument("--depth", type=int, default=8)
    ap.add_argument("--prefix-layers", type=int, default=3)
    ap.add_argument("--sym-suffix", action="store_true")
    ap.add_argument("--branch-factor", type=int, default=8)
    ap.add_argument("--max-probes", type=int, default=40)
    ap.add_argument("--conf-budget", type=int, default=8000)
    ap.add_argument("--time-limit", type=float, default=30.0)
    ap.add_argument("--seed", type=int, default=42)
    ap.add_argument("--input-file", type=str, default=None)
    ap.add_argument("--window-size", type=int, default=5)
    ap.add_argument("--emit-lean", type=str, default=None)
    args = ap.parse_args()

    base_wires = build_base_wires(args.n)
    sol_layers: Optional[List[Layer]] = None

    if args.mode == "dfpn":
        sol_layers, tele = dfpn_prefix_search(
            args.n,
            args.depth,
            args.prefix_layers,
            base_wires,
            sym_suffix=args.sym_suffix,
            branch_factor=args.branch_factor,
            max_probes=args.max_probes,
            init_conf_budget=args.conf_budget,
            time_limit_s=args.time_limit,
            seed=args.seed,
        )
        print(f"[df-pn done] telemetry={tele}")
    else:
        assert args.input_file, "--input-file required for tunnel mode"
        with open(args.input_file, "r", encoding="utf-8") as f:
            net = load_network_from_text(f.read())
        seed_layers = group_into_layers(args.n, net)
        sol_layers = layer_compression_tunnel(
            args.n,
            seed_layers,
            base_wires,
            window_size=args.window_size,
            conf_budget=args.conf_budget,
            time_limit_s=args.time_limit,
            seed=args.seed,
        )

    if sol_layers is not None:
        flat = [c for lay in sol_layers for c in lay]
        fail = verify_network_bitsliced(args.n, flat, base_wires)
        ok_sc = verify_network_scalar_crosscheck(args.n, flat) if args.n <= 15 else True
        print(f"[FOUND] n={args.n}, depth={compute_depth(args.n, flat)}, size={len(flat)} CEs, bit_fails={len(fail)}, scalar_ok={ok_sc}")
        if args.emit_lean:
            cert = emit_lean_sorting_certificate(args.n, flat, name=f"depth_hybrid_n{args.n}_d{compute_depth(args.n, flat)}")
            with open(args.emit_lean, "w", encoding="utf-8") as f:
                f.write(cert)
            print(f"[lean] wrote {args.emit_lean}")
            txt_path = os.path.splitext(args.emit_lean)[0] + ".txt"
            with open(txt_path, "w", encoding="utf-8") as f:
                f.write("\n".join(f"({i}, {j})" for i, j in flat) + "\n")
            print(f"[txt] wrote {txt_path}")
    else:
        print("[NO SOLUTION WITHIN BUDGET]")


if __name__ == "__main__":
    main()
