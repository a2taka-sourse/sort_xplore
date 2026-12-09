//! Strategy item 10 (small sizes): gap-keeping two-plate insertions.
//!
//! gap(S) = T(n) - d(S), T(n) = diameter (= d(-I_n) for n <= 9). An infinite family of exceptions
//! (gap < 0) would follow from an insertion rule S_n -> S_{n+2} that keeps the gap
//! (d grows by T(n+2) - T(n), which is 3 for odd n by Jäger-Oijid). Here, for every source with
//! gap <= 2 and every two-plate insertion (values, positions, signs), we record the insertions that
//! keep or lower the gap, and follow chains n -> n+2 -> n+4 within the exact tables (n <= 9).
use sort_xplore::bp::*;
use std::collections::{BTreeMap, BTreeSet};

fn insert2(s: &[i8], a: i8, b: i8, pa: usize, pb: usize, sa: i8, sb: i8) -> Stack {
    let m = s.len() + 2;
    let others: Vec<i8> = (1..=m as i8).filter(|&v| v != a && v != b).collect();
    let mut it = s.iter();
    (0..m)
        .map(|p| {
            if p == pa { sa * a } else if p == pb { sb * b } else {
                let &x = it.next().unwrap();
                let v = others[(x.abs() - 1) as usize];
                if x < 0 { -v } else { v }
            }
        })
        .collect()
}

fn main() {
    let dir = "D:/tools/sort_xplore_data";
    let tables: Vec<Table> = (1..=9).map(|n| Table::load_or_build(n, dir, 16)).collect();
    let tab = |n: usize| &tables[n - 1];
    println!("# Item 10: gap-keeping two-plate insertions (n -> n+2, exact tables)\n");
    println!("| n -> n+2 | T(n) | T(n+2) | sources gap 0 / 1 / 2 | sources with a gap-keeping insertion, gap 0 / 1 / 2 | gap-lowering insertions | targets reached (not -I) |");
    println!("|---|---:|---:|---|---|---:|---:|");
    // keep[n] = gap-keeping edges from size n to n+2
    let mut keep: BTreeMap<usize, Vec<(usize, usize)>> = BTreeMap::new();
    for n in 3..=7usize {
        let (tn, tm) = (tab(n), tab(n + 2));
        let (t_n, t_m) = (tn.diameter() as i32, tm.diameter() as i32);
        let m = n + 2;
        let mut src = [0u64; 3]; let mut with = [0u64; 3]; let mut lower = 0u64;
        let mut edges = BTreeSet::new();
        for idx in 0..num_states(n) {
            let gap = t_n - tn.dist[idx] as i32;
            if gap > 2 { continue; }
            src[gap as usize] += 1;
            let s = unrank(n, idx);
            let mut any = false;
            for a in 1..=m as i8 { for b in (a + 1)..=m as i8 { for pa in 0..m { for pb in 0..m {
                if pa == pb { continue; }
                for sa in [-1i8, 1] { for sb in [-1i8, 1] {
                    let t = insert2(&s, a, b, pa, pb, sa, sb);
                    let gt = t_m - tm.d(&t) as i32;
                    if gt <= gap { any = true; edges.insert((idx, rank(&t))); }
                    if gt < gap { lower += 1; }
                }}
            }}}}
            if any { with[gap as usize] += 1; }
        }
        let mi = rank(&minus_identity(m));
        let targets: BTreeSet<usize> = edges.iter().map(|&(_, t)| t).filter(|&t| t != mi).collect();
        println!("| {n} -> {m} | {t_n} | {t_m} | {} / {} / {} | {} / {} / {} | {lower} | {} |",
                 src[0], src[1], src[2], with[0], with[1], with[2], targets.len());
        keep.insert(n, edges.into_iter().collect());
    }
    println!("\n## Chains n -> n+2 -> n+4 that keep the gap\n");
    for n in 3..=5usize {
        let e1 = &keep[&n];
        let e2: BTreeSet<usize> = keep[&(n + 2)].iter().map(|&(s, _)| s).collect();
        let mut by_gap: BTreeMap<i32, (u64, u64)> = BTreeMap::new();
        let mut examples = Vec::new();
        for &(s, t) in e1 {
            if !e2.contains(&t) { continue; }
            let g = tab(n).diameter() as i32 - tab(n).dist[s] as i32;
            let nonid = unrank(n + 2, t) != minus_identity(n + 2);
            let ent = by_gap.entry(g).or_insert((0, 0));
            ent.0 += 1; if nonid { ent.1 += 1; }
            if nonid && examples.len() < 5 { examples.push(format!("{:?} -> {:?}", unrank(n, s), unrank(n + 2, t))); }
        }
        println!("- {n} -> {} -> {}: two-step chains by source gap (all, middle not -I): {:?}", n + 2, n + 4, by_gap);
        for x in examples { println!("  - {x}"); }
    }
}
