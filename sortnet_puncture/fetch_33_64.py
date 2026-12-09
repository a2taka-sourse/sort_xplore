import ast
import os
import re
import urllib.request

url = "https://bertdobbelaere.github.io/sorting_networks_extended.html"
html = urllib.request.urlopen(url, timeout=25).read().decode("utf-8", "ignore")
with open("dobbelaere_ext.html", "w", encoding="utf-8") as f:
    f.write(html)

rows = re.findall(r'<tr id="(N\d+[^"]+)">(.*?)</tr>', html, re.S)
os.makedirs("targets_33_64", exist_ok=True)
print(f"Found {len(rows)} extended networks:")
for rid, body in rows:
    n = int(re.match(r"N(\d+)", rid).group(1))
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
        path = os.path.join("targets_33_64", f"{rid}.txt")
        with open(path, "w", encoding="utf-8") as f:
            for a, b in pairs:
                f.write(f"({a}, {b})\n")
        if 33 <= n <= 52:
            print(f"  {rid}: n={n}, CEs={len(pairs)}, layers={n_layers}")
