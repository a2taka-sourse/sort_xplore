//! Strategy item 3 (groundwork): is Pierre's witness for n+4 the witness for n with a fixed
//! insertion? Prints the witnesses as flip sizes relative to n (k or k - n) for n = 26..46.
use sort_xplore::pierre::pierre_even_witness;
fn main() {
    for n in (26..=46usize).step_by(2) {
        let w = pierre_even_witness(n).unwrap();
        // write each flip as a small number if k <= 24, else as n-c
        let s: Vec<String> = w.iter().map(|&k| if k <= 24 { k.to_string() } else { format!("n-{}", n - k) }).collect();
        println!("n={n} len={}: {}", w.len(), s.join(" "));
    }
}
