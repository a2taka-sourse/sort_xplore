//! Scaling the joint problem past Held-Karp.
//! 1) n = 12..18: local search vs the exact joint optimum (gap, hit rate).
//! 2) n = 30 and 42 (the whole classroom): local search vs walk-only / bundle / S-shape.
use sort_xplore::grid::{Pick, WarehouseGrid};
use sort_xplore::joint::{joint_held_karp, joint_local_search, weighted_cost, JointInstance};
use sort_xplore::route::{ratliff_rosenthal_route, route_s_shape};
use std::time::Instant;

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

fn main() {
    let grid = WarehouseGrid::new(6, 8, 2);
    let seats: Vec<Pick> = (0..6).flat_map(|a| (1..8).map(move |p| Pick { aisle: a, pos: p })).collect();
    let mut rng = Lcg(77);
    let lambdas = [(2u64, 5u64), (1, 1), (2, 1)];

    println!("## Local search vs exact joint optimum (shuffled bundle)\n");
    println!("| n | lambda | trials | exact hit | mean gap | max gap | exact time/trial | LS time/trial |");
    println!("|---:|---:|---:|---:|---:|---:|---:|---:|");
    for n in [12usize, 15, 18] {
        let trials = if n <= 15 { 40 } else { 12 };
        for &(num, den) in &lambdas {
            let (mut hit, mut gsum, mut gmax, mut te, mut tl) = (0, 0f64, 0f64, 0f64, 0f64);
            for _ in 0..trials {
                let mut ids: Vec<usize> = (0..seats.len()).collect();
                rng.shuffle(&mut ids);
                let mut picks: Vec<Pick> = ids[..n].iter().map(|&i| seats[i]).collect();
                picks.sort();
                let mut bundle: Vec<usize> = (0..n).collect();
                rng.shuffle(&mut bundle);
                let inst = JointInstance::new(&grid, &picks, &bundle);
                let t = Instant::now();
                let ex = joint_held_karp(&inst, num, den);
                te += t.elapsed().as_secs_f64();
                let starts = vec![
                    idx_order(&picks, &ratliff_rosenthal_route(&grid, &picks).1),
                    idx_order(&picks, &route_s_shape(&grid, &picks).1),
                    bundle.clone(),
                ];
                let t = Instant::now();
                let ls = joint_local_search(&inst, num, den, &starts, 30, 1 + rng.next(1 << 30) as u64);
                tl += t.elapsed().as_secs_f64();
                let (ce, cl) = (weighted_cost(&inst, &ex.order, num, den), weighted_cost(&inst, &ls.order, num, den));
                assert!(cl >= ce, "local search below exact?");
                if cl == ce { hit += 1; }
                let g = (cl - ce) as f64 / ce as f64;
                gsum += g;
                gmax = gmax.max(g);
            }
            println!("| {n} | {:.2} | {trials} | {hit}/{trials} | {:.2}% | {:.2}% | {:.3}s | {:.3}s |",
                num as f64 / den as f64, 100.0 * gsum / trials as f64, 100.0 * gmax, te / trials as f64, tl / trials as f64);
        }
    }

    println!("\n## Whole classroom (local search; no optimality guarantee)\n");
    println!("| n | bundle | lambda | walk-only RR (cost) | bundle order (cost) | S-shape (cost) | joint LS (cost) | LS walk / flips | vs best baseline |");
    println!("|---:|---|---:|---:|---:|---:|---:|---:|---:|");
    for n in [30usize, 42] {
        for cond in ["seat", "shuffled"] {
            for &(num, den) in &lambdas {
                let lam = num as f64 / den as f64;
                let trials = 10;
                let (mut rr, mut bu, mut ss, mut js, mut jw, mut jf) = (0f64, 0f64, 0f64, 0f64, 0f64, 0f64);
                for _ in 0..trials {
                    let mut ids: Vec<usize> = (0..seats.len()).collect();
                    rng.shuffle(&mut ids);
                    let mut picks: Vec<Pick> = ids[..n].iter().map(|&i| seats[i]).collect();
                    picks.sort();
                    let mut bundle: Vec<usize> = (0..n).collect();
                    if cond == "shuffled" { rng.shuffle(&mut bundle); }
                    let inst = JointInstance::new(&grid, &picks, &bundle);
                    let rr_o = idx_order(&picks, &ratliff_rosenthal_route(&grid, &picks).1);
                    let ss_o = idx_order(&picks, &route_s_shape(&grid, &picks).1);
                    let c = |o: &[usize]| inst.walk(o) as f64 + lam * inst.total_flips(o) as f64;
                    rr += c(&rr_o); bu += c(&bundle); ss += c(&ss_o);
                    let ls = joint_local_search(&inst, num, den, &[rr_o.clone(), ss_o.clone(), bundle.clone()], 20, 1 + rng.next(1 << 30) as u64);
                    js += c(&ls.order); jw += ls.walk as f64; jf += ls.flips as f64;
                }
                let t = trials as f64;
                let best_base = (rr / t).min(bu / t).min(ss / t);
                println!("| {n} | {cond} | {lam:.2} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} / {:.1} | {:+.1}% |",
                    rr / t, bu / t, ss / t, js / t, jw / t, jf / t, 100.0 * (js / t - best_base) / best_base);
            }
        }
    }
}
