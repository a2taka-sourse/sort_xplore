//! Item 2 refined: among adjacency-free stacks (bp = n), which structure makes the
//! deletion bound fail? Miss rate grouped by anti-adjacency count and deletion profile.
use sort_xplore::bp::*;
use std::collections::BTreeMap;

fn main() {
    let dir = "D:/tools/sort_xplore_data";
    for n in [6usize, 7, 8] {
        let tn = Table::load_or_build(n, dir, 16);
        let ts = Table::load_or_build(n - 1, dir, 16);
        let total = num_states(n);
        let step = if n == 8 { 7 } else { 1 };
        // key: (anti-adjacencies on S, anti on S^-1, #deletions achieving d-1 on S) -> (count, misses)
        let mut by_anti: BTreeMap<(usize, usize), (u64, u64)> = BTreeMap::new();
        let mut by_profile: BTreeMap<usize, (u64, u64)> = BTreeMap::new();
        let mut adjacency_with_miss = 0u64;
        let (mut free, mut free_miss) = (0u64, 0u64);
        for idx in (0..total).step_by(step) {
            let s = unrank(n, idx);
            let d = tn.dist[idx] as u32;
            let hv = static_lb(&s, Some(&ts), true);
            let miss = hv < d;
            if breakpoints(&s) < n as u32 {
                if miss { adjacency_with_miss += 1; }
                continue;
            }
            free += 1;
            if miss { free_miss += 1; }
            let anti = |x: &[i8]| (0..n - 1).filter(|&i| x[i + 1] == x[i] - 1).count();
            let inv = inverse(&s);
            let e = by_anti.entry((anti(&s), anti(&inv))).or_insert((0, 0));
            e.0 += 1; if miss { e.1 += 1; }
            // how many single deletions keep distance d-1 (the best possible)
            let best_del = (1..=n as i8).filter(|&p| ts.d(&delete(&s, p)) as u32 + 1 == d).count();
            let e = by_profile.entry(best_del).or_insert((0, 0));
            e.0 += 1; if miss { e.1 += 1; }
        }
        println!("## n = {n}{}\n", if step > 1 { " (every 7th state)" } else { "" });
        println!("- stacks with an adjacency where the bound misses: {adjacency_with_miss} (adjacency => deletion bound exact)");
        println!("- adjacency-free stacks: {free}, of which misses: {free_miss} ({:.1}%)\n", 100.0 * free_miss as f64 / free as f64);
        println!("| anti-adj on S | anti-adj on S^-1 | adjacency-free stacks | miss rate |");
        println!("|---:|---:|---:|---:|");
        for ((a, b), (c, m)) in &by_anti { println!("| {a} | {b} | {c} | {:.3} |", *m as f64 / *c as f64); }
        println!("\n| deletions reaching d-1 | stacks | miss rate |");
        println!("|---:|---:|---:|");
        for (k, (c, m)) in &by_profile { println!("| {k} | {c} | {:.3} |", *m as f64 / *c as f64); }
        println!();
    }
}
