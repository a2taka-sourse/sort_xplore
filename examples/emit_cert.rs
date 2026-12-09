use sort_xplore::pierre::pierre_even_witness;
fn main() {
    let n: usize = std::env::args().nth(1).unwrap().parse().unwrap();
    let w = pierre_even_witness(n).unwrap();
    println!("{}", w.iter().map(|k| k.to_string()).collect::<Vec<_>>().join(", "));
}
