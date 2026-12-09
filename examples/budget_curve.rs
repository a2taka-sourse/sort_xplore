//! "How many flips buy how much walking?"
//! Budget curve: shortest walk with total flips <= B, relative to delivering in bundle order.
//! n = 12: exact front vs budgeted local search (validation).
//! n = 42 (whole classroom): budgeted local search, warm-started from the previous budget.
use sort_xplore::grid::{Pick, WarehouseGrid};
use sort_xplore::joint::{budget_front, budget_local_search, JointInstance};
use sort_xplore::route::{ratliff_rosenthal_route, route_s_shape};

struct Lcg(u64);
impl Lcg {
    fn next(&mut self, bound: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % bound
    }
    fn shuffle(&mut self, v: &mut [usize]) {
        for i in (1..v.len()).rev() {
            let j = self.next(i + 1);
            v.swap(i, j);
        }
    }
}

fn idx_order(picks: &[Pick], order: &[Pick]) -> Vec<usize> {
    order.iter().map(|p| picks.iter().position(|x| x == p).unwrap()).collect()
}

fn curve(inst: &JointInstance, bundle: &[usize], extra: &[Vec<usize>], budgets: &[u64], seed: u64) -> Vec<u64> {
    let mut prev = bundle.to_vec();
    let mut out = Vec::new();
    for &b in budgets {
        let mut starts = vec![prev.clone(), bundle.to_vec()];
        starts.extend_from_slice(extra);
        let s = budget_local_search(inst, b, &starts, 15, seed ^ b);
        prev = s.order.clone();
        out.push(s.walk);
    }
    out
}

fn main() {
    let grid = WarehouseGrid::new(6, 8, 2);
    let seats: Vec<Pick> = (0..6).flat_map(|a| (1..8).map(move |p| Pick { aisle: a, pos: p })).collect();
    let mut rng = Lcg(424242);

    // validation at n = 12
    let budgets12: Vec<u64> = vec![0, 1, 2, 3, 5, 8, 12, 20, 66];
    let mut gap_sum = vec![0f64; budgets12.len()];
    let mut hit = vec![0usize; budgets12.len()];
    let trials12 = 40;
    for _ in 0..trials12 {
        let mut ids: Vec<usize> = (0..seats.len()).collect();
        rng.shuffle(&mut ids);
        let mut picks: Vec<Pick> = ids[..12].iter().map(|&i| seats[i]).collect();
        picks.sort();
        let mut bundle: Vec<usize> = (0..12).collect();
        rng.shuffle(&mut bundle);
        let inst = JointInstance::new(&grid, &picks, &bundle);
        let front = budget_front(&inst);
        let extra = vec![idx_order(&picks, &ratliff_rosenthal_route(&grid, &picks).1)];
        let ls = curve(&inst, &bundle, &extra, &budgets12, 11);
        for (k, &b) in budgets12.iter().enumerate() {
            let ex = front[b as usize].walk;
            gap_sum[k] += (ls[k] - ex) as f64 / ex as f64;
            if ls[k] == ex { hit[k] += 1; }
        }
    }
    println!("## Budgeted local search vs exact front (n = 12, shuffled bundle, {trials12} trials)\n");
    println!("| budget B | exact hit | mean gap |");
    println!("|---:|---:|---:|");
    for (k, b) in budgets12.iter().enumerate() {
        println!("| {b} | {}/{trials12} | {:.2}% |", hit[k], 100.0 * gap_sum[k] / trials12 as f64);
    }

    // whole classroom
    let budgets: Vec<u64> = vec![0, 1, 2, 3, 5, 8, 12, 20, 30, 50, 80, 120, 200, 400, 861];
    for cond in ["seat", "shuffled"] {
        let trials = 8;
        let mut rel = vec![0f64; budgets.len()];
        let mut abs0 = 0f64;
        let mut rr_walk = 0f64;
        let mut rr_flips = 0f64;
        for t in 0..trials {
            let mut picks = seats.clone();
            picks.sort();
            let n = picks.len();
            let mut bundle: Vec<usize> = (0..n).collect();
            if cond == "shuffled" { rng.shuffle(&mut bundle); }
            let inst = JointInstance::new(&grid, &picks, &bundle);
            let rr = idx_order(&picks, &ratliff_rosenthal_route(&grid, &picks).1);
            let ss = idx_order(&picks, &route_s_shape(&grid, &picks).1);
            rr_walk += inst.walk(&rr) as f64;
            rr_flips += inst.total_flips(&rr) as f64;
            let c = curve(&inst, &bundle, &[rr, ss], &budgets, 1000 + t as u64);
            abs0 += c[0] as f64;
            for k in 0..budgets.len() { rel[k] += c[k] as f64 / c[0] as f64; }
            if cond == "seat" { break; } // deterministic: one instance is enough
        }
        let m = if cond == "seat" { 1.0 } else { trials as f64 };
        println!("\n## Whole classroom, 42 seats, bundle = {cond} ({} instance{})\n", m as usize, if m > 1.0 { "s" } else { "" });
        println!("walk in bundle order (B=0): {:.1}; shortest walk (Ratliff-Rosenthal): {:.1} with {:.1} flips on that route\n", abs0 / m, rr_walk / m, rr_flips / m);
        println!("| flip budget B | walk / walk at B=0 |");
        println!("|---:|---:|");
        for (k, b) in budgets.iter().enumerate() {
            println!("| {b} | {:.3} |", rel[k] / m);
        }
    }
}
