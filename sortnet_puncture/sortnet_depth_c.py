"""
Strategy C (Baseline): Reflection-Symmetric Prefix + Parallel-Layer Suffix SAT
for minimum-depth Sorting Networks D(n) <= d.
"""
from __future__ import annotations

import argparse
import random
import time
from typing import Dict, List, Optional, Sequence, Tuple

import numpy as np
from pysat.solvers import Cadical195

from sortnet_puncture import (
    build_all_binary_inputs_bitsliced as build_base_wires,
    compute_depth,
    emit_lean_sorting_certificate,
    verify_network_bitsliced,
    verify_network_scalar_crosscheck,
)

Comp = Tuple[int, int]
Layer = List[Comp]


def mirror_comp(n: int, c: Comp) -> Comp:
    i, j = c
    a, b = n - 1 - j, n - 1 - i
    return (a, b) if a < b else (b, a)


def reflection_symmetric_layer_candidates(n: int) -> List[List[Comp]]:
    """Generate orbits of comparators under reflection (i,j) <-> (n-1-j, n-1-i)."""
    seen = set()
    orbits = []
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


def count_unsorted_outputs(n: int, layers: Sequence[Layer], base_wires: np.ndarray) -> Tuple[int, np.ndarray]:
    """Return (number of unique unsorted output patterns, unique unsorted bitmasks array)."""
    wires = apply_layers_bitsliced(n, layers, base_wires)
    # Check which bit positions are unsorted: exists i with wires[i] > wires[i+1]
    unsorted_mask = np.zeros_like(wires[0])
    for i in range(n - 1):
        unsorted_mask |= wires[i] & (~wires[i + 1])

    # Extract all unsorted output vectors as integer bitmasks
    word_indices = np.nonzero(unsorted_mask)[0]
    if len(word_indices) == 0:
        return 0, np.empty(0, dtype=np.uint32)

    out_vecs = []
    for w_idx in word_indices:
        m = int(unsorted_mask[w_idx])
        while m:
            lsb = m & -m
            bit = lsb.bit_length() - 1
            val = 0
            for i in range(n):
                if (int(wires[i, w_idx]) >> bit) & 1:
                    val |= 1 << i
            out_vecs.append(val)
            m ^= lsb
    uniq = np.unique(np.array(out_vecs, dtype=np.uint32))
    return int(len(uniq)), uniq


def greedy_symmetric_prefix(
    n: int,
    p_layers: int,
    base_wires: np.ndarray,
    rng: random.Random,
    samples_per_layer: int = 30,
) -> List[Layer]:
    """Build a reflection-symmetric p-layer prefix greedily minimizing unique unsorted outputs."""
    orbits = reflection_symmetric_layer_candidates(n)
    prefix: List[Layer] = []
    for l in range(p_layers):
        best_layer: Layer = []
        best_cnt = 10**18
        for s in range(samples_per_layer):
            # Build a maximal reflection-symmetric matching
            used = set()
            layer: Layer = []
            order = list(orbits)
            if l == 0 and s == 0:
                # Standard (0,1),(2,3)... or (0,n-1)...
                order.sort(key=lambda orb: orb[0][1] - orb[0][0])
            elif l == 0 and s == 1:
                # Green-style stride-1 / half-stride
                half = n // 2
                order.sort(key=lambda orb: abs((orb[0][1] - orb[0][0]) - half))
            else:
                rng.shuffle(order)
            for orb in order:
                wires_in_orb = {x for c in orb for x in c}
                if wires_in_orb.isdisjoint(used):
                    used.update(wires_in_orb)
                    layer.extend(orb)
            layer.sort()
            cnt, _ = count_unsorted_outputs(n, prefix + [layer], base_wires)
            if cnt < best_cnt:
                best_cnt = cnt
                best_layer = layer
        prefix.append(best_layer)
    return prefix


def eval_layers_on_vec(n: int, layers: Sequence[Layer], vec: int) -> int:
    for layer in layers:
        for i, j in layer:
            bi = (vec >> i) & 1
            bj = (vec >> j) & 1
            if bi > bj:
                vec ^= (1 << i) | (1 << j)
    return vec


def is_sorted_vec(n: int, vec: int) -> bool:
    # Sorted means 0s at lower indices, 1s at higher indices:
    # i.e., bit i <= bit (i+1) for all i.
    for i in range(n - 1):
        if ((vec >> i) & 1) > ((vec >> (i + 1)) & 1):
            return False
    return True


def solve_suffix_sat_baseline(
    n: int,
    prefix: List[Layer],
    d_rem: int,
    unsorted_vecs: np.ndarray,
    symmetric_suffix: bool = False,
    use_cegar: bool = True,
    max_cegar_iters: int = 80,
    batch_add: int = 8,
    time_limit_s: float = 15.0,
) -> Tuple[Optional[List[Layer]], Dict[str, float]]:
    """
    Baseline Strategy C Suffix SAT solver.
    Encodes d_rem parallel layers with CaDiCaL 1.9.5.
    Returns (suffix_layers or None, telemetry dict).
    """
    t0 = time.perf_counter()
    stats: Dict[str, float] = {
        "unsorted_total": float(len(unsorted_vecs)),
        "cegar_iters": 0.0,
        "vecs_encoded": 0.0,
        "clauses": 0.0,
        "vars": 0.0,
        "status": 0.0,  # 1=SAT, -1=UNSAT, 0=TIMEOUT/LIMIT
    }

    if len(unsorted_vecs) == 0:
        stats["status"] = 1.0
        stats["elapsed_s"] = time.perf_counter() - t0
        return [], stats

    if d_rem == 0:
        stats["status"] = -1.0
        stats["elapsed_s"] = time.perf_counter() - t0
        return None, stats

    solver = Cadical195()
    next_var = 1

    def new_var() -> int:
        nonlocal next_var
        v = next_var
        next_var += 1
        return v

    # Comparator variables c[l][(i,j)]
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
                        v1 = cvar[l][(i, j)]
                        v2 = cvar[l][m]
                        add_cl([-v1, v2])
                        add_cl([v1, -v2])
        # At-most-one comparator per wire per layer + used_var definition
        for w in range(n):
            inc = [cvar[l][(min(w, u), max(w, u))] for u in range(n) if u != w]
            # Pairwise AMO (n <= 20 -> <= 171 clauses per wire, very compact)
            for a_idx in range(len(inc)):
                for b_idx in range(a_idx + 1, len(inc)):
                    add_cl([-inc[a_idx], -inc[b_idx]])
            uv = new_var()
            used_var[l][w] = uv
            # uv <-> OR(inc)
            for cv in inc:
                add_cl([-cv, uv])
            add_cl([-uv] + inc)

    def encode_vector(vec: int) -> None:
        # w[l][i] for l in 0..d_rem
        w = [[0] * n for _ in range(d_rem + 1)]
        for l in range(d_rem + 1):
            for i in range(n):
                w[l][i] = new_var()

        # Input boundary
        for i in range(n):
            bit = (vec >> i) & 1
            add_cl([w[0][i]] if bit else [-w[0][i]])

        # Output boundary (sorted)
        ones = int(vec).bit_count()
        zeros = n - ones
        for i in range(n):
            add_cl([w[d_rem][i]] if i >= zeros else [-w[d_rem][i]])

        # Layer transitions
        for l in range(d_rem):
            for i in range(n):
                # If wire i is unused, w[l+1][i] == w[l][i]
                uv = used_var[l][i]
                add_cl([uv, -w[l][i], w[l + 1][i]])
                add_cl([uv, w[l][i], -w[l + 1][i]])
            for i in range(n):
                for j in range(i + 1, n):
                    cv = cvar[l][(i, j)]
                    # If cv: w[l+1][i] = w[l][i] AND w[l][j]
                    add_cl([-cv, -w[l + 1][i], w[l][i]])
                    add_cl([-cv, -w[l + 1][i], w[l][j]])
                    add_cl([-cv, -w[l][i], -w[l][j], w[l + 1][i]])
                    # If cv: w[l+1][j] = w[l][i] OR w[l][j]
                    add_cl([-cv, w[l + 1][j], -w[l][i]])
                    add_cl([-cv, w[l + 1][j], -w[l][j]])
                    add_cl([-cv, w[l][i], w[l][j], -w[l + 1][j]])

    vecs_list = [int(v) for v in unsorted_vecs]
    if not use_cegar:
        for v in vecs_list:
            encode_vector(v)
        stats["vecs_encoded"] = float(len(vecs_list))
        stats["cegar_iters"] = 1.0
        stats["vars"] = float(next_var - 1)
        stats["clauses"] = float(clause_count)
        sat = solver.solve()
        stats["elapsed_s"] = time.perf_counter() - t0
        if not sat:
            stats["status"] = -1.0
            solver.delete()
            return None, stats
        model = set(l for l in solver.get_model() if l > 0)
        suffix = []
        for l in range(d_rem):
            layer = [pair for pair, v in cvar[l].items() if v in model]
            layer.sort()
            suffix.append(layer)
        stats["status"] = 1.0
        solver.delete()
        return suffix, stats

    # CEGAR loop
    encoded = set()
    # Seed with a few diverse vectors (smallest & largest Hamming weights)
    vecs_list.sort(key=lambda v: (v.bit_count(), v))
    seed_indices = np.linspace(0, len(vecs_list) - 1, min(batch_add, len(vecs_list)), dtype=int)
    for idx in sorted(set(int(x) for x in seed_indices)):
        v = vecs_list[idx]
        encode_vector(v)
        encoded.add(v)

    for it in range(1, max_cegar_iters + 1):
        if time.perf_counter() - t0 > time_limit_s:
            stats["status"] = 0.0
            break
        stats["cegar_iters"] = float(it)
        stats["vecs_encoded"] = float(len(encoded))
        stats["vars"] = float(next_var - 1)
        stats["clauses"] = float(clause_count)

        sat = solver.solve()
        if not sat:
            stats["status"] = -1.0
            stats["elapsed_s"] = time.perf_counter() - t0
            solver.delete()
            return None, stats

        model = set(l for l in solver.get_model() if l > 0)
        suffix: List[Layer] = []
        for l in range(d_rem):
            layer = [pair for pair, v in cvar[l].items() if v in model]
            layer.sort()
            suffix.append(layer)

        # Verify against all unsorted_vecs
        failed = []
        for v in vecs_list:
            if not is_sorted_vec(n, eval_layers_on_vec(n, suffix, v)):
                failed.append(v)
                if len(failed) >= batch_add:
                    break
        if not failed:
            stats["status"] = 1.0
            stats["elapsed_s"] = time.perf_counter() - t0
            solver.delete()
            return suffix, stats

        for v in failed:
            if v not in encoded:
                encode_vector(v)
                encoded.add(v)

    stats["elapsed_s"] = time.perf_counter() - t0
    solver.delete()
    return None, stats


def main() -> None:
    ap = argparse.ArgumentParser(description="Strategy C (Baseline): Reflection-Symmetric Prefix + Parallel-Layer Suffix SAT")
    ap.add_argument("--n", type=int, default=9)
    ap.add_argument("--depth", type=int, default=7)
    ap.add_argument("--prefix-layers", type=int, default=2)
    ap.add_argument("--sym-suffix", action="store_true")
    ap.add_argument("--no-cegar", action="store_true")
    ap.add_argument("--time-limit", type=float, default=15.0)
    ap.add_argument("--seed", type=int, default=42)
    ap.add_argument("--emit-lean", type=str, default=None)
    args = ap.parse_args()

    rng = random.Random(args.seed)
    base_wires = build_base_wires(args.n)
    t0 = time.perf_counter()
    prefix = greedy_symmetric_prefix(args.n, args.prefix_layers, base_wires, rng, samples_per_layer=25)
    cnt, unsorted = count_unsorted_outputs(args.n, prefix, base_wires)
    print(f"[prefix] n={args.n}, p={args.prefix_layers} layers -> {cnt} unique unsorted outputs ({time.perf_counter()-t0:.2f}s)")
    for idx, lay in enumerate(prefix):
        print(f"  L{idx+1}: {lay}")

    d_rem = args.depth - args.prefix_layers
    suffix, stats = solve_suffix_sat_baseline(
        args.n,
        prefix,
        d_rem,
        unsorted,
        symmetric_suffix=args.sym_suffix,
        use_cegar=not args.no_cegar,
        time_limit_s=args.time_limit,
    )
    print(f"[suffix] d_rem={d_rem}, stats={stats}")
    if suffix is not None:
        full_layers = prefix + suffix
        flat = [c for lay in full_layers for c in lay]
        ok_bit = verify_network_bitsliced(args.n, flat, base_wires)
        ok_sc = verify_network_scalar_crosscheck(args.n, flat) if args.n <= 15 else True
        print(f"[FOUND] n={args.n}, depth={compute_depth(args.n, flat)}, size={len(flat)} CEs, bit_ok={ok_bit}, scalar_ok={ok_sc}")
        if args.emit_lean:
            cert = emit_lean_sorting_certificate(args.n, flat, name=f"depth_c_n{args.n}_d{args.depth}")
            with open(args.emit_lean, "w", encoding="utf-8") as f:
                f.write(cert)
            print(f"[lean] wrote {args.emit_lean}")


if __name__ == "__main__":
    main()
