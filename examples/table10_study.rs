//! Full n=10 Exact Distance Table (3,715,891,200 states) + Exact Statistics + n=13, 14 IDA* Benchmark.
//! Designed for 12-core workstation (4 cores, 71 GiB free RAM).

use sort_xplore::bp::*;
use std::fs::{self, File};
use std::io::Write;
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

fn main() {
    let _ = fs::create_dir_all("hits");
    let _ = fs::create_dir_all("data_cache");

    let t0 = Instant::now();
    println!("[table10] Loading/building Table(9)...");
    let t9 = Table::load_or_build(9, "data_cache", 4);
    println!("[table10] Table(9) ready in {:.1}s (states={})", t0.elapsed().as_secs_f64(), t9.dist.len());

    let t10_start = Instant::now();
    println!("[table10] Building/loading Table(10) (3,715,891,200 states, 4 threads)...");
    let t10 = Table::load_or_build(10, "data_cache", 4);
    let t10_sec = t10_start.elapsed().as_secs_f64();
    println!("[table10] Table(10) ready in {:.1}s!", t10_sec);

    // 1. Exact full distance histogram across all 3,715,891,200 states
    let mut hist = [0u64; 32];
    let mut max_d: u8 = 0;
    for &d in &t10.dist {
        if (d as usize) < hist.len() {
            hist[d as usize] += 1;
        }
        if d > max_d {
            max_d = d;
        }
    }

    let mi10 = minus_identity(10);
    let d_mi10 = t10.d(&mi10);
    let mut max_examples: Vec<Stack> = Vec::new();
    for (idx, &d) in t10.dist.iter().enumerate() {
        if d == max_d && max_examples.len() < 20 {
            max_examples.push(unrank(10, idx));
        }
    }

    let mut report = String::new();
    report.push_str("# Burnt Pancake n=10 Exact Table & n=13, 14 IDA* Study (workstation)\n\n");
    report.push_str(&format!("- Total states: `{}`\n", t10.dist.len()));
    report.push_str(&format!("- Table(10) build/load time (4 threads): `{:.1}s`\n", t10_sec));
    report.push_str(&format!("- Exact diameter `D(10)`: `{max_d}`\n"));
    report.push_str(&format!("- `d(-I_10)`: `{d_mi10}`\n"));
    report.push_str(&format!("- Number of states at max distance `{max_d}`: `{}`\n\n", hist[max_d as usize]));

    report.push_str("## 1. Exact Distance Distribution for n=10\n\n");
    report.push_str("| distance d | exact count |\n|---:|---:|\n");
    for d in 0..=(max_d as usize) {
        report.push_str(&format!("| {d} | {} |\n", hist[d]));
    }
    report.push_str("\n### Sample Diameter States (up to 20)\n");
    for ex in &max_examples {
        report.push_str(&format!("- `{:?}`\n", ex));
    }

    let mut f = File::create("hits/table10_report.md").expect("create report");
    f.write_all(report.as_bytes()).expect("write report");
    println!("[table10] Saved n=10 exact histogram (D(10)={max_d}, count={}) to hits/table10_report.md", hist[max_d as usize]);

    // 2. n=10 lower-bound miss comparison on 200,000 random states (Table(9) vs Table(9)+inverse)
    let mut rng = Rng(20261209);
    let sample_n = 200_000usize;
    let total10 = t10.dist.len();
    let (mut miss_bp, mut miss_h1, mut miss_h2) = (0u64, 0u64, 0u64);
    for _ in 0..sample_n {
        let idx = rng.next_usize(total10);
        let d = t10.dist[idx] as u32;
        let s = unrank(10, idx);
        if breakpoints(&s) < d { miss_bp += 1; }
        if static_lb(&s, Some(&t9), false) < d { miss_h1 += 1; }
        if static_lb(&s, Some(&t9), true) < d { miss_h2 += 1; }
    }
    report.push_str("\n## 2. n=10 Lower-Bound Miss Rate (200,000 random states)\n\n");
    report.push_str(&format!("- `breakpoints` misses: `{miss_bp}` / `{sample_n}`\n"));
    report.push_str(&format!("- `H1` (window del `Table(9)`) misses: `{miss_h1}` / `{sample_n}`\n"));
    report.push_str(&format!("- `H2` (`H1` + inverse `S^-1`) misses: `{miss_h2}` / `{sample_n}`\n"));

    // 3. Exact IDA* benchmark for n=13 and n=14: H2(Table(9)) vs H2(Table(10))
    report.push_str("\n## 3. Exact IDA* Effort on n=13 and n=14: H2(Table(9)) vs H2(Table(10))\n\n");
    report.push_str("| n | instances | mean d | H2(T9) nodes | H2(T10) nodes | node ratio T10/T9 | H2(T9) time | H2(T10) time | time ratio |\n");
    report.push_str("|---:|---:|---:|---:|---:|---:|---:|---:|---:|\n");

    for &(n, reps) in &[(13usize, 16usize), (14usize, 10usize)] {
        let (mut n9, mut n10, mut sec9, mut sec10, mut dsum) = (0u64, 0u64, 0f64, 0f64, 0u64);
        println!("[table10] Running IDA* benchmark n={n} ({reps} instances: -I_{n} + random)...");
        for r in 0..reps {
            let s = if r == 0 { minus_identity(n) } else { random_stack(n, &mut rng) };
            let ta = Instant::now();
            let (d9, st9) = ida_star(&s, |x| static_lb(x, Some(&t9), true), 60);
            sec9 += ta.elapsed().as_secs_f64();

            let tb = Instant::now();
            let (d10, st10) = ida_star(&s, |x| static_lb(x, Some(&t10), true), 60);
            sec10 += tb.elapsed().as_secs_f64();

            assert_eq!(d9, d10, "Mismatch between T9 and T10 IDA*!");
            let dv = d10.unwrap() as u64;
            dsum += dv;
            n9 += st9.nodes;
            n10 += st10.nodes;
            println!("  [n={n} inst={r}/{reps}] d={dv} T9_nodes={} T10_nodes={} T9={:.2}s T10={:.2}s",
                st9.nodes, st10.nodes, ta.elapsed().as_secs_f64(), tb.elapsed().as_secs_f64());
        }
        let row = format!(
            "| {n} | {reps} | {:.2} | {n9} | {n10} | {:.3} | {:.1}s | {:.1}s | {:.3} |\n",
            dsum as f64 / reps as f64,
            n10 as f64 / n9.max(1) as f64,
            sec9,
            sec10,
            sec10 / sec9.max(1e-9)
        );
        report.push_str(&row);
        let mut f = File::create("hits/table10_report.md").expect("update report");
        f.write_all(report.as_bytes()).expect("write report");
    }

    println!("[table10] ALL DONE! Final report saved to hits/table10_report.md");
}
