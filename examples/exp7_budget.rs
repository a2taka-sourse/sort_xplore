//! Strategy item 7 (data): which states to try a dead-end proof on, under a fixed node budget.
//!
//! Pool: adjacency-free stacks of size n (stacks with an adjacency never miss, see exp2_refine).
//! For each stack: h = static bound (bp, 1-deletion, on S and S^-1, with the (n-1)-table).
//! Attempt = one bounded DFS at bound h. Exhausted => proof that d >= h + 1 ("proved").
//! Cost = nodes of the attempt (whether it proves or finds a path).
//! Cheap features: 10 static ones, plus a probe of depth <= 2 (branch count at the root,
//! surviving nodes at depth 2, merges at depth 2). The probe is the same for every ordering.
//! Output: results/exp7_n{n}.csv. The ordering comparison (NMF vs branch / merge count) is in
//! verify/exp7_nmf.py.
use sort_xplore::bp::*;
use std::collections::HashSet;

fn h(s: &[i8], t: &Table) -> u32 { static_lb(s, Some(t), true) }

fn attempt(s: &[i8], bound: u32, t: &Table) -> (bool, u64) {
    fn dfs(s: &mut Vec<i8>, g: u32, bound: u32, last: usize, t: &Table, nodes: &mut u64) -> bool {
        *nodes += 1;
        if s.iter().enumerate().all(|(i, &v)| v == (i + 1) as i8) { return true; }
        if g + h(s, t) > bound { return false; }
        for k in 1..=s.len() {
            if k == last { continue; }
            flip_in_place(s, k);
            let r = dfs(s, g + 1, bound, k, t, nodes);
            flip_in_place(s, k);
            if r { return true; }
        }
        false
    }
    let mut x = s.to_vec();
    let mut nodes = 0;
    let found = dfs(&mut x, 0, bound, 0, t, &mut nodes);
    (!found, nodes)
}

/// Depth <= 2 probe: (root children with g + h <= bound, surviving depth-2 nodes, repeated states at depth 2).
fn probe(s: &[i8], bound: u32, t: &Table) -> (u32, u32, u32) {
    let n = s.len();
    let mut root = 0; let mut d2 = 0; let mut merges = 0;
    let mut seen = HashSet::new();
    for k in 1..=n {
        let c = flip(s, k);
        if 1 + h(&c, t) > bound { continue; }
        root += 1;
        for k2 in 1..=n {
            if k2 == k { continue; }
            let c2 = flip(&c, k2);
            if 2 + h(&c2, t) > bound { continue; }
            d2 += 1;
            if !seen.insert(rank(&c2)) { merges += 1; }
        }
    }
    (root, d2, merges)
}

fn features(s: &[i8]) -> Vec<u32> {
    let n = s.len();
    let anti = (0..n - 1).filter(|&i| s[i + 1] == s[i] - 1).count() as u32;
    let neg = s.iter().filter(|&&x| x < 0).count() as u32;
    let mut seen = vec![false; n];
    let mut cycles = 0;
    for i in 0..n {
        if !seen[i] { cycles += 1; let mut j = i; while !seen[j] { seen[j] = true; j = (s[j].abs() - 1) as usize; } }
    }
    let mut clans = 0; let mut i = 0;
    while i + 1 < n { if s[i + 1] == s[i] - 1 { clans += 1; while i + 1 < n && s[i + 1] == s[i] - 1 { i += 1; } } i += 1; }
    let inv = inverse(s);
    let anti_inv = (0..n - 1).filter(|&i| inv[i + 1] == inv[i] - 1).count() as u32;
    vec![anti, anti_inv, neg, cycles, clans, (s[0] < 0) as u32, (s[n - 1] == -(n as i8)) as u32, (inv == s) as u32]
}
const FEAT: [&str; 8] = ["anti", "anti_inv", "neg", "cycles", "clans", "top_neg", "bottom_flipped", "self_inverse"];

fn main() {
    let dir = "D:/tools/sort_xplore_data";
    let n: usize = std::env::args().nth(1).map(|s| s.parse().unwrap()).unwrap_or(7);
    let step: usize = std::env::args().nth(2).map(|s| s.parse().unwrap()).unwrap_or(1);
    let ts = Table::load_or_build(n - 1, dir, 16);
    let tn = if n <= 9 { Some(Table::load_or_build(n, dir, 16)) } else { None };
    let mut csv = String::from("idx,d,h,");
    csv.push_str(&FEAT.join(","));
    csv.push_str(",root_branch,depth2_nodes,depth2_merges,probe_cost,proved,cost\n");
    let (mut pool, mut proved) = (0u64, 0u64);
    let mut idx = 0;
    while idx < num_states(n) {
        let s = unrank(n, idx);
        let adj = (0..n - 1).any(|i| s[i + 1] == s[i] + 1) || s[n - 1] == n as i8;
        if !adj {
            pool += 1;
            let hv = h(&s, &ts);
            let (ok, cost) = attempt(&s, hv, &ts);
            let d = tn.as_ref().map(|t| t.dist[idx] as u32).unwrap_or(0);
            if let Some(_) = tn { assert_eq!(ok, hv < d, "attempt disagrees with table at {idx}"); }
            if ok { proved += 1; }
            let (r, d2, m) = probe(&s, hv, &ts);
            let probe_cost = 2 * n as u32 + r * (2 * n as u32 - 1);
            let f = features(&s);
            csv.push_str(&format!("{idx},{d},{hv},{},{r},{d2},{m},{probe_cost},{},{cost}\n",
                f.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(","), ok as u8));
        }
        idx += step;
    }
    std::fs::write(format!("results/exp7_n{n}.csv"), csv).unwrap();
    println!("n={n} step={step}: pool {pool}, proved {proved}");
}
