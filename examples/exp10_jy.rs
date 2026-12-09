//! Gap T(n) - d(S) of Cibulka's hard families J_n = [1,-2,...,-n] and Y_n = [-1,...,-(n-2),+(n-1),-n].
use sort_xplore::bp::*;
fn main() {
    let dir = "D:/tools/sort_xplore_data";
    println!("| n | T(n) | d(J_n) | gap J | d(Y_n) | gap Y |\n|---:|---:|---:|---:|---:|---:|");
    for n in 3..=9usize {
        let t = Table::load_or_build(n, dir, 16);
        let mut j = minus_identity(n); j[0] = 1;
        let mut y = minus_identity(n); y[n - 2] = (n - 1) as i8;
        let tt = t.diameter();
        println!("| {n} | {tt} | {} | {} | {} | {} |", t.d(&j), tt - t.d(&j), t.d(&y), tt - t.d(&y));
    }
}
