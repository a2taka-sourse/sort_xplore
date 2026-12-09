use sort_xplore::pierre::{pierre_even_witness, sorts_minus_identity};
use std::time::Instant;
fn main() {
    for n in [26usize, 28] {
        let w = pierre_even_witness(n).unwrap();
        println!("n={n}: {:?}", &w[..19]);
    }
    let t = Instant::now();
    let (mut ok, mut bad) = (0, Vec::new());
    for n in (26..=5000).step_by(2) {
        match pierre_even_witness(n) {
            Some(w) if w.len() == 3 * n / 2 + 1 && sorts_minus_identity(n, &w) => ok += 1,
            _ => bad.push(n),
        }
    }
    println!("even n 26..=5000: ok={ok} bad={bad:?} in {:.2?}", t.elapsed());
}
