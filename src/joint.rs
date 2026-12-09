//! Joint routing x bundle-scan optimisation (exact, small instances).
//!
//! The carrier holds a bundle (top to bottom) and, at each stop, flips past the sheets
//! still above the wanted one, pulls it out, and keeps the rest in order
//! (`bundle::sequential_scan_flips`). The flips for the next sheet `j` depend only on
//! the set `S` already delivered:
//!
//! ```text
//! flips(S, j) = |{ k not in S : k is above j in the initial bundle }|
//! ```
//!
//! so the summed flips of a whole order equal the inversion count between the bundle
//! and the delivery order, and the Held-Karp state `(S, i)` stays sufficient:
//! the transition cost is `d(i, j) + lambda * flips(S, j)`.

use crate::grid::{Pick, WarehouseGrid};

const INF: u64 = u64::MAX / 4;

/// A delivery instance: distinct picks, a depot at `(0, 0)`, and the initial bundle
/// as a top-to-bottom permutation of pick indices.
#[derive(Debug, Clone)]
pub struct JointInstance {
    pub n: usize,
    /// `d[i][j]` between picks; index `n` is the depot.
    pub d: Vec<Vec<u64>>,
    /// `above[j]`: bitmask of picks initially above `j` in the bundle.
    pub above: Vec<u64>,
}

impl JointInstance {
    pub fn new(grid: &WarehouseGrid, picks: &[Pick], bundle: &[usize]) -> Self {
        let n = picks.len();
        assert!(n <= 63, "at most 63 picks (bitmask width)");
        assert_eq!(bundle.len(), n, "bundle must list every pick once");
        let mut seen = vec![false; n];
        for &b in bundle {
            assert!(b < n && !seen[b], "bundle must be a permutation of 0..n");
            seen[b] = true;
        }
        for i in 0..n {
            for j in (i + 1)..n {
                assert!(picks[i] != picks[j], "picks must be distinct");
            }
        }
        let mut nodes = picks.to_vec();
        nodes.push(Pick { aisle: 0, pos: 0 });
        let d = nodes
            .iter()
            .map(|&a| nodes.iter().map(|&b| grid.dist(a, b) as u64).collect())
            .collect();
        let mut pos = vec![0usize; n];
        for (p, &k) in bundle.iter().enumerate() {
            pos[k] = p;
        }
        let above = (0..n)
            .map(|j| (0..n).filter(|&k| pos[k] < pos[j]).fold(0u64, |m, k| m | (1u64 << k)))
            .collect();
        Self { n, d, above }
    }

    #[inline]
    pub fn flips(&self, delivered: u64, j: usize) -> u64 {
        (self.above[j] & !delivered).count_ones() as u64
    }

    /// Walking length of the closed tour depot -> order -> depot.
    pub fn walk(&self, order: &[usize]) -> u64 {
        if order.is_empty() {
            return 0;
        }
        let dep = self.n;
        let mut t = self.d[dep][order[0]];
        for w in order.windows(2) {
            t += self.d[w[0]][w[1]];
        }
        t + self.d[*order.last().unwrap()][dep]
    }

    /// Total flips when delivering in `order` (equals the inversion count).
    pub fn total_flips(&self, order: &[usize]) -> u64 {
        let mut s = 0u64;
        let mut f = 0;
        for &j in order {
            f += self.flips(s, j);
            s |= 1u64 << j;
        }
        f
    }
}

/// Result of one optimisation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JointSolution {
    pub walk: u64,
    pub flips: u64,
    pub order: Vec<usize>,
}

/// Exact minimum of `lam_den * walk + lam_num * flips` (so lambda = num / den per sheet),
/// by Held-Karp over `(S, i)`. Ties are broken towards fewer flips.
pub fn joint_held_karp(inst: &JointInstance, lam_num: u64, lam_den: u64) -> JointSolution {
    let n = inst.n;
    if n == 0 {
        return JointSolution { walk: 0, flips: 0, order: vec![] };
    }
    assert!(n <= 24, "joint_held_karp is limited to 24 picks");
    let full = (1usize << n) - 1;
    let dep = n;
    // key = (weighted cost, flips) lexicographic, packed as two arrays
    let mut cost = vec![INF; (full + 1) * n];
    let mut flp = vec![INF; (full + 1) * n];
    let better = |c: u64, f: u64, oc: u64, of: u64| c < oc || (c == oc && f < of);
    for j in 0..n {
        let f = inst.flips(0, j);
        let idx = (1 << j) * n + j;
        cost[idx] = lam_den * inst.d[dep][j] + lam_num * f;
        flp[idx] = f;
    }
    for s in 1..=full {
        for i in 0..n {
            let c = cost[s * n + i];
            if c >= INF || s & (1 << i) == 0 {
                continue;
            }
            let fi = flp[s * n + i];
            for j in 0..n {
                if s & (1 << j) != 0 {
                    continue;
                }
                let f = inst.flips(s as u64, j);
                let ns = s | (1 << j);
                let nc = c + lam_den * inst.d[i][j] + lam_num * f;
                let nf = fi + f;
                let idx = ns * n + j;
                if better(nc, nf, cost[idx], flp[idx]) {
                    cost[idx] = nc;
                    flp[idx] = nf;
                }
            }
        }
    }
    // close the tour
    let mut best = (INF, INF, 0usize);
    for i in 0..n {
        let c = cost[full * n + i];
        if c >= INF {
            continue;
        }
        let tc = c + lam_den * inst.d[i][dep];
        if better(tc, flp[full * n + i], best.0, best.1) {
            best = (tc, flp[full * n + i], i);
        }
    }
    // backtrack
    let mut order = vec![best.2];
    let mut s = full;
    let mut i = best.2;
    while s.count_ones() > 1 {
        let ps = s & !(1 << i);
        let f = inst.flips(ps as u64, i);
        let mut found = None;
        for p in 0..n {
            if ps & (1 << p) == 0 {
                continue;
            }
            let c = cost[ps * n + p];
            if c >= INF {
                continue;
            }
            if c + lam_den * inst.d[p][i] + lam_num * f == cost[s * n + i]
                && flp[ps * n + p] + f == flp[s * n + i]
            {
                found = Some(p);
                break;
            }
        }
        let p = found.expect("backtrack failed");
        order.push(p);
        s = ps;
        i = p;
    }
    order.reverse();
    let sol = JointSolution { walk: inst.walk(&order), flips: inst.total_flips(&order), order };
    debug_assert_eq!(lam_den * sol.walk + lam_num * sol.flips, best.0);
    sol
}

/// Budget front: entry `b` is the shortest walk among orders with total flips `<= b`
/// (`b = 0 ..= n(n-1)/2`), with one witnessing order.
/// Memory `O(2^n * n * n^2)`; intended for `n <= 12`.
pub fn budget_front(inst: &JointInstance) -> Vec<JointSolution> {
    let n = inst.n;
    if n == 0 {
        return vec![JointSolution { walk: 0, flips: 0, order: vec![] }];
    }
    assert!(n <= 13, "budget_front is limited to 13 picks");
    let full = (1usize << n) - 1;
    let dep = n;
    let fmax = n * (n - 1) / 2;
    let w = fmax + 1;
    let at = |s: usize, i: usize, f: usize| (s * n + i) * w + f;
    let mut dp = vec![u32::MAX; (full + 1) * n * w];
    for j in 0..n {
        let f = inst.flips(0, j) as usize;
        dp[at(1 << j, j, f)] = inst.d[dep][j] as u32;
    }
    for s in 1..=full {
        for i in 0..n {
            if s & (1 << i) == 0 {
                continue;
            }
            for f in 0..w {
                let c = dp[at(s, i, f)];
                if c == u32::MAX {
                    continue;
                }
                for j in 0..n {
                    if s & (1 << j) != 0 {
                        continue;
                    }
                    let nf = f + inst.flips(s as u64, j) as usize;
                    let nc = c + inst.d[i][j] as u32;
                    let idx = at(s | (1 << j), j, nf);
                    if nc < dp[idx] {
                        dp[idx] = nc;
                    }
                }
            }
        }
    }
    // exact-flips optimum, then prefix minimum over the budget
    let mut exact: Vec<Option<(u32, usize)>> = vec![None; w];
    for f in 0..w {
        for i in 0..n {
            let c = dp[at(full, i, f)];
            if c == u32::MAX {
                continue;
            }
            let tc = c + inst.d[i][dep] as u32;
            if exact[f].map_or(true, |(bc, _)| tc < bc) {
                exact[f] = Some((tc, i));
            }
        }
    }
    let rebuild = |f_end: usize, i_end: usize| -> Vec<usize> {
        let mut order = vec![i_end];
        let (mut s, mut i, mut f) = (full, i_end, f_end);
        while s.count_ones() > 1 {
            let ps = s & !(1 << i);
            let inc = inst.flips(ps as u64, i) as usize;
            let pf = f - inc;
            let target = dp[at(s, i, f)];
            let p = (0..n)
                .find(|&p| {
                    ps & (1 << p) != 0
                        && dp[at(ps, p, pf)] != u32::MAX
                        && dp[at(ps, p, pf)] + inst.d[p][i] as u32 == target
                })
                .expect("front backtrack failed");
            order.push(p);
            s = ps;
            i = p;
            f = pf;
        }
        order.reverse();
        order
    };
    let mut out = Vec::with_capacity(w);
    let mut best: Option<(u32, usize, usize)> = None; // (walk, f, i)
    for f in 0..w {
        if let Some((c, i)) = exact[f] {
            if best.map_or(true, |(bc, _, _)| c < bc) {
                best = Some((c, f, i));
            }
        }
        match best {
            Some((c, bf, bi)) => {
                let order = rebuild(bf, bi);
                debug_assert_eq!(inst.walk(&order), c as u64);
                out.push(JointSolution { walk: c as u64, flips: bf as u64, order });
            }
            None => out.push(JointSolution { walk: u64::MAX, flips: u64::MAX, order: vec![] }),
        }
    }
    out
}

/// Weighted cost `den * walk + num * flips` of an order (flips = inversions w.r.t. the bundle).
pub fn weighted_cost(inst: &JointInstance, order: &[usize], num: u64, den: u64) -> u64 {
    den * inst.walk(order) + num * inst.total_flips(order)
}

/// Local search for large instances (no optimality guarantee): first-improvement over
/// relocate (one item or a block of 2-3), segment reversal (2-opt) and swap, started from
/// every order in `starts`, followed by `kicks` random double-bridge perturbations
/// (iterated local search). Returns the best order found.
pub fn joint_local_search(
    inst: &JointInstance,
    num: u64,
    den: u64,
    starts: &[Vec<usize>],
    kicks: usize,
    seed: u64,
) -> JointSolution {
    local_search_by(inst, |o| weighted_cost(inst, o, num, den), starts, kicks, seed)
}

/// Budgeted version (heuristic): shortest walk among orders with at most `budget` flips.
/// Infeasible orders are penalised by their excess flips, so any start is allowed;
/// the bundle order itself (0 flips) is always feasible.
pub fn budget_local_search(
    inst: &JointInstance,
    budget: u64,
    starts: &[Vec<usize>],
    kicks: usize,
    seed: u64,
) -> JointSolution {
    const BIG: u64 = 1 << 32;
    local_search_by(
        inst,
        |o| {
            let f = inst.total_flips(o);
            f.saturating_sub(budget) * BIG + inst.walk(o)
        },
        starts,
        kicks,
        seed,
    )
}

/// Generic iterated local search over delivery orders for any cost function.
pub fn local_search_by<F: Fn(&[usize]) -> u64>(
    inst: &JointInstance,
    cost: F,
    starts: &[Vec<usize>],
    kicks: usize,
    seed: u64,
) -> JointSolution {
    let n = inst.n;
    let descend = |mut o: Vec<usize>| -> (u64, Vec<usize>) {
        let mut c = cost(&o);
        loop {
            let mut improved = false;
            // relocate blocks of length 1..=3
            'outer: for len in 1..=3usize.min(n) {
                for i in 0..=n - len {
                    for j in 0..=n - len {
                        if j == i {
                            continue;
                        }
                        let mut cand = o.clone();
                        let block: Vec<usize> = cand.drain(i..i + len).collect();
                        let at = j.min(cand.len());
                        cand.splice(at..at, block);
                        let cc = cost(&cand);
                        if cc < c {
                            o = cand;
                            c = cc;
                            improved = true;
                            break 'outer;
                        }
                    }
                }
            }
            if !improved {
                'rev: for i in 0..n {
                    for j in i + 1..n {
                        let mut cand = o.clone();
                        cand[i..=j].reverse();
                        let cc = cost(&cand);
                        if cc < c {
                            o = cand;
                            c = cc;
                            improved = true;
                            break 'rev;
                        }
                        let mut cand = o.clone();
                        cand.swap(i, j);
                        let cc = cost(&cand);
                        if cc < c {
                            o = cand;
                            c = cc;
                            improved = true;
                            break 'rev;
                        }
                    }
                }
            }
            if !improved {
                return (c, o);
            }
        }
    };
    let mut rng = seed.max(1);
    let mut next = |b: usize| {
        rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((rng >> 33) as usize) % b.max(1)
    };
    let mut best: Option<(u64, Vec<usize>)> = None;
    for s in starts {
        let r = descend(s.clone());
        if best.as_ref().map_or(true, |b| r.0 < b.0) {
            best = Some(r);
        }
    }
    let (mut bc, mut bo) = best.expect("at least one start order");
    for _ in 0..kicks {
        if n < 8 {
            break;
        }
        // double bridge: A B C D -> A C B D
        let mut cuts = [1 + next(n - 1), 1 + next(n - 1), 1 + next(n - 1)];
        cuts.sort_unstable();
        let (a, b, c) = (cuts[0], cuts[1], cuts[2]);
        if a == b || b == c {
            continue;
        }
        let mut cand = bo[..a].to_vec();
        cand.extend_from_slice(&bo[b..c]);
        cand.extend_from_slice(&bo[a..b]);
        cand.extend_from_slice(&bo[c..]);
        let (cc, co) = descend(cand);
        if cc < bc {
            bc = cc;
            bo = co;
        }
    }
    JointSolution { walk: inst.walk(&bo), flips: inst.total_flips(&bo), order: bo }
}

/// Exhaustive reference (all `n!` orders): budget front by brute force. Test use, `n <= 8`.
pub fn brute_force_front(inst: &JointInstance) -> Vec<u64> {
    let n = inst.n;
    let fmax = n * n.saturating_sub(1) / 2;
    let mut exact = vec![u64::MAX; fmax + 1];
    let mut perm: Vec<usize> = (0..n).collect();
    fn heap(k: usize, a: &mut Vec<usize>, inst: &JointInstance, exact: &mut Vec<u64>) {
        if k <= 1 {
            let f = inst.total_flips(a) as usize;
            let w = inst.walk(a);
            if w < exact[f] {
                exact[f] = w;
            }
            return;
        }
        for i in 0..k {
            heap(k - 1, a, inst, exact);
            if k % 2 == 0 { a.swap(i, k - 1) } else { a.swap(0, k - 1) }
        }
    }
    heap(n, &mut perm, inst, &mut exact);
    let mut run = u64::MAX;
    exact.iter().map(|&e| { run = run.min(e); run }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bundle::{count_inversions, sequential_scan_flips};
    use crate::route::ratliff_rosenthal_optimal_length;

    struct Lcg(u64);
    impl Lcg {
        fn next(&mut self, bound: usize) -> usize {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((self.0 >> 33) as usize) % bound
        }
        fn shuffle(&mut self, v: &mut [usize]) {
            for i in (1..v.len()).rev() {
                let j = self.next(i + 1);
                v.swap(i, j);
            }
        }
    }

    fn random_instance(rng: &mut Lcg, n: usize) -> (WarehouseGrid, Vec<Pick>, Vec<usize>) {
        let grid = loop {
            let g = WarehouseGrid::new(1 + rng.next(5), 3 + rng.next(7), 1 + rng.next(3));
            if g.num_aisles * (g.aisle_len - 1) >= n {
                break g;
            }
        };
        let mut picks: Vec<Pick> = Vec::new();
        while picks.len() < n {
            let p = Pick { aisle: rng.next(grid.num_aisles), pos: 1 + rng.next(grid.aisle_len - 1) };
            if !picks.contains(&p) {
                picks.push(p);
            }
        }
        let mut bundle: Vec<usize> = (0..n).collect();
        rng.shuffle(&mut bundle);
        (grid, picks, bundle)
    }

    #[test]
    fn scan_flips_equal_inversions() {
        let mut rng = Lcg(7);
        for n in 0..12 {
            for _ in 0..200 {
                let mut a: Vec<usize> = (0..n).collect();
                let mut b: Vec<usize> = (0..n).collect();
                rng.shuffle(&mut a);
                rng.shuffle(&mut b);
                assert_eq!(sequential_scan_flips(&a, &b), count_inversions(&a, &b));
            }
        }
    }

    #[test]
    fn six_sheet_regression_example() {
        // 3 aisles of length 5, spacing 2; picks at positions 1 and 4 of each aisle,
        // numbered 0..5 aisle by aisle; bundle 0,3,4,1,5,2.
        let grid = WarehouseGrid::new(3, 5, 2);
        let picks: Vec<Pick> = (0..3)
            .flat_map(|a| [Pick { aisle: a, pos: 1 }, Pick { aisle: a, pos: 4 }])
            .collect();
        let inst = JointInstance::new(&grid, &picks, &[0, 3, 4, 1, 5, 2]);
        let front = budget_front(&inst);
        let walks: Vec<u64> = front.iter().take(4).map(|s| s.walk).collect();
        assert_eq!(walks, vec![40, 34, 28, 22]);
        assert_eq!(front[0].order, vec![0, 3, 4, 1, 5, 2]);
        for (b, s) in front.iter().enumerate() {
            assert!(s.flips as usize <= b);
            assert_eq!(inst.walk(&s.order), s.walk);
            assert_eq!(inst.total_flips(&s.order), s.flips);
        }
        // walk-only optimum is the Ratliff-Rosenthal value
        assert_eq!(front.last().unwrap().walk, ratliff_rosenthal_optimal_length(&grid, &picks) as u64);
        // weighted sum: below 6 per sheet the 3-flip order wins, above 6 the 0-flip order
        assert_eq!(joint_held_karp(&inst, 5, 1).flips, 3);
        assert_eq!(joint_held_karp(&inst, 7, 1).flips, 0);
    }

    #[test]
    fn budget_local_search_respects_budget_and_is_close() {
        let mut rng = Lcg(99);
        let (mut hits, mut total) = (0, 0);
        for _ in 0..60 {
            let n = 6 + rng.next(5);
            let (grid, picks, bundle) = random_instance(&mut rng, n);
            let inst = JointInstance::new(&grid, &picks, &bundle);
            let front = budget_front(&inst);
            for b in [0u64, 1, 2, 4, 8] {
                let ls = budget_local_search(&inst, b, &[bundle.clone()], 10, 5);
                assert!(ls.flips <= b);
                assert!(ls.walk >= front[b as usize].walk);
                total += 1;
                if ls.walk == front[b as usize].walk {
                    hits += 1;
                }
            }
        }
        assert!(hits * 10 >= total * 8, "budget LS hit only {hits}/{total}");
    }

    #[test]
    fn front_and_weighted_dp_match_brute_force() {
        let mut rng = Lcg(42);
        for _ in 0..300 {
            let n = 1 + rng.next(7);
            let (grid, picks, bundle) = random_instance(&mut rng, n);
            let inst = JointInstance::new(&grid, &picks, &bundle);
            let bf = brute_force_front(&inst);
            let front = budget_front(&inst);
            assert_eq!(front.iter().map(|s| s.walk).collect::<Vec<_>>(), bf, "{picks:?} {bundle:?}");
            // lambda = 0 gives the pure walking optimum (Ratliff-Rosenthal)
            let rr = ratliff_rosenthal_optimal_length(&grid, &picks) as u64;
            assert_eq!(joint_held_karp(&inst, 0, 1).walk, rr);
            assert_eq!(*bf.last().unwrap(), rr);
            // budget 0 is the fixed bundle order
            assert_eq!(bf[0], inst.walk(&bundle));
            // weighted optimum equals the best point of the front
            for (num, den) in [(1u64, 4u64), (2, 5), (1, 1), (3, 1), (10, 1)] {
                let hk = joint_held_karp(&inst, num, den);
                let best = bf.iter().enumerate().map(|(f, &w)| den * w + num * f as u64).min().unwrap();
                assert_eq!(den * hk.walk + num * hk.flips, best);
                assert_eq!(inst.walk(&hk.order), hk.walk);
                assert_eq!(inst.total_flips(&hk.order), hk.flips);
            }
        }
    }
}
