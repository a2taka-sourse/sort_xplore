# sort_xplore v2

**Joint Routing × Bundle-Sorting optimization engine** (Rust core + zero-dependency Lean 4 verification).

Evolved from a high-school classroom handout-distribution prototype (`legacy_django/`) into a combinatorial optimization and formal-verification repository.

## Core Idea

Total handout distribution time decomposes into two coupled terms:

```
Total Time = xplore (Steiner TSP / Order Picking route) + sort (Bundle search / pre-sorting cost)
```

- **xplore (`src/grid.rs`, `src/route.rs`)**: Exact linear-time **Ratliff & Rosenthal (1983)** DP for single-block rectangular aisle graphs, benchmarked against classical heuristics (`S-shape`, `Return`) and cross-checked against exact Held-Karp TSP.
- **sort (`src/bundle.rs`)**: Bundle sequential scan cost, inversion-based pre-sorting cost, and an exact IDA* **Burnt Pancake** (signed prefix reversal) solver with a Lean 4 certificate emitter.
- **verify (`verify/`)**: Zero-dependency Lean 4 formalization:
  - `BurntPancake.lean`: Machine-checked verifier for burnt pancake flip witnesses (targeting open even-$n$ cases of $T(n) \in \{\frac{3}{2}n+1, \frac{3}{2}n+2\}$).
  - `AisleTransition.lean`: Formal dominance lemmas for single-aisle vertical transitions in Ratliff-Rosenthal DP.

## Quick Start

```bash
# Run unit tests (including Ratliff-Rosenthal DP == Held-Karp exact TSP verification)
cargo test

# Run routing + bundle-sorting benchmark
cargo run --release -- compare

# Solve burnt pancake I_n^- and emit a Lean 4 theorem certificate
cargo run --release -- pancake 6
```

### Lean 4 Verification (optional, requires `elan` / `lake`)

```bash
cd verify
lake build
```

## Directory Layout

- `src/` — Rust core (`grid.rs`, `route.rs`, `bundle.rs`, `main.rs`)
- `verify/` — Zero-dependency Lean 4 proof modules (`BurntPancake.lean`, `AisleTransition.lean`)
- `demo/` — Python visualization scripts
- `legacy_django/` — Original 5-commit high-school Django prototype preserved intact
