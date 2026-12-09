//! Even-n witnesses for the burnt pancake stack `-I_n` with exactly `3n/2 + 1` flips,
//! built from the patchwork family of L. Pierre, arXiv:1601.06278v2, Section IV.
//!
//! A patchwork `f` fixes the whole sequence `S = n s1 n s2`: `s2` is the unique
//! "create one adjacency per flip" path from `flip_n(f)` to `I_n`, and `s1` is the reverse
//! of the same greedy path from `-f` to `[-n, ..., -1]`. No search is involved.

use crate::bundle::{burnt_flip, burnt_goal, burnt_init};

/// Pierre's patchwork for even `n >= 26` (top of the stack first).
///
/// `[-n 11 10 -21 -20 -23 -22 -2 -3 -18 -19 | w | 13 12 -15 -14 8 9 5 4 | w' | n-2 n-1 7 6 -17 -16 1]`
/// `w` is a prefix (length multiple of 4) of `-26 -27 -24 -25 | -30 -31 -28 -29 | ...`;
/// `w' = (3-n, 4-n)` when `4 | n`, empty otherwise. (The paper's prose states the
/// condition the other way round, but its listed patchworks for n = 26..36 match this.)
pub fn pierre_patchwork(n: usize) -> Option<Vec<i32>> {
    if n < 26 || n % 2 != 0 {
        return None;
    }
    let ni = n as i32;
    let w2: Vec<i32> = if n % 4 == 0 { vec![3 - ni, 4 - ni] } else { vec![] };
    let w_len = n - 26 - w2.len();
    debug_assert!(w_len % 4 == 0);
    let mut w = Vec::with_capacity(w_len);
    let mut base = 26;
    while w.len() < w_len {
        w.extend_from_slice(&[-base, -(base + 1), -(base - 2), -(base - 1)]);
        base += 4;
    }
    let mut f = vec![-ni, 11, 10, -21, -20, -23, -22, -2, -3, -18, -19];
    f.extend(w);
    f.extend_from_slice(&[13, 12, -15, -14, 8, 9, 5, 4]);
    f.extend(w2);
    f.extend_from_slice(&[ni - 2, ni - 1, 7, 6, -17, -16, 1]);
    debug_assert_eq!(f.len(), n);
    Some(f)
}

/// Follow the unique flip that creates an adjacency `(a, a+1)` (or puts `n` on the
/// virtual bottom `n+1`) until `target` is reached. `None` if the chain breaks.
fn greedy_adjacency_path(start: &[i32], target: &[i32]) -> Option<Vec<usize>> {
    let n = start.len();
    let mut x = start.to_vec();
    let mut path = Vec::new();
    while x != target {
        if path.len() > 2 * n {
            return None;
        }
        let t = x[0];
        let k = if t == -(n as i32) {
            n
        } else {
            x.iter().position(|&v| v == 1 - t)?
        };
        if k == 0 {
            return None;
        }
        x = burnt_flip(&x, k);
        path.push(k);
    }
    Some(path)
}

/// Even fortuitous sequence for `-I_n` from Pierre's patchwork, or `None` if the
/// construction does not close for this `n`.
pub fn pierre_even_witness(n: usize) -> Option<Vec<usize>> {
    let f = pierre_patchwork(n)?;
    let fn_f = burnt_flip(&f, n);
    let s2 = greedy_adjacency_path(&fn_f, &burnt_goal(n))?;
    let neg_f: Vec<i32> = f.iter().map(|&v| -v).collect();
    let neg_p: Vec<i32> = (1..=n as i32).rev().map(|v| -v).collect();
    let mut s1 = greedy_adjacency_path(&neg_f, &neg_p)?;
    s1.reverse();
    let mut seq = vec![n];
    seq.extend(s1);
    seq.push(n);
    seq.extend(s2);
    Some(seq)
}

/// Independent check: does `seq` sort `-I_n`?
pub fn sorts_minus_identity(n: usize, seq: &[usize]) -> bool {
    let mut s = burnt_init(n);
    for &k in seq {
        if k == 0 || k > n {
            return false;
        }
        s = burnt_flip(&s, k);
    }
    s == burnt_goal(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reproduces_papers_n26_and_n28_sequences() {
        let p26: Vec<usize> = "26 20 14 16 11 3 24 11 16 8 19 7 13 11 25 8 21 18 3 15 26 15 3 18 5 21 8 25 13 5 19 8 16 11 24 3 11 14 10 18"
            .split_whitespace().map(|s| s.parse().unwrap()).collect();
        assert!(sorts_minus_identity(26, &p26));
        for n in [26, 28] {
            let w = pierre_even_witness(n).expect("construction closes");
            assert!(sorts_minus_identity(n, &w));
            assert_eq!(w.len(), 3 * n / 2 + 1);
        }
    }

    #[test]
    fn all_even_n_26_to_400_meet_lower_bound() {
        for n in (26..=400).step_by(2) {
            let w = pierre_even_witness(n).unwrap_or_else(|| panic!("no witness for n={n}"));
            assert_eq!(w.len(), 3 * n / 2 + 1, "n={n}");
            assert!(sorts_minus_identity(n, &w), "n={n}");
        }
    }
}
