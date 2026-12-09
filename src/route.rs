use crate::grid::{Pick, WarehouseGrid};

/// Compute closed tour length starting and ending at depot `(0, 0)` for a given visit sequence.
pub fn tour_length(grid: &WarehouseGrid, order: &[Pick]) -> usize {
    if order.is_empty() {
        return 0;
    }
    let depot = Pick { aisle: 0, pos: 0 };
    let mut total = grid.dist(depot, order[0]);
    for w in order.windows(2) {
        total += grid.dist(w[0], w[1]);
    }
    total += grid.dist(*order.last().unwrap(), depot);
    total
}

/// Classical S-shape (traversal) heuristic — closely matches human row-by-row walking.
pub fn route_s_shape(grid: &WarehouseGrid, picks: &[Pick]) -> (usize, Vec<Pick>) {
    let by_aisle = grid.group_by_aisle(picks);
    let mut order = Vec::with_capacity(picks.len());
    let mut going_up = true;
    for (aisle, positions) in by_aisle.iter().enumerate() {
        if positions.is_empty() {
            continue;
        }
        if going_up {
            for &pos in positions {
                order.push(Pick { aisle, pos });
            }
        } else {
            for &pos in positions.iter().rev() {
                order.push(Pick { aisle, pos });
            }
        }
        going_up = !going_up;
    }
    let len = tour_length(grid, &order);
    (len, order)
}

/// Classical Return heuristic — enter every non-empty aisle from the bottom and return.
pub fn route_return(grid: &WarehouseGrid, picks: &[Pick]) -> (usize, Vec<Pick>) {
    let by_aisle = grid.group_by_aisle(picks);
    let mut order = Vec::with_capacity(picks.len());
    for (aisle, positions) in by_aisle.iter().enumerate() {
        for &pos in positions {
            order.push(Pick { aisle, pos });
        }
    }
    let len = tour_length(grid, &order);
    (len, order)
}

/// Equivalence classes for Ratliff & Rosenthal (1983) linear-time exact DP
/// on a single-block rectangular warehouse.
/// Each state encodes `(parity_top, parity_bottom, num_components)`:
/// - `0` = degree 0, `1` = odd degree, `2` = positive even degree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EqClass {
    S00_0 = 0, // (0, 0, 0) - empty
    S00_1 = 1, // (0, 0, 1) - closed tour (1 comp, no open edges)
    S20_1 = 2, // (2, 0, 1) - top even>0, bottom 0, 1 comp
    S02_1 = 3, // (0, 2, 1) - top 0, bottom even>0, 1 comp
    S11_1 = 4, // (1, 1, 1) - top odd, bottom odd, 1 comp
    S22_1 = 5, // (2, 2, 1) - both even>0, 1 comp
    S22_2 = 6, // (2, 2, 2) - both even>0, 2 comps (top & bottom separate)
}

const NUM_CLASSES: usize = 7;
const INF: usize = usize::MAX / 4;

/// Exact vertical aisle transition table from Ratliff & Rosenthal (1983), Table 1.
/// `v_type`:
///   1 = single full traverse (deg +1,+1, connects top-bot)
///   2 = top return           (deg +2, 0)
///   3 = bottom return        (deg  0,+2)
///   4 = largest gap split    (deg +2,+2, does NOT connect top-bot)
///   5 = double full traverse (deg +2,+2, connects top-bot)
///   6 = no vertical edges    (deg  0, 0)
fn apply_vertical(state: EqClass, v_type: u8) -> Option<EqClass> {
    use EqClass::*;
    match (state, v_type) {
        // From empty (0,0,0)
        (S00_0, 1) => Some(S11_1),
        (S00_0, 2) => Some(S20_1),
        (S00_0, 3) => Some(S02_1),
        (S00_0, 4) => Some(S22_2),
        (S00_0, 5) => Some(S22_1),
        (S00_0, 6) => Some(S00_0),

        // From (0,0,1): already closed tour, cannot add disconnected picks
        (S00_1, 6) => Some(S00_1),
        (S00_1, _) => None,

        // From (2,0,1): top connected, bottom deg 0
        (S20_1, 1) => Some(S11_1),
        (S20_1, 2) => Some(S20_1),
        (S20_1, 3) => Some(S22_2),
        (S20_1, 4) => Some(S22_2),
        (S20_1, 5) => Some(S22_1),
        (S20_1, 6) => Some(S20_1),

        // From (0,2,1): bottom connected, top deg 0
        (S02_1, 1) => Some(S11_1),
        (S02_1, 2) => Some(S22_2),
        (S02_1, 3) => Some(S02_1),
        (S02_1, 4) => Some(S22_2),
        (S02_1, 5) => Some(S22_1),
        (S02_1, 6) => Some(S02_1),

        // From (1,1,1): both odd, 1 component
        (S11_1, 1) => Some(S22_1),
        (S11_1, 2) => Some(S11_1),
        (S11_1, 3) => Some(S11_1),
        (S11_1, 4) => Some(S11_1),
        (S11_1, 5) => Some(S11_1),
        (S11_1, 6) => Some(S11_1),

        // From (2,2,1): both even>0, 1 component
        (S22_1, 1) => Some(S11_1),
        (S22_1, 2) => Some(S22_1),
        (S22_1, 3) => Some(S22_1),
        (S22_1, 4) => Some(S22_1),
        (S22_1, 5) => Some(S22_1),
        (S22_1, 6) => Some(S22_1),

        // From (2,2,2): both even>0, 2 components
        (S22_2, 1) => Some(S11_1), // single traverse merges the 2 components!
        (S22_2, 2) => Some(S22_2),
        (S22_2, 3) => Some(S22_2),
        (S22_2, 4) => Some(S22_2),
        (S22_2, 5) => Some(S22_1), // double traverse merges the 2 components!
        (S22_2, 6) => Some(S22_2),
        _ => None,
    }
}

/// Exact horizontal cross-aisle transition table from Ratliff & Rosenthal (1983), Table 2.
/// `h_type`:
///   0 = (0, 0) - 0 top, 0 bottom (cost 0)
///   1 = (1, 1) - 1 top, 1 bottom (cost 2 * spacing)
///   2 = (2, 0) - 2 top, 0 bottom (cost 2 * spacing)
///   3 = (0, 2) - 0 top, 2 bottom (cost 2 * spacing)
///   4 = (2, 2) - 2 top, 2 bottom (cost 4 * spacing)
fn apply_horizontal(state: EqClass, h_type: u8) -> Option<EqClass> {
    use EqClass::*;
    match (state, h_type) {
        (S00_0, 0) => Some(S00_0),
        (S00_1, 0) => Some(S00_1),

        (S20_1, 0) => Some(S00_1),
        (S20_1, 2) => Some(S20_1),

        (S02_1, 0) => Some(S00_1),
        (S02_1, 3) => Some(S02_1),

        (S11_1, 1) => Some(S11_1),

        (S22_1, 0) => Some(S00_1),
        (S22_1, 2) => Some(S20_1),
        (S22_1, 3) => Some(S02_1),
        (S22_1, 4) => Some(S22_1),

        (S22_2, 4) => Some(S22_2),
        _ => None,
    }
}

/// Compute the 6 vertical transition costs `(v_type, cost)` for an aisle given its sorted pick positions.
pub fn aisle_vertical_costs(aisle_len: usize, positions: &[usize], has_depot_at_bottom: bool) -> Vec<(u8, usize)> {
    let mut pts = positions.to_vec();
    if has_depot_at_bottom && !pts.contains(&0) {
        pts.push(0);
    }
    pts.sort_unstable();
    pts.dedup();

    if pts.is_empty() {
        // Empty aisle: can skip (6), single traverse (1), or double traverse (5)
        return vec![(6, 0), (1, aisle_len), (5, 2 * aisle_len)];
    }

    let min_p = pts[0];
    let max_p = *pts.last().unwrap();

    let mut costs = Vec::with_capacity(5);
    // (1) single full traverse
    costs.push((1, aisle_len));
    // (2) top return: from aisle_len down to min_p and back
    costs.push((2, 2 * (aisle_len - min_p)));
    // (3) bottom return: from 0 up to max_p and back
    costs.push((3, 2 * max_p));
    // (4) largest-gap split: requires >= 2 points (or top+bottom split)
    if pts.len() >= 2 {
        let mut best_gap = 0usize;
        for w in pts.windows(2) {
            best_gap = best_gap.max(w[1] - w[0]);
        }
        let gap_cost = 2 * (aisle_len - best_gap);
        costs.push((4, gap_cost));
    }
    // (5) double full traverse
    costs.push((5, 2 * aisle_len));
    costs
}

/// One aisle's choice recovered from the Ratliff-Rosenthal DP.
/// `h_type` is `None` for the last active aisle (no cross-aisle edges to the right).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AisleDecision {
    pub v_type: u8,
    pub h_type: Option<u8>,
}

const ALL_CLASSES: [EqClass; NUM_CLASSES] = [
    EqClass::S00_0,
    EqClass::S00_1,
    EqClass::S20_1,
    EqClass::S02_1,
    EqClass::S11_1,
    EqClass::S22_1,
    EqClass::S22_2,
];

/// Core DP with predecessor tracking. Returns the optimal length and the per-aisle
/// decisions for aisles `0..=last_active_aisle`, or `None` when there are no picks.
fn rr_solve(grid: &WarehouseGrid, picks: &[Pick]) -> Option<(usize, Vec<AisleDecision>)> {
    if picks.is_empty() {
        return None;
    }
    let by_aisle = grid.group_by_aisle(picks);
    let last_active_aisle = by_aisle.iter().rposition(|v| !v.is_empty()).unwrap_or(0);

    let h_costs = [
        (0u8, 0usize),
        (1, 2 * grid.aisle_spacing),
        (2, 2 * grid.aisle_spacing),
        (3, 2 * grid.aisle_spacing),
        (4, 4 * grid.aisle_spacing),
    ];

    // pred_v[a][cls] = (class before vertical, v_type); pred_h[a][cls] = (class before horizontal, h_type)
    let mut pred_v: Vec<[Option<(EqClass, u8)>; NUM_CLASSES]> = Vec::new();
    let mut pred_h: Vec<[Option<(EqClass, u8)>; NUM_CLASSES]> = Vec::new();

    // Before aisle 0: nothing placed yet; the depot at (0, 0) is injected as a point of aisle 0.
    let mut dp = [INF; NUM_CLASSES];
    dp[EqClass::S00_0 as usize] = 0;

    for aisle in 0..=last_active_aisle {
        let v_costs = aisle_vertical_costs(grid.aisle_len, &by_aisle[aisle], aisle == 0);

        let mut after_v = [INF; NUM_CLASSES];
        let mut pv = [None; NUM_CLASSES];
        for &st in &ALL_CLASSES {
            let base = dp[st as usize];
            if base >= INF {
                continue;
            }
            for &(vt, vc) in &v_costs {
                if let Some(nxt) = apply_vertical(st, vt) {
                    let cand = base + vc;
                    if cand < after_v[nxt as usize] {
                        after_v[nxt as usize] = cand;
                        pv[nxt as usize] = Some((st, vt));
                    }
                }
            }
        }
        pred_v.push(pv);

        if aisle == last_active_aisle {
            // Must finish in a single connected even-degree component.
            let finals = [EqClass::S00_1, EqClass::S20_1, EqClass::S02_1, EqClass::S22_1];
            let (best_len, mut cls) = finals
                .iter()
                .map(|&c| (after_v[c as usize], c))
                .min_by_key(|&(l, _)| l)
                .unwrap();
            assert!(best_len < INF, "Ratliff-Rosenthal DP found no feasible tour");

            // Backtrack.
            let mut plan = vec![AisleDecision { v_type: 6, h_type: None }; last_active_aisle + 1];
            for a in (0..=last_active_aisle).rev() {
                if a < last_active_aisle {
                    let (prev, ht) = pred_h[a][cls as usize].expect("broken horizontal predecessor");
                    plan[a].h_type = Some(ht);
                    cls = prev;
                }
                let (prev, vt) = pred_v[a][cls as usize].expect("broken vertical predecessor");
                plan[a].v_type = vt;
                cls = prev;
            }
            debug_assert_eq!(cls, EqClass::S00_0);
            return Some((best_len, plan));
        }

        let mut next_dp = [INF; NUM_CLASSES];
        let mut ph = [None; NUM_CLASSES];
        for &st in &ALL_CLASSES {
            let base = after_v[st as usize];
            if base >= INF {
                continue;
            }
            for &(ht, hc) in &h_costs {
                if let Some(nxt) = apply_horizontal(st, ht) {
                    let cand = base + hc;
                    if cand < next_dp[nxt as usize] {
                        next_dp[nxt as usize] = cand;
                        ph[nxt as usize] = Some((st, ht));
                    }
                }
            }
        }
        pred_h.push(ph);
        dp = next_dp;
    }
    unreachable!()
}

/// Ratliff & Rosenthal (1983) exact linear-time DP for optimal Steiner TSP tour length
/// in a single-block rectangular warehouse with depot at `(0, 0)`.
pub fn ratliff_rosenthal_optimal_length(grid: &WarehouseGrid, picks: &[Pick]) -> usize {
    rr_solve(grid, picks).map_or(0, |(len, _)| len)
}

/// Per-aisle decisions of an optimal Ratliff-Rosenthal tour (empty when there are no picks).
pub fn ratliff_rosenthal_plan(grid: &WarehouseGrid, picks: &[Pick]) -> Vec<AisleDecision> {
    rr_solve(grid, picks).map_or_else(Vec::new, |(_, plan)| plan)
}

/// Undirected multigraph on aisle-graph coordinates, used to rebuild the DP tour.
#[derive(Default)]
struct TourGraph {
    node_of: std::collections::HashMap<(usize, usize), usize>,
    coord: Vec<(usize, usize)>,
    adj: Vec<Vec<usize>>,              // node -> edge ids
    edges: Vec<(usize, usize, usize)>, // (u, v, weight)
}

impl TourGraph {
    fn node(&mut self, c: (usize, usize)) -> usize {
        if let Some(&id) = self.node_of.get(&c) {
            return id;
        }
        let id = self.coord.len();
        self.node_of.insert(c, id);
        self.coord.push(c);
        self.adj.push(Vec::new());
        id
    }

    fn add_edge(&mut self, a: (usize, usize), b: (usize, usize), w: usize, mult: usize) {
        if mult == 0 {
            return;
        }
        let (u, v) = (self.node(a), self.node(b));
        for _ in 0..mult {
            let e = self.edges.len();
            self.edges.push((u, v, w));
            self.adj[u].push(e);
            self.adj[v].push(e);
        }
    }

    /// Walk the aisle from `lo` to `hi` through every point of `pts` in between, `mult` times.
    fn add_chain(&mut self, aisle: usize, lo: usize, hi: usize, pts: &[usize], mult: usize) {
        let mut stops = vec![lo];
        stops.extend(pts.iter().copied().filter(|&p| lo < p && p < hi));
        if hi > lo {
            stops.push(hi);
        }
        self.node((aisle, lo));
        for w in stops.windows(2) {
            self.add_edge((aisle, w[0]), (aisle, w[1]), w[1] - w[0], mult);
        }
    }

    fn total_weight(&self) -> usize {
        self.edges.iter().map(|&(_, _, w)| w).sum()
    }

    /// Hierholzer: Euler circuit as a node sequence. Panics if any degree is odd
    /// or if some edge is unreachable from `start`.
    fn euler_circuit(&self, start: usize) -> Vec<usize> {
        for (v, a) in self.adj.iter().enumerate() {
            assert!(a.len() % 2 == 0, "odd degree at {:?}", self.coord[v]);
        }
        let mut used = vec![false; self.edges.len()];
        let mut ptr = vec![0usize; self.adj.len()];
        let mut stack = vec![start];
        let mut circuit = Vec::new();
        while let Some(&v) = stack.last() {
            while ptr[v] < self.adj[v].len() && used[self.adj[v][ptr[v]]] {
                ptr[v] += 1;
            }
            if ptr[v] == self.adj[v].len() {
                circuit.push(v);
                stack.pop();
            } else {
                let e = self.adj[v][ptr[v]];
                used[e] = true;
                let (a, b, _) = self.edges[e];
                stack.push(if a == v { b } else { a });
            }
        }
        assert!(used.iter().all(|&u| u), "DP edge set is disconnected");
        circuit.reverse();
        circuit
    }
}

/// Reconstruct an optimal visiting order from the Ratliff-Rosenthal DP.
///
/// The DP decisions are expanded into an Eulerian multigraph on the aisle graph,
/// an Euler circuit is taken from the depot, and picks are listed in order of first visit.
/// Returns `(tour_length(order), order)`; this equals `ratliff_rosenthal_optimal_length`.
pub fn ratliff_rosenthal_route(grid: &WarehouseGrid, picks: &[Pick]) -> (usize, Vec<Pick>) {
    let Some((dp_len, plan)) = rr_solve(grid, picks) else {
        return (0, Vec::new());
    };
    let by_aisle = grid.group_by_aisle(picks);
    let l = grid.aisle_len;
    let mut g = TourGraph::default();
    let depot = g.node((0, 0));

    for (aisle, d) in plan.iter().enumerate() {
        let mut pts = by_aisle[aisle].clone();
        if aisle == 0 && !pts.contains(&0) {
            pts.insert(0, 0);
        }
        match d.v_type {
            1 => g.add_chain(aisle, 0, l, &pts, 1),
            5 => g.add_chain(aisle, 0, l, &pts, 2),
            2 => g.add_chain(aisle, pts[0], l, &pts, 2),
            3 => g.add_chain(aisle, 0, *pts.last().unwrap(), &pts, 2),
            4 => {
                // Same gap rule as `aisle_vertical_costs`: first widest internal gap.
                let mut best_i = 0;
                for i in 0..pts.len() - 1 {
                    if pts[i + 1] - pts[i] > pts[best_i + 1] - pts[best_i] {
                        best_i = i;
                    }
                }
                g.add_chain(aisle, 0, pts[best_i], &pts, 2);
                g.add_chain(aisle, pts[best_i + 1], l, &pts, 2);
            }
            6 => {}
            other => unreachable!("unknown v_type {other}"),
        }
        let (top, bot) = match d.h_type {
            None | Some(0) => (0, 0),
            Some(1) => (1, 1),
            Some(2) => (2, 0),
            Some(3) => (0, 2),
            Some(4) => (2, 2),
            Some(other) => unreachable!("unknown h_type {other}"),
        };
        let s = grid.aisle_spacing;
        g.add_edge((aisle, l), (aisle + 1, l), s, top);
        g.add_edge((aisle, 0), (aisle + 1, 0), s, bot);
    }

    assert_eq!(g.total_weight(), dp_len, "edge set weight != DP value");

    let circuit = g.euler_circuit(depot);
    let mut wanted: std::collections::HashSet<(usize, usize)> =
        picks.iter().map(|p| (p.aisle, p.pos)).collect();
    let mut order = Vec::with_capacity(wanted.len());
    for &v in &circuit {
        let c = g.coord[v];
        if wanted.remove(&c) {
            order.push(Pick { aisle: c.0, pos: c.1 });
        }
    }
    assert!(wanted.is_empty(), "DP tour misses picks: {:?}", wanted);
    (tour_length(grid, &order), order)
}

/// Exact Held-Karp DP for small TSP instances (used to cross-verify Ratliff-Rosenthal DP).
pub fn held_karp_exact_tsp(grid: &WarehouseGrid, picks: &[Pick]) -> usize {
    let mut nodes = vec![Pick { aisle: 0, pos: 0 }];
    for &p in picks {
        if !nodes.contains(&p) {
            nodes.push(p);
        }
    }
    let n = nodes.len();
    if n <= 1 {
        return 0;
    }
    let mut d = vec![vec![0usize; n]; n];
    for i in 0..n {
        for j in 0..n {
            d[i][j] = grid.dist(nodes[i], nodes[j]);
        }
    }
    let full = 1usize << n;
    let mut dp = vec![vec![INF; n]; full];
    dp[1][0] = 0;
    for mask in 1..full {
        if (mask & 1) == 0 {
            continue;
        }
        for u in 0..n {
            let cur = dp[mask][u];
            if cur >= INF {
                continue;
            }
            for v in 1..n {
                if (mask & (1 << v)) == 0 {
                    let nmask = mask | (1 << v);
                    let cand = cur + d[u][v];
                    if cand < dp[nmask][v] {
                        dp[nmask][v] = cand;
                    }
                }
            }
        }
    }
    let mut best = INF;
    for u in 1..n {
        if dp[full - 1][u] < INF {
            best = best.min(dp[full - 1][u] + d[u][0]);
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ratliff_rosenthal_matches_held_karp_exact_tsp() {
        let grid = WarehouseGrid::new(5, 10, 3);
        let test_cases: Vec<Vec<Pick>> = vec![
            vec![Pick { aisle: 0, pos: 4 }, Pick { aisle: 2, pos: 7 }],
            vec![
                Pick { aisle: 0, pos: 2 },
                Pick { aisle: 0, pos: 8 },
                Pick { aisle: 1, pos: 5 },
                Pick { aisle: 2, pos: 9 },
                Pick { aisle: 3, pos: 1 },
                Pick { aisle: 4, pos: 6 },
            ],
            vec![
                Pick { aisle: 1, pos: 1 },
                Pick { aisle: 1, pos: 9 },
                Pick { aisle: 2, pos: 2 },
                Pick { aisle: 2, pos: 8 },
                Pick { aisle: 4, pos: 3 },
                Pick { aisle: 4, pos: 7 },
            ],
            vec![
                Pick { aisle: 0, pos: 9 },
                Pick { aisle: 1, pos: 8 },
                Pick { aisle: 2, pos: 9 },
                Pick { aisle: 3, pos: 2 },
                Pick { aisle: 4, pos: 1 },
            ],
        ];

        for picks in test_cases {
            let rr = ratliff_rosenthal_optimal_length(&grid, &picks);
            let hk = held_karp_exact_tsp(&grid, &picks);
            assert_eq!(rr, hk, "Mismatch on picks: {:?}", picks);
            let (route_len, order) = ratliff_rosenthal_route(&grid, &picks);
            assert_eq!(route_len, rr, "Reconstructed route length != DP on {:?}", picks);
            assert_eq!(order.len(), picks.len());
            let (s_len, _) = route_s_shape(&grid, &picks);
            let (r_len, _) = route_return(&grid, &picks);
            assert!(rr <= s_len, "RR {} > S-shape {}", rr, s_len);
            assert!(rr <= r_len, "RR {} > Return {}", rr, r_len);
        }
    }

    /// Deterministic LCG so the test needs no external crates.
    struct Lcg(u64);
    impl Lcg {
        fn next(&mut self, bound: usize) -> usize {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((self.0 >> 33) as usize) % bound
        }
    }

    fn check_instance(grid: &WarehouseGrid, picks: &[Pick]) {
        let rr = ratliff_rosenthal_optimal_length(grid, picks);
        let hk = held_karp_exact_tsp(grid, picks);
        assert_eq!(rr, hk, "DP != Held-Karp on {:?} (grid {:?})", picks, grid);
        let (route_len, order) = ratliff_rosenthal_route(grid, picks);
        assert_eq!(route_len, rr, "route != DP on {:?} (grid {:?})", picks, grid);
        let mut a = order.clone();
        let mut b = picks.to_vec();
        a.sort();
        b.sort();
        b.dedup();
        assert_eq!(a, b, "route is not a permutation of the picks");
    }

    #[test]
    fn random_instances_interior_picks() {
        let mut rng = Lcg(0x5eed);
        for _ in 0..3000 {
            let grid = WarehouseGrid::new(1 + rng.next(6), 2 + rng.next(9), 1 + rng.next(4));
            let k = 1 + rng.next(9);
            let picks: Vec<Pick> = (0..k)
                .map(|_| Pick {
                    aisle: rng.next(grid.num_aisles),
                    pos: 1 + rng.next(grid.aisle_len - 1),
                })
                .collect();
            check_instance(&grid, &picks);
        }
    }

    #[test]
    fn random_instances_with_cross_aisle_picks() {
        // Picks on the cross aisles themselves (pos == 0 or pos == aisle_len).
        let mut rng = Lcg(0xc0ffee);
        for _ in 0..3000 {
            let grid = WarehouseGrid::new(1 + rng.next(6), 1 + rng.next(9), 1 + rng.next(4));
            let k = 1 + rng.next(9);
            let picks: Vec<Pick> = (0..k)
                .map(|_| Pick {
                    aisle: rng.next(grid.num_aisles),
                    pos: rng.next(grid.aisle_len + 1),
                })
                .collect();
            check_instance(&grid, &picks);
        }
    }
}
