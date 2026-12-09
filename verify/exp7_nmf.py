"""Strategy item 7: order dead-end proof attempts under a node budget.

Input: results/exp7_n{n}.csv from examples/exp7_budget.rs (adjacency-free stacks, one attempt each).
Train on a random half of n=7, test on the other half and on n=8 (other size, never seen).
Orderings (all see the same cheap features; probe cost is the same for every ordering, so it is
reported but not charged):
  random, branch count asc, merge count desc (baselines named in the strategy note),
  nmf: NMF of the feature matrix -> per-component proof rate and mean cost on the training rows,
       score = predicted proof rate / predicted cost,
  logit: plain logistic regression + linear cost model on the raw features (is NMF needed at all?),
  oracle: proved stacks first, cheapest first (upper limit).
Metric: proofs found within budget B = fraction of the total attempt cost of the pool.
"""
import sys
import numpy as np
from sklearn.decomposition import NMF
from sklearn.linear_model import LogisticRegression, LinearRegression

FEAT = ["h", "anti", "anti_inv", "neg", "cycles", "clans", "top_neg", "bottom_flipped", "self_inverse",
        "root_branch", "depth2_nodes", "depth2_merges"]
FRACS = [0.01, 0.05, 0.10, 0.25, 0.50]


def load(path):
    a = np.genfromtxt(path, delimiter=",", names=True)
    # A stack with no surviving depth-2 node is already proved by the probe itself (same for every
    # ordering, free); the comparison is about the rest.
    decided = a["depth2_nodes"] == 0
    assert (a["proved"][decided] == 1).all()
    print(f"{path}: probe already proves {decided.sum()} of {len(a)}; {(~decided).sum()} remain")
    a = a[~decided]
    X = np.column_stack([a[f] for f in FEAT]).astype(float)
    return X, a["proved"].astype(int), a["cost"].astype(float), a["probe_cost"].astype(float)


def proofs_within(order, proved, cost, budget):
    c = np.cumsum(cost[order])
    k = np.searchsorted(c, budget, side="right")
    return int(proved[order[:k]].sum())


def evaluate(name, scores, proved, cost, rows):
    total = cost.sum()
    order = np.argsort(-scores, kind="stable")
    rows.setdefault(name, []).extend(proofs_within(order, proved, cost, f * total) for f in FRACS)


def main():
    rng = np.random.default_rng(7)
    X7, p7, c7, pc7 = load("results/exp7_n7.csv")
    X8, p8, c8, pc8 = load("results/exp7_n8.csv")
    idx = rng.permutation(len(p7))
    tr, te = idx[: len(idx) // 2], idx[len(idx) // 2:]
    scale = X7[tr].max(axis=0); scale[scale == 0] = 1
    out = ["# Item 7: ordering dead-end proof attempts under a node budget\n"]
    out.append("Pool = adjacency-free stacks. One attempt = one bounded DFS at bound h; a proof lifts the lower bound by 1.")
    out.append("Stacks the depth-2 probe already proves (no surviving depth-2 node) are removed: the probe is free and the same for every ordering.")
    out.append("Budget = fraction of the total attempt cost of the pool. Numbers = proofs found within the budget.\n")
    out.append(f"- n=7 train {len(tr)}, test {len(te)} (proof rate {p7[te].mean():.3f}); n=8 sample {len(p8)} (proof rate {p8.mean():.3f})")
    out.append(f"- mean attempt cost: n=7 {c7.mean():.1f}, n=8 {c8.mean():.1f} nodes; probe cost (same for all orderings) n=7 {pc7.mean():.1f}, n=8 {pc8.mean():.1f}\n")

    models = {}
    for k in (2, 3, 4, 6, 8):
        nmf = NMF(n_components=k, init="nndsvda", max_iter=800, random_state=0)
        W = nmf.fit_transform(X7[tr] / scale)
        clf = LogisticRegression(max_iter=2000).fit(W, p7[tr])
        reg = LinearRegression(positive=True).fit(W, np.log(c7[tr]))
        models[f"nmf k={k}"] = (nmf, clf, reg)
    lclf = LogisticRegression(max_iter=4000).fit(X7[tr] / scale, p7[tr])
    lreg = LinearRegression().fit(X7[tr] / scale, np.log(c7[tr]))

    for label, X, p, c in (("n=7 held-out half", X7[te], p7[te], c7[te]), ("n=8 sample (other size)", X8, p8, c8)):
        rows = {}
        Xs = X / scale
        evaluate("random", rng.random(len(p)), p, c, rows)
        evaluate("branch count (fewest first)", -X[:, FEAT.index("root_branch")], p, c, rows)
        evaluate("merge count (most first)", X[:, FEAT.index("depth2_merges")], p, c, rows)
        for name, (nmf, clf, reg) in models.items():
            W = nmf.transform(Xs)
            evaluate(name, clf.predict_proba(W)[:, 1] / np.exp(reg.predict(W)), p, c, rows)
        evaluate("logistic on raw features", lclf.predict_proba(Xs)[:, 1] / np.exp(lreg.predict(Xs)), p, c, rows)
        oracle = np.where(p == 1, 1e9 - c, -c)
        evaluate("oracle", oracle, p, c, rows)
        out.append(f"## {label} ({p.sum()} provable of {len(p)})\n")
        out.append("| ordering | " + " | ".join(f"{int(f*100)}%" for f in FRACS) + " |")
        out.append("|---|" + "---:|" * len(FRACS))
        for name, v in rows.items():
            out.append(f"| {name} | " + " | ".join(str(x) for x in v) + " |")
        out.append("")

    nmf, clf, reg = models["nmf k=4"]
    out.append("## NMF k=4 components (feature loadings, scaled; proof-rate coefficient; log-cost coefficient)\n")
    out.append("| comp | top loadings | logit coef | log-cost coef |")
    out.append("|---:|---|---:|---:|")
    for j, row in enumerate(nmf.components_):
        top = np.argsort(-row)[:4]
        out.append(f"| {j} | " + ", ".join(f"{FEAT[i]} {row[i]:.2f}" for i in top)
                   + f" | {clf.coef_[0][j]:+.2f} | {reg.coef_[j]:+.2f} |")
    text = "\n".join(out) + "\n"
    open("results/exp7_nmf.md", "w", encoding="utf-8").write(text)
    print(text)


if __name__ == "__main__":
    main()
