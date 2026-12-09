# Burnt Pancake n=10 Exact Table & n=13, 14 IDA* Study (workstation)

- Total states: `3715891200`
- Table(10) build/load time (4 threads): `2303.2s`
- Exact diameter `D(10)`: `18`
- `d(-I_10)`: `18`
- Number of states at max distance `18`: `1`

## 1. Exact Distance Distribution for n=10

| distance d | exact count |
|---:|---:|
| 0 | 1 |
| 1 | 10 |
| 2 | 90 |
| 3 | 810 |
| 4 | 6885 |
| 5 | 51960 |
| 6 | 359928 |
| 7 | 2193534 |
| 8 | 11738418 |
| 9 | 53257425 |
| 10 | 198586153 |
| 11 | 570362563 |
| 12 | 1138201788 |
| 13 | 1282857296 |
| 14 | 435390455 |
| 15 | 22703532 |
| 16 | 179828 |
| 17 | 523 |
| 18 | 1 |

### Sample Diameter States (up to 20)
- `[-1, -2, -3, -4, -5, -6, -7, -8, -9, -10]`

## 2. n=10 Lower-Bound Miss Rate (200,000 random states)

- `breakpoints` misses: `199515` / `200000`
- `H1` (window del `Table(9)`) misses: `54139` / `200000`
- `H2` (`H1` + inverse `S^-1`) misses: `54139` / `200000`

## 3. Exact IDA* Effort on n=13 and n=14: H2(Table(9)) vs H2(Table(10))

| n | instances | mean d | H2(T9) nodes | H2(T10) nodes | node ratio T10/T9 | H2(T9) time | H2(T10) time | time ratio |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 13 | 16 | 15.94 | 1572800558 | 59070278 | 0.038 | 4486.1s | 115.6s | 0.026 |
