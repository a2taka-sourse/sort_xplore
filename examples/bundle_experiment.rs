//! Where does "shortest walk first, bundle cost afterwards" lose?
//!
//! Classroom: 6 aisles x length 8, spacing 2, seats at positions 1..7 (42 seats).
//! Each trial draws N distinct seats; the bundle is arranged in one of four ways.
//! Methods (lambda = cost of one sheet flip, in walking units):
//!   walk_rr    : Ratliff-Rosenthal route as returned (ties broken arbitrarily)
//!   walk_tie   : shortest walk, fewest flips among the shortest walks
//!   s_shape    : row-by-row snake heuristic
//!   bundle     : deliver in bundle order (0 flips)
//!   joint      : exact minimum of walk + lambda * flips
//! Writes results/bundle_experiment.csv and prints a markdown summary.
use sort_xplore::grid::{Pick, WarehouseGrid};
use sort_xplore::joint::{budget_front, joint_held_karp, JointInstance};
use sort_xplore::route::{ratliff_rosenthal_route, route_s_shape};
use std::fmt::Write as _;

const N: usize = 12;
const TRIALS: usize = 200;
const LAMBDAS: [(u64, u64); 5] = [(1, 4), (2, 5), (1, 1), (2, 1), (4, 1)];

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
    let conditions = ["seat", "snake", "partial", "shuffled"];
    let mut rng = Lcg(20261209);
    let mut csv = String::from("trial,condition,lambda,walk_opt,m_walk_rr,f_walk_rr,m_walk_tie,f_walk_tie,m_s_shape,f_s_shape,m_bundle,m_joint,f_joint\n");
    // aggregates[cond][lambda] = sums
    #[derive(Default, Clone)]
    struct Agg { rr: f64, tie: f64, ss: f64, bun: f64, joint: f64, detour_wins: usize, detour: f64, n: usize }
    let mut agg = vec![vec![Agg::default(); LAMBDAS.len()]; conditions.len()];
    // budget front: mean walk at budget b relative to budget 0
    let fmax = N * (N - 1) / 2;
    let mut front_sum = vec![vec![0f64; fmax + 1]; conditions.len()];
    let mut knee_flips = vec![0f64; conditions.len()];

    for trial in 0..TRIALS {
        let mut ids: Vec<usize> = (0..seats.len()).collect();
        rng.shuffle(&mut ids);
        let mut picks: Vec<Pick> = ids[..N].iter().map(|&i| seats[i]).collect();
        picks.sort(); // index order = seat order (aisle, pos)
        let seat_order: Vec<usize> = (0..N).collect();
        let snake_order = idx_order(&picks, &route_s_shape(&grid, &picks).1);
        for (ci, cond) in conditions.iter().enumerate() {
            let bundle: Vec<usize> = match *cond {
                "seat" => seat_order.clone(),
                "snake" => snake_order.clone(),
                "partial" => {
                    let mut b = seat_order.clone();
                    for _ in 0..3 {
                        let (x, y) = (rng.next(N), rng.next(N));
                        b.swap(x, y);
                    }
                    b
                }
                _ => {
                    let mut b = seat_order.clone();
                    rng.shuffle(&mut b);
                    b
                }
            };
            let inst = JointInstance::new(&grid, &picks, &bundle);
            let front = budget_front(&inst);
            let walk_opt = front.last().unwrap().walk;
            let tie = front.iter().find(|s| s.walk == walk_opt).unwrap().clone();
            let rr_order = idx_order(&picks, &ratliff_rosenthal_route(&grid, &picks).1);
            let (rr_w, rr_f) = (inst.walk(&rr_order), inst.total_flips(&rr_order));
            assert_eq!(rr_w, walk_opt);
            let ss_order = snake_order.clone();
            let (ss_w, ss_f) = (inst.walk(&ss_order), inst.total_flips(&ss_order));
            let bun_w = inst.walk(&bundle);
            let w0 = front[0].walk as f64;
            for b in 0..=fmax {
                front_sum[ci][b] += front[b].walk as f64 / w0;
            }
            knee_flips[ci] += tie.flips as f64;
            for (li, &(num, den)) in LAMBDAS.iter().enumerate() {
                let lam = num as f64 / den as f64;
                let j = joint_held_karp(&inst, num, den);
                let cost = |w: u64, f: u64| w as f64 + lam * f as f64;
                let a = &mut agg[ci][li];
                a.rr += cost(rr_w, rr_f);
                a.tie += cost(tie.walk, tie.flips);
                a.ss += cost(ss_w, ss_f);
                a.bun += cost(bun_w, 0);
                a.joint += cost(j.walk, j.flips);
                if cost(j.walk, j.flips) < cost(tie.walk, tie.flips) - 1e-9 && j.walk > walk_opt {
                    a.detour_wins += 1;
                    a.detour += (j.walk - walk_opt) as f64;
                }
                a.n += 1;
                writeln!(csv, "{trial},{cond},{lam},{walk_opt},{},{rr_f},{},{},{},{ss_f},{},{},{}",
                    rr_w, tie.walk, tie.flips, ss_w, bun_w, j.walk, j.flips).unwrap();
            }
        }
    }
    std::fs::create_dir_all("results").unwrap();
    std::fs::write("results/bundle_experiment.csv", csv).unwrap();

    println!("## Joint cost walk + lambda*flips (mean over {TRIALS} trials, N={N} of 42 seats)\n");
    for (ci, cond) in conditions.iter().enumerate() {
        println!("### bundle = {cond}\n");
        println!("| lambda | walk_rr | walk_tie | s_shape | bundle order | joint (exact) | joint vs walk_tie | trials where a detour pays | mean detour |");
        println!("|---:|---:|---:|---:|---:|---:|---:|---:|---:|");
        for (li, &(num, den)) in LAMBDAS.iter().enumerate() {
            let a = &agg[ci][li];
            let m = a.n as f64;
            println!("| {:.2} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {:+.1}% | {}/{} | {:.1} |",
                num as f64 / den as f64, a.rr / m, a.tie / m, a.ss / m, a.bun / m, a.joint / m,
                100.0 * (a.joint - a.tie) / a.tie, a.detour_wins, a.n,
                if a.detour_wins > 0 { a.detour / a.detour_wins as f64 } else { 0.0 });
        }
        println!();
    }
    println!("## Budget front: mean walk at flip budget b, relative to budget 0 (bundle order)\n");
    print!("| bundle |");
    let bs = [0usize, 1, 2, 3, 5, 8, 12, 20, fmax];
    for b in bs { print!(" b={b} |"); }
    println!(" mean flips of fewest-flip shortest walk |");
    print!("|---|");
    for _ in bs { print!("---:|"); }
    println!("---:|");
    for (ci, cond) in conditions.iter().enumerate() {
        print!("| {cond} |");
        for b in bs { print!(" {:.3} |", front_sum[ci][b] / TRIALS as f64); }
        println!(" {:.1} |", knee_flips[ci] / TRIALS as f64);
    }
}
