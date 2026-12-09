//! Strategy item 5: effect of the inverse ("dual lookup") lower bound.
//! (a) misses: states where the bound is below the true distance (n = 6, 7, 8).
//! (b) IDA* effort with and without the inverse bound at sizes without a table.
use sort_xplore::bp::*;
use std::time::Instant;

struct Lcg(u64);
impl Lcg {
    fn next(&mut self, b: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % b
    }
}

fn la(s: &[i8], t: &Table, k: u32) -> u32 {
    lookahead_lb(s, Some(t), false, k)
}

fn main() {
    let dir = "D:/tools/sort_xplore_data";
    let tables: Vec<Table> = (0..=9).map(|n| if n == 0 { Table { n: 0, dist: vec![] } } else { Table::load_or_build(n, dir, 16) }).collect();
    println!("## (a) Lower-bound misses (bound < true distance)\n");
    println!("Bounds: A = 1-deletion + 3-ply look-ahead; B = max(A(S), A(S^-1)); C = look-ahead using deletion of S and S^-1 at every node.\n");
    println!("| n | states checked | A misses | B misses | resolved by inverse | C misses | time A | time B-extra |");
    println!("|---:|---:|---:|---:|---:|---:|---:|---:|");
    let mut rng = Lcg(5);
    for n in 6..=8usize {
        let tn = &tables[n];
        let tsub = &tables[n - 1];
        let total = num_states(n);
        let idxs: Vec<usize> = if n <= 7 { (0..total).collect() } else { (0..100_000).map(|_| rng.next(total)).collect() };
        let (mut ma, mut mb, mut mc) = (0u64, 0u64, 0u64);
        let (mut ta, mut tb) = (0f64, 0f64);
        for &idx in &idxs {
            let s = unrank(n, idx);
            let d = tn.dist[idx] as u32;
            let t0 = Instant::now();
            let a = la(&s, tsub, 3);
            ta += t0.elapsed().as_secs_f64();
            let t0 = Instant::now();
            let b = a.max(la(&inverse(&s), tsub, 3));
            tb += t0.elapsed().as_secs_f64();
            assert!(a <= d && b <= d);
            if a < d { ma += 1; }
            if b < d { mb += 1; }
            if b < d {
                // C only matters where B still misses
                let c = lookahead_lb(&s, Some(tsub), true, 3);
                assert!(c <= d);
                if c < d { mc += 1; }
            }
        }
        println!("| {n} | {} | {ma} | {mb} | {} | {mc} | {ta:.1}s | {tb:.1}s |", idxs.len(), ma - mb);
    }

    println!("\n## (b) IDA* effort without a full table (window deletion with the 9-table)\n");
    println!("H1 = max(breakpoints, window deletion); H2 = H1 plus the same bound on S^-1.\n");
    println!("| n | stacks | mean d | H1 nodes | H2 nodes | node ratio H2/H1 | H1 time | H2 time | time ratio |");
    println!("|---:|---:|---:|---:|---:|---:|---:|---:|---:|");
    let t9 = &tables[9];
    for n in 10..=13usize {
        let reps = if n <= 11 { 30 } else { 12 };
        let (mut n1, mut n2, mut t1, mut t2, mut dsum) = (0u64, 0u64, 0f64, 0f64, 0u64);
        for r in 0..reps {
            // random stack, plus -I_n as the first instance
            let s: Stack = if r == 0 {
                minus_identity(n)
            } else {
                let mut v: Vec<i8> = (1..=n as i8).collect();
                for i in (1..n).rev() { let j = rng.next(i + 1); v.swap(i, j); }
                v.iter().map(|&x| if rng.next(2) == 0 { -x } else { x }).collect()
            };
            let t0 = Instant::now();
            let (d1, st1) = ida_star(&s, |x| static_lb(x, Some(t9), false), 60);
            t1 += t0.elapsed().as_secs_f64();
            let t0 = Instant::now();
            let (d2, st2) = ida_star(&s, |x| static_lb(x, Some(t9), true), 60);
            t2 += t0.elapsed().as_secs_f64();
            assert_eq!(d1, d2);
            dsum += d1.unwrap() as u64;
            n1 += st1.nodes;
            n2 += st2.nodes;
        }
        println!("| {n} | {reps} | {:.1} | {n1} | {n2} | {:.3} | {t1:.1}s | {t2:.1}s | {:.3} |",
            dsum as f64 / reps as f64, n2 as f64 / n1 as f64, t2 / t1);
    }
}
