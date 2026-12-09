/// Bundle-sorting & search cost models for `sort_xplore` v2, including
/// the Burnt Pancake (signed prefix reversal) solver and Lean 4 witness emitter.

#[derive(Debug, Clone, Copy)]
pub struct BundleCostParams {
    /// Cost per sheet flipped/scanned when searching sequentially in the carried bundle.
    pub scan_cost_per_sheet: f64,
    /// Cost per inversion (or swap) when pre-sorting the bundle before walking.
    pub presort_cost_per_inversion: f64,
    /// Walking speed scaling (cost per unit grid distance).
    pub travel_cost_per_unit: f64,
}

impl Default for BundleCostParams {
    fn default() -> Self {
        Self {
            scan_cost_per_sheet: 0.4,
            presort_cost_per_inversion: 0.25,
            travel_cost_per_unit: 1.0,
        }
    }
}

/// Count inversions between `target_order` (desired delivery order of item IDs)
/// and `initial_bundle` (current top-to-bottom order of item IDs).
pub fn count_inversions(initial_bundle: &[usize], target_order: &[usize]) -> usize {
    let n = target_order.len();
    let mut rank = vec![0usize; n];
    for (r, &id) in target_order.iter().enumerate() {
        rank[id] = r;
    }
    let mapped: Vec<usize> = initial_bundle.iter().map(|&id| rank[id]).collect();
    let mut inv = 0;
    for i in 0..mapped.len() {
        for j in (i + 1)..mapped.len() {
            if mapped[i] > mapped[j] {
                inv += 1;
            }
        }
    }
    inv
}

/// Expected sequential scan cost (in sheet flips) if the carrier does NOT pre-sort
/// and scans from the top of the remaining bundle for each stop in `target_order`.
///
/// When every sheet is delivered once, this equals `count_inversions` exactly: each pair
/// "k above j in the bundle, but j delivered first" is flipped past exactly once
/// (tested in `joint::tests::scan_flips_equal_inversions`). `joint` builds on this.
pub fn sequential_scan_flips(initial_bundle: &[usize], target_order: &[usize]) -> usize {
    let mut stack = initial_bundle.to_vec();
    let mut total_flips = 0usize;
    for &item in target_order {
        if let Some(pos) = stack.iter().position(|&x| x == item) {
            total_flips += pos;
            stack.remove(pos);
        }
    }
    total_flips
}

/// Apply a burnt pancake flip of prefix length `k` (`1 <= k <= state.len()`):
/// reverse the first `k` elements and negate their signs.
pub fn burnt_flip(state: &[i32], k: usize) -> Vec<i32> {
    assert!(k >= 1 && k <= state.len());
    let mut next = state.to_vec();
    for i in 0..k {
        next[i] = -state[k - 1 - i];
    }
    next
}

/// Standard burnt pancake starting stack `[-1, -2, ..., -n]` (all burnt-side up).
pub fn burnt_init(n: usize) -> Vec<i32> {
    (1..=n as i32).map(|x| -x).collect()
}

/// Goal stack `[1, 2, ..., n]` (sorted, all burnt-side down).
pub fn burnt_goal(n: usize) -> Vec<i32> {
    (1..=n as i32).collect()
}

/// Admissible burnt pancake breakpoint lower bound (Gates-Papadimitriou / Cibulka).
/// Counts adjacent pairs (with virtual bottom `n + 1`) that are not consecutive
/// signed integers `(a, a + 1)`.
pub fn burnt_breakpoints(state: &[i32]) -> usize {
    let n = state.len() as i32;
    let mut bp = 0usize;
    for i in 0..(state.len() - 1) {
        if state[i + 1] != state[i] + 1 {
            bp += 1;
        }
    }
    if state[state.len() - 1] != n {
        bp += 1;
    }
    bp
}

/// Exact IDA* solver for burnt pancake sorting from `start` to `[1, ..., n]`.
/// Returns `Some(flips)` if a solution exists within `max_depth`, else `None`.
pub fn solve_burnt_pancake_idastar(start: &[i32], max_depth: usize) -> Option<Vec<usize>> {
    let n = start.len();
    let goal = burnt_goal(n);
    if start == goal.as_slice() {
        return Some(Vec::new());
    }

    let mut state = start.to_vec();
    let mut path = Vec::new();

    for bound in burnt_breakpoints(&state)..=max_depth {
        if dfs_burnt(&mut state, &goal, 0, bound, 0, &mut path) {
            return Some(path);
        }
    }
    None
}

fn dfs_burnt(
    state: &mut [i32],
    goal: &[i32],
    depth: usize,
    bound: usize,
    last_flip: usize,
    path: &mut Vec<usize>,
) -> bool {
    let h = burnt_breakpoints(state);
    if depth + h > bound {
        return false;
    }
    if h == 0 && state == goal {
        return true;
    }
    let n = state.len();
    for k in 1..=n {
        if k == last_flip {
            continue;
        }
        // In-place prefix reversal + negation
        let mut i = 0;
        let mut j = k - 1;
        while i < j {
            let tmp = -state[i];
            state[i] = -state[j];
            state[j] = tmp;
            i += 1;
            j -= 1;
        }
        if i == j {
            state[i] = -state[i];
        }

        path.push(k);
        if dfs_burnt(state, goal, depth + 1, bound, k, path) {
            return true;
        }
        path.pop();

        // Undo flip (involution)
        let mut i = 0;
        let mut j = k - 1;
        while i < j {
            let tmp = -state[i];
            state[i] = -state[j];
            state[j] = tmp;
            i += 1;
            j -= 1;
        }
        if i == j {
            state[i] = -state[i];
        }
    }
    false
}

/// Emit a zero-dependency Lean 4 theorem snippet verifying a burnt pancake flip witness.
pub fn emit_lean_witness(n: usize, flips: &[usize]) -> String {
    let list_str = flips
        .iter()
        .map(|k| k.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "def witness_{n} : List Nat := [{list_str}]\n\
         \n\
         theorem burnt_upper_{n} :\n\
         \x20\x20applyFlips witness_{n} (burntInit {n}) = burntGoal {n} ∧ witness_{n}.length = {} := by\n\
         \x20\x20decide\n",
        flips.len()
    )
}
