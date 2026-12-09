"""Independent checker for item-1 dead-end certificates (shares no code with the Rust side).

For each stack S of size n listed as a 'miss' in results/exp12_n{n}_features.csv:
  1. build the exact (n-1)-table with its own BFS (dict over tuples),
  2. compute h(S) = max(breakpoints, 1-deletion) on S and on S^-1,
  3. check that h matches the CSV,
  4. re-run one bounded DFS at bound h (no immediate undo) and confirm it never reaches
     the goal -> d(S) >= h + 1.
Optionally (--exact) also confirm d(S) with its own BFS for size n.
Usage: py -I check_deadend.py <csv> <n> [sample_size] [--exact]
"""
import csv
import random
import sys
from collections import deque


def flip(s, k):
    return tuple(-x for x in reversed(s[:k])) + s[k:]


def bfs_table(n):
    goal = tuple(range(1, n + 1))
    dist = {goal: 0}
    q = deque([goal])
    while q:
        s = q.popleft()
        for k in range(1, n + 1):
            t = flip(s, k)
            if t not in dist:
                dist[t] = dist[s] + 1
                q.append(t)
    return dist


def unrank(n, idx):
    signs = idx & ((1 << n) - 1)
    r = idx >> n
    digits = [0] * n
    for i in range(n - 1, -1, -1):
        digits[i] = r % (n - i)
        r //= n - i
    avail = list(range(1, n + 1))
    out = []
    for i in range(n):
        v = avail.pop(digits[i])
        out.append(-v if (signs >> i) & 1 else v)
    return tuple(out)


def breakpoints(s):
    n = len(s)
    bp = sum(1 for i in range(n - 1) if s[i + 1] != s[i] + 1)
    return bp + (1 if s[-1] != n else 0)


def delete(s, p):
    return tuple((x - 1 if x > 0 else x + 1) if abs(x) > p else x for x in s if abs(x) != p)


def inverse(s):
    inv = [0] * len(s)
    for i, x in enumerate(s):
        inv[abs(x) - 1] = -(i + 1) if x < 0 else (i + 1)
    return tuple(inv)


def h(s, small):
    best = 0
    for t in (s, inverse(s)):
        best = max(best, breakpoints(t), max(small[delete(t, p)] for p in range(1, len(t) + 1)))
    return best


def bounded_dfs(s, bound, small, budget=5_000_000):
    """True if the goal is reachable within `bound` flips under the pruning rule."""
    n = len(s)
    goal = tuple(range(1, n + 1))
    count = 0
    stack = [(s, 0, 0)]
    while stack:
        cur, g, last = stack.pop()
        count += 1
        if count > budget:
            raise RuntimeError("budget exceeded")
        if cur == goal:
            return True
        if g + h(cur, small) > bound:
            continue
        for k in range(1, n + 1):
            if k != last:
                stack.append((flip(cur, k), g + 1, k))
    return False


def main():
    path, n = sys.argv[1], int(sys.argv[2])
    sample = int(sys.argv[3]) if len(sys.argv) > 3 and sys.argv[3].isdigit() else 2000
    exact = "--exact" in sys.argv
    small = bfs_table(n - 1)
    big = bfs_table(n) if exact else None
    rows = [r for r in csv.DictReader(open(path, encoding="utf-8")) if r["group"] == "miss"]
    random.seed(1)
    # always include the largest proofs
    rows.sort(key=lambda r: -int(r["proof_nodes"]))
    chosen = rows[:50] + random.sample(rows[50:], min(sample, max(0, len(rows) - 50)))
    ok = 0
    for r in chosen:
        s = unrank(n, int(r["idx"]))
        hv = h(s, small)
        assert hv == int(r["h"]), (s, hv, r["h"])
        assert not bounded_dfs(s, hv, small), ("goal reachable", s, hv)
        if big is not None:
            assert big[s] == int(r["d"]) and big[s] >= hv + 1
        ok += 1
    print(f"checked {ok} certificates (n={n}): every bounded search at bound h failed, so d >= h+1"
          + (" ; distances match an independent BFS" if exact else ""))


if __name__ == "__main__":
    main()
