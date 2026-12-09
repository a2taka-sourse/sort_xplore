//! Strategy item 8: size-independent rules that lift a lower bound by 1, checked on every stack
//! (n = 4..7 full, n = 8 sampled).
//!
//! Lemma A (good-flip chain). A flip changes only the boundary below the flipped block, so it
//!   changes the breakpoint count by -1, 0 or +1, and it removes a breakpoint only if it puts
//!   value 1 - s[0] (or the floor, value n+1) right under -s[0]. That value sits at one place,
//!   so a stack has at most one good flip. Hence d(S) = bp(S) iff following the unique good flip
//!   reaches the identity, and otherwise d(S) >= bp(S) + 1. Checked: (chain reaches I) <=> d = bp.
//! Candidate B (tied deletions). S without adjacency, D = max_p d(S \ p), and every p gives
//!   d(S \ p) = D  =>  d(S) >= D + 1? Checked on every stack, with counterexamples printed.
use sort_xplore::bp::*;

fn good_flip(s: &[i8]) -> Option<usize> {
    let n = s.len();
    let want = 1 - s[0];
    if want == n as i8 + 1 { return Some(n); } // s[0] = -n: flipping everything puts n on the floor
    let k = s.iter().position(|&v| v == want)?;
    if k == 0 { return None; }
    // the flip of the top k plates puts -s[0] right above s[k]
    if s[k - 1] + 1 == s[k] { return None; } // already adjacent there: the flip would be neutral
    Some(k)
}

fn chain_sorts(s: &[i8]) -> bool {
    let mut x = s.to_vec();
    let mut b = breakpoints(&x);
    while b > 0 {
        match good_flip(&x) {
            Some(k) => {
                flip_in_place(&mut x, k);
                let nb = breakpoints(&x);
                assert_eq!(nb + 1, b, "good flip did not remove a breakpoint");
                b = nb;
            }
            None => return false,
        }
    }
    true
}

fn main() {
    let dir = "D:/tools/sort_xplore_data";
    println!("# Item 8: size-independent +1 rules\n");
    println!("| n | stacks | Lemma A violations | d = bp | adjacency-free with all deletions tied | of those d >= D+1 | counterexamples |");
    println!("|---:|---:|---:|---:|---:|---:|---|");
    for n in 4..=8usize {
        let step = if n == 8 { 13 } else { 1 };
        let tn = Table::load_or_build(n, dir, 16);
        let ts = Table::load_or_build(n - 1, dir, 16);
        let (mut stacks, mut viol, mut tight, mut tied, mut lifted) = (0u64, 0u64, 0u64, 0u64, 0u64);
        let mut cex = Vec::new();
        let mut idx = 0;
        while idx < num_states(n) {
            let s = unrank(n, idx);
            let d = tn.dist[idx] as u32;
            stacks += 1;
            let bp = breakpoints(&s);
            if bp == d { tight += 1; }
            if chain_sorts(&s) != (bp == d) { viol += 1; }
            let adj = (0..n - 1).any(|i| s[i + 1] == s[i] + 1) || s[n - 1] == n as i8;
            if !adj {
                let dels: Vec<u32> = (1..=n as i8).map(|p| ts.d(&delete(&s, p)) as u32).collect();
                let dmax = *dels.iter().max().unwrap();
                if dels.iter().all(|&x| x == dmax) {
                    tied += 1;
                    if d >= dmax + 1 { lifted += 1; } else if cex.len() < 3 { cex.push(format!("{s:?} d={d} D={dmax}")); }
                }
            }
            idx += step;
        }
        println!("| {n}{} | {stacks} | {viol} | {tight} | {tied} | {lifted} | {} |", if step > 1 { " (1/13)" } else { "" },
                 if cex.is_empty() { "none".to_string() } else { cex.join("; ") });
    }
}
