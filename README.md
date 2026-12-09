# sort_xplore v2

**Combinatorial optimization, exact search, and Lean 4 formal-verification repository** spanning three pillars:

1. **Joint Routing × Bundle-Sorting (`src/route.rs`, `src/joint.rs`, `src/bundle.rs`)**: Exact linear-time Ratliff–Rosenthal (1983) Steiner TSP DP + bundle-order co-optimization.
2. **Burnt Pancake Exact Tables & Constructions (`src/bp.rs`, `src/pierre.rs`, `examples/aibox_table10_study.rs`)**: Full $n=10$ exact distance table ($3,715,891,200$ states), $n=13$ IDA\* speedup benchmarks, and Pierre patchwork witnesses up to $n=5000$ with Lean 4 verification.
3. **Sorting Networks SAT & Bit-Parallel Toolkit (`sortnet_puncture/`)**: C AVX2 bit-parallel verifier + CaDiCaL 1.9.5 CEGAR/df-pn/Pareto engines for $S(17) \le 70$, $D(18) = 10$, and $n = 21\text{--}64$ Pareto gaps, with Lean 4 `bv_decide` certificate emission.

Evolved from a high-school classroom handout-distribution prototype (`legacy_django/`).

---

## Highlights & Verified Results

| Area | Key Implementation | Verified Result |
|---|---|---|
| **Routing (`xplore`)** | `src/route.rs`, `src/joint.rs`, `verify/AisleTransition.lean`, `verify/BundleScan.lean` | Exact Ratliff–Rosenthal DP path reconstruction matched Held–Karp TSP on **6,000** random instances; `flips_depend_only_on_set` proved in Lean 4 (standard axioms only). |
| **Burnt Pancake $n=10$** | `examples/aibox_table10_study.rs`, `results/table10_report.md` | Full **3,715,891,200**-state exact table built in **2,303.2s** (4 threads): exact diameter $D(10)=18$ with **1** unique diameter state `[-1, -2, ..., -10]` (`d=17`: 523 states; `d=16`: 179,828 states). |
| **Burnt Pancake $n=13$ IDA\*** | `examples/aibox_table10_study.rs`, `results/table10_report.md` | `H2(Table(10))` vs `H2(Table(9))` across 16 instances (incl. $-I_{13}$): nodes `1.573B → 59.07M` (**26.6× reduction**), runtime `4486.1s → 115.6s` (**38.8× speedup**; **40.1×** on $-I_{13}$ `4598.0s → 114.7s`). |
| **Pierre Even-$n$ Witness** | `src/pierre.rs`, `verify/BurntPancake.lean` | $\frac{3}{2}n+1$ upper-bound witnesses generated and verified in Rust for all **2,488** even $n \in [26, 5000]$; Lean 4 `decide` up to $n=200$ (`native_decide` up to $n=2000$). |
| **Sorting Networks $D(18)=10$** | `sortnet_puncture/sortnet_depth_c_hybrid.py` | Codish back-end theorems (Lemma 3, Corollary 2, $\sigma_3$) + exact windowed SAT (~13–15× fewer clauses) + `uint32` vector-space incremental prefix generation (initial 6-layer build `50.85s → 0.93s`, ~20 probes/s; >300,000 6-layer prefixes refuted, no depth-10 network found yet). |
| **Sorting Networks Pareto & $S(17)$** | `sortnet_puncture/sortnet_pareto_large.py`, `sortnet_puncture.py`, `fast_bitverify.c/.py` | C AVX2 bit-parallel verifier (`libfastbit.so`), `touched[s][w]` frame compression, monotone `dep_ge` depth constraints, full Dobbelaere frontier nondomination check, Fixed-Size-70 Defect-Descent tunneling, and Lean 4 `bv_decide` certificates (`cert_n9.lean`, `cert_n10.lean`, `cert_n12_d8.lean`). |

---

## Quick Start

### 1. Rust Core & Burnt Pancake (`src/`, `examples/`)

```bash
# Run unit tests (Ratliff-Rosenthal DP == Held-Karp exact TSP, Pierre, BP)
cargo test

# Run routing + bundle-sorting benchmark
cargo run --release -- compare

# Solve burnt pancake -I_n and emit a Lean 4 theorem certificate
cargo run --release -- pancake 6

# Run Table(10) study (requires ~70+ GiB RAM for full Table(10))
cargo run --release --example aibox_table10_study
```

### 2. Lean 4 Verification (`verify/`)

```bash
cd verify
lake build
```

### 3. Sorting Networks Toolkit (`sortnet_puncture/`)

Requires Python 3.11+ with `numpy` and `python-sat` (`Cadical195`). Optionally compile the C AVX2 accelerator (falls back to NumPy automatically if absent):

```bash
cd sortnet_puncture
gcc -O3 -march=znver2 -mavx2 -mbmi2 -mpopcnt -shared -fPIC -o libfastbit.so fast_bitverify.c

# D(n) df-pn + windowed SAT search (e.g., n=12, d=8 benchmark)
python sortnet_depth_c_hybrid.py --mode dfpn --n 12 --depth 8 --prefix-layers 4 --time-limit 15

# Sparse-puncture SAT repair + Lean 4 bv_decide certificate emission
python sortnet_puncture.py --n 17 --input-file target_N17L71D12.txt --k 5 --trials 5000 --emit-lean best_n17.lean

# Large-n Pareto (Size, Depth) hunter (fetch Dobbelaere targets first)
python fetch_33_64.py
python sortnet_pareto_large.py --targets-dir targets_33_64 --targets N21L100D12 N36L228D16 --workers 2
```

---

## Directory Layout

- `src/` — Rust core (`grid.rs`, `route.rs`, `bundle.rs`, `joint.rs`, `bp.rs`, `pierre.rs`, `main.rs`)
- `examples/` — Standalone Rust experiments (`aibox_table10_study.rs`, `aibox_exception_hunt.rs`, `pierre_scan.rs`, `exp*.rs`)
- `results/` — Experiment reports (`table10_report.md`, `exp*.md`, `strategy_progress.md`)
- `verify/` — Zero-dependency Lean 4 proof modules (`BurntPancake.lean`, `Breakpoints.lean`, `AisleTransition.lean`, `BundleScan.lean`)
- `sortnet_puncture/` — Sorting Networks SAT/bit-parallel toolkit (`fast_bitverify.c/.py`, `sortnet_pareto_large.py`, `sortnet_depth_c_hybrid.py`, `sortnet_puncture.py`, `aibox_orchestrator.py`, `cert_*.lean`, `target_*.txt`)
- `demo/` — Python visualization scripts
- `legacy_django/` — Original 5-commit high-school Django prototype preserved intact

---

## References

- H. D. Ratliff & A. S. Rosenthal (1983), *Order-Picking in a Rectangular Warehouse: A Solvable Case of the Traveling Salesman Problem*
- J. Cibulka (2009), *On Average and Highest Number of Flips in Pancake Sorting* (`arXiv:0901.3119`)
- L. Pierre (2016/2025), *Burnt Pancake Sorting* (`arXiv:1601.06278v2`)
- G. Jäger & N. Oijid (2026), *Exact number of flips required to sort a burnt stack of pancakes* (`arXiv:2601.09447`)
- M. Codish, L. Cruz-Filipe, T. Ehlers, M. Müller, P. Schneider-Kamp (2015/2016), *Sorting Networks: the End Game* (`arXiv:1411.6408`) & *To the End and Back Again* (`arXiv:1507.01428`)
- T. Ehlers & M. Müller (2015), *New Bounds on Optimal Sorting Networks* (`arXiv:1501.06946`)
- B. Dobbelaere, *SorterHunter* & *List of Sorting Networks*
- C. Wang (2025), *Depth-13 Sorting Networks for 28 Channels* (`arXiv:2511.04107`)
