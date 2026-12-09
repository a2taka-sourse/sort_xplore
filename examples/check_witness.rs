use sort_xplore::bundle::{burnt_flip, burnt_goal, burnt_init};
fn check(name: &str, n: usize, seq: &[usize]) {
    let mut s = burnt_init(n);
    for &k in seq { assert!(k >= 1 && k <= n); s = burnt_flip(&s, k); }
    println!("{name:<16} n={n:<3} len={:<3} 3n/2+1={:<3} sorted={}", seq.len(), 3*n/2+1, s == burnt_goal(n));
}
fn parse(s: &str) -> Vec<usize> { s.split_whitespace().map(|x| x.parse().unwrap()).collect() }
fn main() {
    check("JO n=24", 24, &parse("24 10 12 20 5 15 5 8 19 17 5 10 14 7 22 17 6 13 10 21 23 18 11 20 6 18 24 9 7 19 5 16 23 9 15 11 18"));
    check("JO n=26", 26, &parse("26 12 8 25 10 14 26 21 18 13 8 24 9 12 8 22 4 7 23 19 25 11 23 16 6 11 13 9 6 22 10 14 12 18 15 24 7 14 18 21"));
    check("Pierre n=24", 24, &parse("24 18 6 20 11 18 23 21 10 13 6 17 22 7 14 10 5 17 19 8 5 15 5 20 12 10 24 18 11 15 9 23 16 5 19 7 9"));
    check("Pierre n=26", 26, &parse("26 20 14 16 11 3 24 11 16 8 19 7 13 11 25 8 21 18 3 15 26 15 3 18 5 21 8 25 13 5 19 8 16 11 24 3 11 14 10 18"));
    check("Pierre n=28", 28, &parse("28 22 2 16 18 13 3 26 11 18 2 10 21 7 15 13 27 8 23 20 3 17 28 15 3 18 5 21 8 27 15 5 21 10 2 18 11 26 3 13 16 10 20"));
    check("Pierre n=52", 52, &parse("52 20 14 16 11 3 24 11 16 8 19 7 13 11 46 2 16 18 13 3 50 35 42 2 10 45 7 39 37 51 8 47 44 3 41 8 21 18 3 15 52 15 3 18 5 21 8 41 3 44 31 47 8 51 39 5 45 8 42 37 50 3 11 14 10 44 15 5 21 10 2 18 11 26 3 13 16 10 20"));
}
