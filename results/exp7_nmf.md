# Item 7: ordering dead-end proof attempts under a node budget

Pool = adjacency-free stacks. One attempt = one bounded DFS at bound h; a proof lifts the lower bound by 1.
Stacks the depth-2 probe already proves (no surviving depth-2 node) are removed: the probe is free and the same for every ordering.
Budget = fraction of the total attempt cost of the pool. Numbers = proofs found within the budget.

- n=7 train 108318, test 108318 (proof rate 0.094); n=8 sample 115040 (proof rate 0.075)
- mean attempt cost: n=7 36.5, n=8 45.9 nodes; probe cost (same for all orderings) n=7 48.0, n=8 58.0

## n=7 held-out half (10206 provable of 108318)

| ordering | 1% | 5% | 10% | 25% | 50% |
|---|---:|---:|---:|---:|---:|
| random | 106 | 487 | 1003 | 2511 | 5041 |
| branch count (fewest first) | 70 | 349 | 721 | 1825 | 5265 |
| merge count (most first) | 101 | 527 | 1023 | 2490 | 5090 |
| nmf k=2 | 145 | 618 | 1363 | 3401 | 5623 |
| nmf k=3 | 226 | 1095 | 2097 | 3086 | 5746 |
| nmf k=4 | 351 | 1225 | 2224 | 4112 | 6491 |
| nmf k=6 | 416 | 1371 | 2356 | 4428 | 6759 |
| nmf k=8 | 351 | 1295 | 2276 | 3864 | 5990 |
| logistic on raw features | 711 | 2658 | 3951 | 7361 | 9852 |
| oracle | 1918 | 7105 | 10206 | 10206 | 10206 |

## n=8 sample (other size) (8674 provable of 115040)

| ordering | 1% | 5% | 10% | 25% | 50% |
|---|---:|---:|---:|---:|---:|
| random | 77 | 437 | 852 | 2170 | 4279 |
| branch count (fewest first) | 77 | 268 | 505 | 1278 | 4021 |
| merge count (most first) | 186 | 626 | 1123 | 2381 | 4510 |
| nmf k=2 | 74 | 507 | 1127 | 2911 | 4662 |
| nmf k=3 | 164 | 965 | 1566 | 2480 | 4566 |
| nmf k=4 | 252 | 1002 | 1822 | 3352 | 5409 |
| nmf k=6 | 313 | 1146 | 1890 | 3514 | 5512 |
| nmf k=8 | 247 | 1015 | 1701 | 3064 | 4780 |
| logistic on raw features | 496 | 2399 | 4059 | 6234 | 8174 |
| oracle | 2051 | 7156 | 8674 | 8674 | 8674 |

## NMF k=4 components (feature loadings, scaled; proof-rate coefficient; log-cost coefficient)

| comp | top loadings | logit coef | log-cost coef |
|---:|---|---:|---:|
| 0 | h 22.35, neg 14.35, root_branch 13.26, cycles 10.74 | -1.89 | +25.83 |
| 1 | top_neg 18.09, neg 3.33, h 1.80, cycles 0.79 | -2.51 | +1.62 |
| 2 | bottom_flipped 11.77, cycles 2.53, h 2.18, neg 1.75 | +11.97 | +3.27 |
| 3 | clans 7.59, h 5.37, anti_inv 4.19, anti 4.19 | +11.63 | +7.19 |
