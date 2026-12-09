import ast
import os
import re

html = open("dobbelaere.html", encoding="utf-8").read()
rows = re.findall(r'<tr id="(N(?:2[5-9]|3[0-2])[^"]+)">(.*?)</tr>', html, re.S)
os.makedirs("targets_25_32", exist_ok=True)
print(f"Found {len(rows)} networks for n=25..32:")
for rid, body in rows:
    layers = re.findall(r"\[[^\]]+\]", body)
    pairs = []
    n_layers = 0
    for layer in layers:
        try:
            parsed = ast.literal_eval(layer)
            if isinstance(parsed, list) and all(isinstance(x, tuple) and len(x) == 2 for x in parsed):
                pairs.extend(parsed)
                n_layers += 1
        except Exception:
            pass
    if pairs:
        path = os.path.join("targets_25_32", f"{rid}.txt")
        with open(path, "w", encoding="utf-8") as f:
            for a, b in pairs:
                f.write(f"({a}, {b})\n")
        print(f"  {rid}: CEs={len(pairs)}, layers={n_layers}")
