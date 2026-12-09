//! 4-core Burnt Pancake Exception Hunter for 12-core workstation (n = 18, 19, 23, 26).
//! Uses sort_xplore::bp (Table(9) + H2 inverse-permutation lower bound + 2-ply lookahead).
//! Any stack whose admissible lower bound exceeds known ub(-I_n) is an instant proven exception.

use sort_xplore::bp::*;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::sync::Arc;
use std::thread;
use std::time::Instant;

struct Rng(u64);
impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0
    }
    fn next_usize(&mut self, bound: usize) -> usize {
        ((self.next_u64() >> 33) as usize) % bound
    }
    fn next_f64(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64) / ((1u64 << 53) as f64)
    }
}

fn random_stack(n: usize, rng: &mut Rng) -> Stack {
    let mut v: Vec<i8> = (1..=n as i8).collect();
    for i in (1..n).rev() {
        let j = rng.next_usize(i + 1);
        v.swap(i, j);
    }
    for x in &mut v {
        if rng.next_usize(2) == 0 {
            *x = -*x;
        }
    }
    v
}

/// Fast local mutation: flip a prefix, or swap two plates + sign flip, or reverse a sub-segment.
fn mutate(s: &Stack, rng: &mut Rng) -> Stack {
    let mut out = s.clone();
    let n = out.len();
    match rng.next_usize(4) {
        0 => {
            // Random prefix burnt flip
            let k = 1 + rng.next_usize(n);
            out[..k].reverse();
            for x in &mut out[..k] {
                *x = -*x;
            }
        }
        1 => {
            // Swap two positions and randomly flip signs
            let i = rng.next_usize(n);
            let j = rng.next_usize(n);
            out.swap(i, j);
            if rng.next_usize(2) == 0 { out[i] = -out[i]; }
            if rng.next_usize(2) == 0 { out[j] = -out[j]; }
        }
        2 => {
            // Flip sign of a single plate
            let i = rng.next_usize(n);
            out[i] = -out[i];
        }
        _ => {
            // Reverse + negate an interior segment
            let a = rng.next_usize(n);
            let b = rng.next_usize(n);
            let (l, r) = if a < b { (a, b) } else { (b, a) };
            out[l..=r].reverse();
            for x in &mut out[l..=r] {
                *x = -*x;
            }
        }
    }
    out
}

fn score_h2(s: &Stack, t9: &Table) -> u32 {
    static_lb(s, Some(t9), true)
}

fn score_h2_la(s: &Stack, t9: &Table, ply: u32) -> u32 {
    let a = lookahead_lb(s, Some(t9), true, ply);
    let b = lookahead_lb(&inverse(s), Some(t9), true, ply);
    a.max(b)
}

fn run_worker(n: usize, ub_minus_i: u32, t9: Arc<Table>, seed: u64, time_limit_s: f64) {
    let mut rng = Rng(seed);
    let t0 = Instant::now();
    let minus_i = minus_identity(n);
    let mi_lb = score_h2(&minus_i, &t9);
    let mi_la = score_h2_la(&minus_i, &t9, 1);

    let mut cur = random_stack(n, &mut rng);
    let mut cur_s = score_h2(&cur, &t9);
    let mut best_static = cur_s;
    let mut best_la = score_h2_la(&cur, &t9, 1);
    let mut steps: u64 = 0;
    let mut restarts: u64 = 0;
    let mut stagnant: u64 = 0;

    println!(
        "[pancake start n={n}] ub(-I_{n})={ub_minus_i}, H2(-I_{n})={mi_lb}, LA1(-I_{n})={mi_la}, seed={seed}"
    );

    while t0.elapsed().as_secs_f64() < time_limit_s {
        steps += 1;
        let cand = mutate(&cur, &mut rng);
        let cand_s = score_h2(&cand, &t9);

        // Simulated annealing acceptance on static H2 lower bound
        let accept = if cand_s >= cur_s {
            true
        } else {
            let temp = 0.55_f64;
            let diff = (cur_s - cand_s) as f64;
            rng.next_f64() < (-diff / temp).exp()
        };

        if accept {
            if cand_s > cur_s {
                stagnant = 0;
            } else {
                stagnant += 1;
            }
            cur = cand;
            cur_s = cand_s;
        } else {
            stagnant += 1;
        }

        if cur_s > best_static || (cur_s >= best_static.saturating_sub(1) && steps % 64 == 0) {
            if cur_s > best_static {
                best_static = cur_s;
            }
            // Check 1-ply and (if promising) 2-ply admissible H2 lookahead!
            let la1 = score_h2_la(&cur, &t9, 1);
            let mut la_best = la1;
            if la1 + 1 >= ub_minus_i {
                let la2 = score_h2_la(&cur, &t9, 2);
                if la2 > la_best {
                    la_best = la2;
                }
            }
            if la_best > best_la {
                best_la = la_best;
                println!(
                    "[pancake NEW PEAK n={n}] static={cur_s}, LA={best_la} (vs ub(-I_{n})={ub_minus_i}) at step={steps} ({:.0}s) stack={:?}",
                    t0.elapsed().as_secs_f64(),
                    cur
                );
            }
            if la_best > ub_minus_i {
                let _ = fs::create_dir_all("hits");
                let path = format!("hits/EXCEPTION_n{n}_lb{la_best}_step{steps}.txt");
                if let Ok(mut f) = OpenOptions::new().create(true).write(true).truncate(true).open(&path) {
                    let _ = writeln!(f, "n={n} ub(-I_n)={ub_minus_i} proven_lb={la_best}\nstack={:?}", cur);
                }
                println!(
                    "*** BURNT PANCAKE PROVEN EXCEPTION n={n}: lb={la_best} > ub(-I_{n})={ub_minus_i} saved {path} ***"
                );
            }
        }

        if stagnant >= 12_000 {
            restarts += 1;
            stagnant = 0;
            // Alternate between random restart and perturbed -I_n
            cur = if restarts % 3 == 0 {
                let mut x = minus_i.clone();
                for _ in 0..4 { x = mutate(&x, &mut rng); }
                x
            } else {
                random_stack(n, &mut rng)
            };
            cur_s = score_h2(&cur, &t9);
        }

        if steps % 50_000 == 0 {
            println!(
                "[pancake prog n={n}] steps={steps} restarts={restarts} best_static={best_static} best_la={best_la} target>{ub_minus_i} elapsed={:.0}s",
                t0.elapsed().as_secs_f64()
            );
        }
    }
}

fn main() {
    let time_limit_s: f64 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(86400.0);

    let t0 = Instant::now();
    let _ = fs::create_dir_all("hits");
    println!("[pancake] loading/building Table(9) on local workstation...");
    let t9 = Arc::new(Table::load_or_build(9, "data_cache", 4));
    println!("[pancake] Table(9) ready in {:.1}s", t0.elapsed().as_secs_f64());

    let ub26: u32 = 40; // Pierre (2016) exact witness 3*26/2 + 1 = 40

    // Known upper bounds for -I_n:
    // n=18: 28 (3*18/2 + 1), n=19: 29 (odd Cibulka/Heydari-Sudborough), n=23: 35, n=26: ub26 (40)
    let targets: Vec<(usize, u32, u64)> = vec![
        (18, 28, 1001),
        (19, 29, 2002),
        (23, 35, 3003),
        (26, ub26, 4004),
    ];

    let mut handles = Vec::new();
    for (n, ub, seed) in targets {
        let tbl = Arc::clone(&t9);
        handles.push(thread::spawn(move || run_worker(n, ub, tbl, seed, time_limit_s)));
    }
    for h in handles {
        let _ = h.join();
    }
}
