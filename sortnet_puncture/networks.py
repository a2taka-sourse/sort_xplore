"""Canonical sorting networks and Batcher odd-even mergesort generator."""
from typing import List, Tuple

Comparator = Tuple[int, int]
Network = List[Comparator]


def batcher_odd_even_network(n: int) -> Network:
    """Generate Batcher's odd-even mergesort network for any n >= 2 (padded to power of 2, then pruned)."""
    m = 1
    while m < n:
        m <<= 1
    net: Network = []
    p = 1
    while p < m:
        k = p
        while k >= 1:
            j_start = k % p
            for j in range(j_start, m - k, 2 * k):
                for i in range(min(k, m - j - k)):
                    if (i + j) // (2 * p) == (i + j + k) // (2 * p):
                        a, b = i + j, i + j + k
                        if a < n and b < n:
                            net.append((a, b))
            k >>= 1
        p <<= 1
    return net


# Canonical n=9 optimal 25-comparator network (Floyd / Knuth / Codish et al. S(9)=25)
NET_9_OPT_25: Network = [
    (0, 1), (3, 4), (6, 7), (1, 2), (4, 5), (7, 8), (0, 1), (3, 4), (6, 7),
    (0, 3), (3, 6), (0, 3), (1, 4), (4, 7), (1, 4), (2, 5), (5, 8), (2, 5),
    (1, 3), (5, 7), (2, 6), (4, 6), (2, 4), (2, 3), (5, 6),
]

# Al-Haj Baddar (2009) / Dobbelaere live table n=17, 71-comparator (depth 12) network
# (Included as a starter frontier target; can also load any network from Dobbelaere's live table)
def load_network_from_text(text: str) -> Network:
    """Parse Dobbelaere-style `[(i,j),(k,l),...]` or line-separated comparator lists."""
    import re
    pairs = re.findall(r"\(\s*(\d+)\s*,\s*(\d+)\s*\)", text)
    return [(min(int(a), int(b)), max(int(a), int(b))) for a, b in pairs]
