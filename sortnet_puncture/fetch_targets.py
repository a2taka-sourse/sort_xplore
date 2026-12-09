import ast
import re
import sortnet_puncture as sp

net9 = [
    (0, 1), (6, 7), (4, 5), (2, 3), (0, 2), (1, 3), (4, 6), (5, 7),
    (1, 2), (0, 4), (1, 5), (3, 7), (2, 6), (2, 4), (3, 5), (1, 2),
    (0, 8), (4, 8), (6, 8), (5, 8), (2, 4), (3, 6), (1, 2), (3, 4),
    (5, 6), (7, 8),
]
print("n9 26CE scalar verify:", sp.verify_network_scalar_crosscheck(9, net9))

html = open("dobbelaere.html", encoding="utf-8").read()
rows = re.findall(r'<tr id="(N1[78][^"]+)">(.*?)</tr>', html, re.S)
print("N17/18 rows:", [r[0] for r in rows])
for rid, body in rows:
    layers = re.findall(r"\[[^\]]+\]", body)
    pairs = []
    for layer in layers:
        try:
            parsed = ast.literal_eval(layer)
            if isinstance(parsed, list) and all(isinstance(x, tuple) and len(x) == 2 for x in parsed):
                pairs.extend(parsed)
        except Exception:
            pass
    if pairs:
        fname = f"target_{rid}.txt"
        with open(fname, "w", encoding="utf-8") as f:
            for a, b in pairs:
                f.write(f"({a}, {b})\n")
        n = int(rid[1:3])
        print(f"Saved {fname}: n={n}, len={len(pairs)}")
