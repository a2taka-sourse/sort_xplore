# Items 1-2, n = 6

states 46080; static bound h = max(bp, 1-deletion) on S and S^-1; misses (h < d): 14544

gap d - h histogram (1..): [13146, 1398, 0, 0, 0, 0, 0]

## Item 1: dead-end certificates (one IDA* iteration at bound h, budget 2000000 nodes)

- misses whose bound is lifted to h+1 by a dead-end tree: 14544/14544
- misses lifted all the way to the exact distance by successive dead-end trees: 14544/14544
- proof size (nodes): median 7, max 182

## Item 2: misses vs control (same distance, bound tight)

| feature | miss mean | control mean | difference |
|---|---:|---:|---:|
| adj | 0.000 | 0.245 | -0.245 |
| anti | 0.491 | 0.843 | -0.352 |
| neg | 2.990 | 3.314 | -0.324 |
| cycles | 2.371 | 2.611 | -0.240 |
| clans | 0.448 | 0.723 | -0.275 |
| top_neg | 0.489 | 0.511 | -0.022 |
| bottom_ok | 0.000 | 0.043 | -0.043 |
| bp | 6.000 | 5.755 | +0.245 |
| bp_inv | 6.000 | 5.755 | +0.245 |
| self_inverse | 0.029 | 0.039 | -0.010 |
