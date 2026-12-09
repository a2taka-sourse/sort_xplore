//! Strategy items 1 and 2 (and the data for item 7).
//!
//! For size n (7 by default) with the exact (n-1)-table:
//!   static bound  h(S) = max(bp, 1-deletion)(S) max the same on S^-1.
//! "Misses" are states with h(S) < d(S).
//! Item 1: dead-end certificate. One IDA* iteration with bound L = h(S) that exhausts
//!   without reaching the goal proves d(S) >= L + 1 (only edges keeping g + h <= L survive,
//!   the "tight" edges). Proof size = nodes of that iteration.
//! Item 2: features of misses vs a control group with the same distance where h is tight.
//! Output: results/exp12_n{n}_features.csv (one row per miss / control) and a summary.
use sort_xplore::bp::*;

struct Lcg(u64);
impl Lcg {
    fn next(&mut self, b: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % b
    }
}

fn h(s: &[i8], t: &Table) -> u32 {
    static_lb(s, Some(t), true)
}

/// One bounded DFS iteration; returns (reached goal, nodes, tight-children count per depth).
fn iteration(s: &[i8], bound: u32, t: &Table, budget: u64) -> (Option<bool>, u64, Vec<u64>, u64) {
    let mut nodes = 0u64;
    let mut per_depth = vec![0u64; bound as usize + 2];
    let mut merges = 0u64;
    let mut seen = std::collections::HashSet::new();
    fn dfs(s: &mut Vec<i8>, g: u32, bound: u32, last: usize, t: &Table, nodes: &mut u64, per_depth: &mut Vec<u64>,
           seen: &mut std::collections::HashSet<(usize, u32)>, merges: &mut u64, budget: u64) -> Option<bool> {
        *nodes += 1;
        if *nodes > budget { return None; }
        if s.iter().enumerate().all(|(i, &v)| v == (i + 1) as i8) { return Some(true); }
        if g + h(s, t) > bound { return Some(false); }
        per_depth[g as usize] += 1;
        if !seen.insert((rank(s), g)) { *merges += 1; }
        let n = s.len();
        for k in 1..=n {
            if k == last { continue; }
            flip_in_place(s, k);
            let r = dfs(s, g + 1, bound, k, t, nodes, per_depth, seen, merges, budget);
            flip_in_place(s, k);
            match r { Some(true) => return Some(true), None => return None, _ => {} }
        }
        Some(false)
    }
    let mut x = s.to_vec();
    let r = dfs(&mut x, 0, bound, 0, t, &mut nodes, &mut per_depth, &mut seen, &mut merges, budget);
    (r, nodes, per_depth, merges)
}

fn features(s: &[i8]) -> Vec<f64> {
    let n = s.len();
    let adj = (0..n - 1).filter(|&i| s[i + 1] == s[i] + 1).count() + (s[n - 1] == n as i8) as usize;
    let anti = (0..n - 1).filter(|&i| s[i + 1] == s[i] - 1).count();
    let neg = s.iter().filter(|&&x| x < 0).count();
    // cycles of the unsigned permutation
    let mut seen = vec![false; n];
    let mut cycles = 0;
    for i in 0..n {
        if !seen[i] { cycles += 1; let mut j = i; while !seen[j] { seen[j] = true; j = (s[j].abs() - 1) as usize; } }
    }
    // clans: maximal runs linked by anti-adjacency (length >= 2)
    let mut clans = 0; let mut i = 0;
    while i + 1 < n { if s[i + 1] == s[i] - 1 { clans += 1; while i + 1 < n && s[i + 1] == s[i] - 1 { i += 1; } } i += 1; }
    let inv = inverse(s);
    let self_inverse = (inv == s) as usize;
    vec![adj as f64, anti as f64, neg as f64, cycles as f64, clans as f64, (s[0] < 0) as usize as f64,
         (s[n - 1] == n as i8) as usize as f64, breakpoints(s) as f64, breakpoints(&inv) as f64, self_inverse as f64]
}
const FEAT: [&str; 10] = ["adj", "anti", "neg", "cycles", "clans", "top_neg", "bottom_ok", "bp", "bp_inv", "self_inverse"];

fn main() {
    let dir = "D:/tools/sort_xplore_data";
    let n: usize = std::env::args().nth(1).map(|s| s.parse().unwrap()).unwrap_or(7);
    let tn = Table::load_or_build(n, dir, 16);
    let ts = Table::load_or_build(n - 1, dir, 16);
    let total = num_states(n);
    let mut misses = Vec::new();
    let mut tight_by_d: Vec<Vec<usize>> = vec![Vec::new(); 32];
    for idx in 0..total {
        let s = unrank(n, idx);
        let d = tn.dist[idx] as u32;
        let hv = h(&s, &ts);
        assert!(hv <= d);
        if hv < d { misses.push(idx); } else { tight_by_d[d as usize].push(idx); }
    }
    println!("# Items 1-2, n = {n}\n");
    println!("states {total}; static bound h = max(bp, 1-deletion) on S and S^-1; misses (h < d): {}\n", misses.len());
    // gap histogram
    let mut gap = [0usize; 8];
    for &idx in &misses { let s = unrank(n, idx); gap[(tn.dist[idx] as u32 - h(&s, &ts)) as usize] += 1; }
    println!("gap d - h histogram (1..): {:?}\n", &gap[1..]);

    // item 1: dead-end certificates
    let budget = 2_000_000u64;
    let mut proved_plus1 = 0usize;
    let mut proved_exact = 0usize;
    let mut sizes = Vec::new();
    let mut csv = String::from("idx,group,d,h,");
    csv.push_str(&FEAT.join(","));
    csv.push_str(",root_tight,depth1_tight,depth2_tight,depth3_tight,merges,proof_nodes\n");
    let mut rng = Lcg(12);
    let mut rows: Vec<(usize, &str)> = misses.iter().map(|&i| (i, "miss")).collect();
    // control: same distance, tight bound, same count per distance
    for &idx in &misses {
        let d = tn.dist[idx] as usize;
        let pool = &tight_by_d[d];
        if !pool.is_empty() { rows.push((pool[rng.next(pool.len())], "control")); }
    }
    for &(idx, group) in &rows {
        let s = unrank(n, idx);
        let d = tn.dist[idx] as u32;
        let hv = h(&s, &ts);
        // proof that d >= hv + 1 (only meaningful for misses; for controls the iteration succeeds)
        let (r, nodes, per_depth, merges) = iteration(&s, hv, &ts, budget);
        if group == "miss" {
            match r {
                Some(false) => { proved_plus1 += 1; sizes.push(nodes); }
                Some(true) => panic!("goal reached within bound {hv} but d = {d}"),
                None => {}
            }
            // can successive iterations reach the exact value within budget?
            let mut b = hv; let mut ok = true;
            while b < d { match iteration(&s, b, &ts, budget).0 { Some(false) => b += 1, _ => { ok = false; break; } } }
            if ok { proved_exact += 1; }
        }
        let f = features(&s);
        let pd = |i: usize| per_depth.get(i).copied().unwrap_or(0);
        csv.push_str(&format!("{idx},{group},{d},{hv},{},{},{},{},{},{},{}\n",
            f.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(","), pd(0), pd(1), pd(2), pd(3), merges,
            if group == "miss" { nodes } else { 0 }));
    }
    sizes.sort_unstable();
    let med = sizes.get(sizes.len() / 2).copied().unwrap_or(0);
    println!("## Item 1: dead-end certificates (one IDA* iteration at bound h, budget {budget} nodes)\n");
    println!("- misses whose bound is lifted to h+1 by a dead-end tree: {proved_plus1}/{}", misses.len());
    println!("- misses lifted all the way to the exact distance by successive dead-end trees: {proved_exact}/{}", misses.len());
    println!("- proof size (nodes): median {med}, max {}\n", sizes.last().copied().unwrap_or(0));

    // item 2: feature comparison
    let mut sum_m = vec![0f64; FEAT.len()]; let mut sum_c = vec![0f64; FEAT.len()];
    let (mut nm, mut nc) = (0f64, 0f64);
    for &(idx, group) in &rows {
        let f = features(&unrank(n, idx));
        let acc = if group == "miss" { nm += 1.0; &mut sum_m } else { nc += 1.0; &mut sum_c };
        for i in 0..f.len() { acc[i] += f[i]; }
    }
    println!("## Item 2: misses vs control (same distance, bound tight)\n");
    println!("| feature | miss mean | control mean | difference |");
    println!("|---|---:|---:|---:|");
    for i in 0..FEAT.len() {
        println!("| {} | {:.3} | {:.3} | {:+.3} |", FEAT[i], sum_m[i] / nm, sum_c[i] / nc, sum_m[i] / nm - sum_c[i] / nc);
    }
    std::fs::write(format!("results/exp12_n{n}_features.csv"), csv).unwrap();
}
