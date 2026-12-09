//! Burnt pancake graph: exact distance tables (parallel BFS) and lower bounds.
//!
//! A stack is a signed permutation of `1..=n`, top first; the goal is `[1, ..., n]`.
//! A flip `k` reverses the top `k` pancakes and negates them.
//!
//! Lower bounds used here (all admissible):
//! * `breakpoints` — adjacent pairs (with virtual bottom `n+1`) that are not `(a, a+1)`;
//!   a flip changes at most one of them.
//! * deletion — removing a pancake and relabelling never increases the distance: every
//!   flip of the big stack induces a flip (or a no-op) of the small one. With an exact
//!   table for size `m`, keep any `m` pancakes and look the result up.
//! * inverse — the graph is a Cayley graph (flips act on positions), so
//!   `d(S) = d(S^-1)`; any bound applied to `S^-1` bounds `S` ("dual lookup").
//! * look-ahead — `d(S) = 1 + min_child d(child)` for `S != goal`.

use std::sync::atomic::{AtomicU8, Ordering};

pub type Stack = Vec<i8>;

pub fn goal(n: usize) -> Stack {
    (1..=n as i8).collect()
}

pub fn minus_identity(n: usize) -> Stack {
    (1..=n as i8).map(|v| -v).collect()
}

#[inline]
pub fn flip_in_place(s: &mut [i8], k: usize) {
    let (mut i, mut j) = (0usize, k - 1);
    while i < j {
        let t = -s[i];
        s[i] = -s[j];
        s[j] = t;
        i += 1;
        j -= 1;
    }
    if i == j {
        s[i] = -s[i];
    }
}

pub fn flip(s: &[i8], k: usize) -> Stack {
    let mut t = s.to_vec();
    flip_in_place(&mut t, k);
    t
}

pub fn factorial(n: usize) -> usize {
    (1..=n).product::<usize>().max(1)
}

pub fn num_states(n: usize) -> usize {
    factorial(n) << n
}

/// Index of a stack: Lehmer rank of the unsigned permutation times `2^n`, plus sign bits.
pub fn rank(s: &[i8]) -> usize {
    let n = s.len();
    let mut r = 0usize;
    let mut signs = 0usize;
    for i in 0..n {
        let vi = s[i].unsigned_abs();
        let mut c = 0;
        for j in (i + 1)..n {
            if s[j].unsigned_abs() < vi {
                c += 1;
            }
        }
        r = r * (n - i) + c;
        if s[i] < 0 {
            signs |= 1 << i;
        }
    }
    (r << n) | signs
}

pub fn unrank(n: usize, idx: usize) -> Stack {
    let signs = idx & ((1 << n) - 1);
    let mut r = idx >> n;
    let mut digits = vec![0usize; n];
    for i in (0..n).rev() {
        digits[i] = r % (n - i);
        r /= n - i;
    }
    let mut avail: Vec<i8> = (1..=n as i8).collect();
    let mut s = vec![0i8; n];
    for i in 0..n {
        let v = avail.remove(digits[i]);
        s[i] = if signs >> i & 1 == 1 { -v } else { v };
    }
    s
}

/// Exact distance-to-goal table for one size.
pub struct Table {
    pub n: usize,
    pub dist: Vec<u8>,
}

impl Table {
    #[inline]
    pub fn d(&self, s: &[i8]) -> u8 {
        debug_assert_eq!(s.len(), self.n);
        self.dist[rank(s)]
    }

    pub fn diameter(&self) -> u8 {
        *self.dist.iter().max().unwrap()
    }

    /// Parallel level-synchronous BFS from the goal (the graph is undirected).
    pub fn build(n: usize, threads: usize) -> Table {
        let total = num_states(n);
        let dist: Vec<AtomicU8> = (0..total).map(|_| AtomicU8::new(u8::MAX)).collect();
        let g = rank(&goal(n));
        dist[g].store(0, Ordering::Relaxed);
        let mut frontier: Vec<u32> = vec![g as u32];
        let mut level: u8 = 0;
        while !frontier.is_empty() {
            let next_level = level + 1;
            let chunk = (frontier.len() + threads - 1) / threads;
            let parts: Vec<Vec<u32>> = std::thread::scope(|sc| {
                let handles: Vec<_> = frontier
                    .chunks(chunk.max(1))
                    .map(|part| {
                        let dist = &dist;
                        sc.spawn(move || {
                            let mut out = Vec::new();
                            let mut s = vec![0i8; n];
                            for &r in part {
                                let base = unrank(n, r as usize);
                                for k in 1..=n {
                                    s.copy_from_slice(&base);
                                    flip_in_place(&mut s, k);
                                    let c = rank(&s);
                                    if dist[c]
                                        .compare_exchange(u8::MAX, next_level, Ordering::Relaxed, Ordering::Relaxed)
                                        .is_ok()
                                    {
                                        out.push(c as u32);
                                    }
                                }
                            }
                            out
                        })
                    })
                    .collect();
                handles.into_iter().map(|h| h.join().unwrap()).collect()
            });
            frontier = parts.into_iter().flatten().collect();
            level = next_level;
        }
        let dist = dist.into_iter().map(|a| a.into_inner()).collect();
        Table { n, dist }
    }

    /// Load from `path` if present, else build and save.
    pub fn load_or_build(n: usize, dir: &str, threads: usize) -> Table {
        let path = format!("{dir}/burnt_dist_n{n}.bin");
        if let Ok(bytes) = std::fs::read(&path) {
            if bytes.len() == num_states(n) {
                return Table { n, dist: bytes };
            }
        }
        let t = Table::build(n, threads);
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(&path, &t.dist);
        t
    }
}

pub fn breakpoints(s: &[i8]) -> u32 {
    let n = s.len();
    let mut bp = 0;
    for i in 0..n - 1 {
        if s[i + 1] != s[i] + 1 {
            bp += 1;
        }
    }
    if s[n - 1] != n as i8 {
        bp += 1;
    }
    bp
}

/// Signed inverse: if position `i` holds `±v`, the inverse holds `±(i+1)` at position `v-1`.
pub fn inverse(s: &[i8]) -> Stack {
    let mut inv = vec![0i8; s.len()];
    for (i, &x) in s.iter().enumerate() {
        let v = x.unsigned_abs() as usize;
        inv[v - 1] = if x < 0 { -((i + 1) as i8) } else { (i + 1) as i8 };
    }
    inv
}

/// Keep only the pancakes whose absolute value is in `keep` (sorted ascending), relabelled 1..m.
pub fn restrict(s: &[i8], keep: &[i8]) -> Stack {
    s.iter()
        .filter_map(|&x| {
            keep.iter().position(|&k| k == x.abs()).map(|p| if x < 0 { -((p + 1) as i8) } else { (p + 1) as i8 })
        })
        .collect()
}

/// Remove pancake `p` (by absolute value) and relabel.
pub fn delete(s: &[i8], p: i8) -> Stack {
    s.iter()
        .filter(|&&x| x.abs() != p)
        .map(|&x| if x.abs() > p { if x < 0 { x + 1 } else { x - 1 } } else { x })
        .collect()
}

/// Deletion lower bound with an exact table for size `t.n < s.len()`:
/// max over windows of consecutive values of size `t.n`, plus (if `n == t.n + 1`) every single deletion.
pub fn deletion_lb(s: &[i8], t: &Table) -> u32 {
    let n = s.len();
    let m = t.n;
    if n == m {
        return t.d(s) as u32;
    }
    assert!(m < n);
    let mut best = 0u32;
    if n == m + 1 {
        for p in 1..=n as i8 {
            best = best.max(t.d(&delete(s, p)) as u32);
        }
        return best;
    }
    for a in 1..=(n - m + 1) as i8 {
        let keep: Vec<i8> = (a..a + m as i8).collect();
        best = best.max(t.d(&restrict(s, &keep)) as u32);
    }
    best
}

/// Combined static lower bound. `use_inverse` adds the dual lookup.
pub fn static_lb(s: &[i8], t: Option<&Table>, use_inverse: bool) -> u32 {
    let mut h = breakpoints(s);
    if let Some(t) = t {
        h = h.max(deletion_lb(s, t));
    }
    if use_inverse {
        let inv = inverse(s);
        h = h.max(breakpoints(&inv));
        if let Some(t) = t {
            h = h.max(deletion_lb(&inv, t));
        }
    }
    h
}

/// Look-ahead bound of depth `k` on top of `static_lb`.
pub fn lookahead_lb(s: &[i8], t: Option<&Table>, use_inverse: bool, k: u32) -> u32 {
    let base = static_lb(s, t, use_inverse);
    if k == 0 || s.iter().enumerate().all(|(i, &x)| x == (i + 1) as i8) {
        return base;
    }
    let n = s.len();
    let mut child = s.to_vec();
    let mut best = u32::MAX;
    for f in 1..=n {
        child.copy_from_slice(s);
        flip_in_place(&mut child, f);
        best = best.min(1 + lookahead_lb(&child, t, use_inverse, k - 1));
    }
    base.max(best)
}

/// IDA* statistics.
#[derive(Debug, Default, Clone, Copy)]
pub struct SearchStats {
    pub nodes: u64,
    pub heuristic_calls: u64,
}

/// Exact distance by IDA* with the given heuristic. Returns `(d, stats)`; `None` if it
/// exceeds `max_depth`.
pub fn ida_star<H: Fn(&[i8]) -> u32>(start: &[i8], h: H, max_depth: u32) -> (Option<u32>, SearchStats) {
    let n = start.len();
    let mut stats = SearchStats::default();
    let mut s = start.to_vec();
    let is_goal = |x: &[i8]| x.iter().enumerate().all(|(i, &v)| v == (i + 1) as i8);
    fn dfs<H: Fn(&[i8]) -> u32>(
        s: &mut Vec<i8>,
        g: u32,
        bound: u32,
        last: usize,
        h: &H,
        stats: &mut SearchStats,
        is_goal: &dyn Fn(&[i8]) -> bool,
    ) -> bool {
        stats.nodes += 1;
        if is_goal(s) {
            return true;
        }
        stats.heuristic_calls += 1;
        if g + h(s) > bound {
            return false;
        }
        let n = s.len();
        for k in 1..=n {
            if k == last {
                continue;
            }
            flip_in_place(s, k);
            if dfs(s, g + 1, bound, k, h, stats, is_goal) {
                return true;
            }
            flip_in_place(s, k);
        }
        false
    }
    let _ = n;
    let mut bound = h(&s);
    while bound <= max_depth {
        if dfs(&mut s, 0, bound, 0, &h, &mut stats, &is_goal) {
            return (Some(bound), stats);
        }
        bound += 1;
    }
    (None, stats)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rank_unrank_roundtrip() {
        for n in 1..=6 {
            for idx in 0..num_states(n) {
                assert_eq!(rank(&unrank(n, idx)), idx);
            }
        }
    }

    #[test]
    fn known_diameters_and_minus_identity() {
        // OEIS A078941 / A078942 for n = 1..7
        let g = [1u8, 4, 6, 8, 10, 12, 14];
        for n in 1..=7 {
            let t = Table::build(n, 4);
            assert_eq!(t.diameter(), g[n - 1], "diameter n={n}");
            assert_eq!(t.d(&minus_identity(n)), g[n - 1], "-I_n n={n}");
            assert!(t.dist.iter().all(|&d| d != u8::MAX));
        }
    }

    #[test]
    fn bounds_are_admissible_and_inverse_is_exact() {
        let t5 = Table::build(5, 4);
        let t6 = Table::build(6, 4);
        for idx in 0..num_states(6) {
            let s = unrank(6, idx);
            let d = t6.dist[idx] as u32;
            assert_eq!(t6.d(&inverse(&s)) as u32, d, "d(S) == d(S^-1)");
            assert!(breakpoints(&s) <= d);
            assert!(static_lb(&s, Some(&t5), true) <= d);
        }
    }

    #[test]
    fn ida_star_matches_table() {
        let t6 = Table::build(6, 4);
        let t7 = Table::build(7, 4);
        for idx in (0..num_states(7)).step_by(9973) {
            let s = unrank(7, idx);
            let (d, _) = ida_star(&s, |x| static_lb(x, Some(&t6), true), 40);
            assert_eq!(d.unwrap(), t7.dist[idx] as u32);
        }
    }
}
