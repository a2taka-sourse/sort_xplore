# Items 1-2, n = 7

states 645120; static bound h = max(bp, 1-deletion) on S and S^-1; misses (h < d): 195199

gap d - h histogram (1..): [181591, 13608, 0, 0, 0, 0, 0]

## Item 1: dead-end certificates (one IDA* iteration at bound h, budget 2000000 nodes)

- misses whose bound is lifted to h+1 by a dead-end tree: 195199/195199
- misses lifted all the way to the exact distance by successive dead-end trees: 195199/195199
- proof size (nodes): median 8, max 326

## Item 2: misses vs control (same distance, bound tight)

| feature | miss mean | control mean | difference |
|---|---:|---:|---:|
| adj | 0.000 | 0.238 | -0.238 |
| anti | 0.510 | 0.886 | -0.376 |
| neg | 3.511 | 3.759 | -0.247 |
| cycles | 2.529 | 2.757 | -0.228 |
| clans | 0.471 | 0.751 | -0.280 |
| top_neg | 0.492 | 0.490 | +0.002 |
| bottom_ok | 0.000 | 0.035 | -0.035 |
| bp | 7.000 | 6.762 | +0.238 |
| bp_inv | 7.000 | 6.762 | +0.238 |
| self_inverse | 0.010 | 0.016 | -0.007 |
