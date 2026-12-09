use sort_xplore::bundle::{
    burnt_init, count_inversions, emit_lean_witness, sequential_scan_flips,
    solve_burnt_pancake_idastar, BundleCostParams,
};
use sort_xplore::grid::{Pick, WarehouseGrid};
use sort_xplore::route::{
    held_karp_exact_tsp, ratliff_rosenthal_optimal_length, ratliff_rosenthal_plan,
    ratliff_rosenthal_route, route_return, route_s_shape,
};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        Some("compare") => run_compare(),
        Some("pancake") => {
            let n: usize = args
                .get(2)
                .and_then(|s| s.parse().ok())
                .unwrap_or(6);
            run_pancake(n);
        }
        _ => {
            println!("sort_xplore v2 (Rust core)");
            println!("Usage:");
            println!("  sort_xplore compare       # Compare S-shape, Return, and Ratliff-Rosenthal DP + bundle costs");
            println!("  sort_xplore pancake <n>   # Solve burnt pancake I_n^- via IDA* and emit Lean 4 certificate");
        }
    }
}

fn run_compare() {
    let grid = WarehouseGrid::new(5, 10, 3);
    let picks = vec![
        Pick { aisle: 0, pos: 2 },
        Pick { aisle: 0, pos: 8 },
        Pick { aisle: 1, pos: 5 },
        Pick { aisle: 2, pos: 9 },
        Pick { aisle: 3, pos: 1 },
        Pick { aisle: 4, pos: 6 },
    ];
    let (s_len, s_order) = route_s_shape(&grid, &picks);
    let (r_len, r_order) = route_return(&grid, &picks);
    let rr_len = ratliff_rosenthal_optimal_length(&grid, &picks);
    let hk_len = held_karp_exact_tsp(&grid, &picks);

    // Bundle initially sorted by row-major (aisle ascending, pos ascending)
    let initial_ids: Vec<usize> = (0..picks.len()).collect();
    let s_ids: Vec<usize> = s_order
        .iter()
        .map(|p| picks.iter().position(|x| x == p).unwrap())
        .collect();
    let r_ids: Vec<usize> = r_order
        .iter()
        .map(|p| picks.iter().position(|x| x == p).unwrap())
        .collect();
    let (rr_route_len, rr_order) = ratliff_rosenthal_route(&grid, &picks);
    let rr_ids: Vec<usize> = rr_order
        .iter()
        .map(|p| picks.iter().position(|x| x == p).unwrap())
        .collect();

    let params = BundleCostParams::default();
    let s_flips = sequential_scan_flips(&initial_ids, &s_ids);
    let r_flips = sequential_scan_flips(&initial_ids, &r_ids);
    let s_inv = count_inversions(&initial_ids, &s_ids);
    let r_inv = count_inversions(&initial_ids, &r_ids);

    println!("=== sort_xplore v2 Classroom/Warehouse Benchmark (5 aisles x len 10, spacing 3) ===");
    println!("Picks: {}", picks.len());
    println!(
        "S-shape          : travel={:>3}, scan_flips={:>2}, inversions={:>2}, joint_scan={:.2}, joint_presort={:.2}",
        s_len,
        s_flips,
        s_inv,
        s_len as f64 * params.travel_cost_per_unit + s_flips as f64 * params.scan_cost_per_sheet,
        s_len as f64 * params.travel_cost_per_unit + s_inv as f64 * params.presort_cost_per_inversion,
    );
    println!(
        "Return           : travel={:>3}, scan_flips={:>2}, inversions={:>2}, joint_scan={:.2}, joint_presort={:.2}",
        r_len,
        r_flips,
        r_inv,
        r_len as f64 * params.travel_cost_per_unit + r_flips as f64 * params.scan_cost_per_sheet,
        r_len as f64 * params.travel_cost_per_unit + r_inv as f64 * params.presort_cost_per_inversion,
    );
    let rr_flips = sequential_scan_flips(&initial_ids, &rr_ids);
    let rr_inv = count_inversions(&initial_ids, &rr_ids);
    println!(
        "Ratliff-Rosenthal: travel={:>3}, scan_flips={:>2}, inversions={:>2}, joint_scan={:.2}, joint_presort={:.2}",
        rr_route_len,
        rr_flips,
        rr_inv,
        rr_route_len as f64 * params.travel_cost_per_unit + rr_flips as f64 * params.scan_cost_per_sheet,
        rr_route_len as f64 * params.travel_cost_per_unit + rr_inv as f64 * params.presort_cost_per_inversion,
    );
    println!("  DP length={} / Held-Karp cross-check={}", rr_len, hk_len);
    println!(
        "  RR route: {}",
        rr_order
            .iter()
            .map(|p| format!("({},{})", p.aisle, p.pos))
            .collect::<Vec<_>>()
            .join(" -> ")
    );
    println!("  RR plan (v_type, h_type) per aisle: {:?}", ratliff_rosenthal_plan(&grid, &picks)
        .iter()
        .map(|d| (d.v_type, d.h_type))
        .collect::<Vec<_>>());
}

fn run_pancake(n: usize) {
    let start = burnt_init(n);
    let max_depth = 2 * n + 2;
    match solve_burnt_pancake_idastar(&start, max_depth) {
        Some(flips) => {
            println!("Solved burnt pancake I_{n}^- in {} flips: {:?}", flips.len(), flips);
            println!("\n-- Lean 4 certificate --");
            print!("{}", emit_lean_witness(n, &flips));
        }
        None => {
            println!("No solution found within depth {}", max_depth);
        }
    }
}
