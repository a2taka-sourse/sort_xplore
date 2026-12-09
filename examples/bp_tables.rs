use sort_xplore::bp::{minus_identity, Table};
use std::time::Instant;
fn main() {
    let threads = std::thread::available_parallelism().map(|x| x.get()).unwrap_or(4);
    let max: usize = std::env::args().nth(1).map(|s| s.parse().unwrap()).unwrap_or(8);
    for n in 1..=max {
        let t0 = Instant::now();
        let t = Table::load_or_build(n, "D:/tools/sort_xplore_data", threads);
        let diam = t.diameter();
        let hardest: Vec<usize> = t.dist.iter().enumerate().filter(|(_, &d)| d == diam).map(|(i, _)| i).collect();
        let mut hist = vec![0u64; diam as usize + 1];
        for &d in &t.dist { hist[d as usize] += 1; }
        println!("n={n} states={} diameter={diam} d(-I_n)={} #hardest={} time={:.1?} hist={:?}",
            t.dist.len(), t.d(&minus_identity(n)), hardest.len(), t0.elapsed(), hist);
    }
}
