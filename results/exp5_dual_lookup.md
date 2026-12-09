## (a) Lower-bound misses (bound < true distance)

Bounds: A = 1-deletion + 3-ply look-ahead; B = max(A(S), A(S^-1)); C = look-ahead using deletion of S and S^-1 at every node.

| n | states checked | A misses | B misses | resolved by inverse | C misses | time A | time B-extra |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 6 | 46080 | 387 | 265 | 122 | 265 | 5.2s | 5.2s |
| 7 | 645120 | 4398 | 2338 | 2060 | 2338 | 172.1s | 172.2s |
| 8 | 100000 | 439 | 190 | 249 | 190 | 45.4s | 45.3s |

## (b) IDA* effort without a full table (window deletion with the 9-table)

H1 = max(breakpoints, window deletion); H2 = H1 plus the same bound on S^-1.

| n | stacks | mean d | H1 nodes | H2 nodes | node ratio H2/H1 | H1 time | H2 time | time ratio |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 10 | 30 | 12.6 | 5705 | 5705 | 1.000 | 0.1s | 0.1s | 0.937 |
| 11 | 30 | 13.5 | 1354233 | 233989 | 0.173 | 1.4s | 0.4s | 0.295 |
| 12 | 12 | 14.9 | 196791442 | 37724339 | 0.192 | 298.8s | 89.8s | 0.300 |
