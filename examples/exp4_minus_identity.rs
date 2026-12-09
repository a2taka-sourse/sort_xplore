//! Item 4 focus: which two-pancake insertions into -I_n raise the distance by >= 3?
//! Lists them for n = 4..7 (target size n+2 <= 9) in a size-independent notation:
//! inserted values a < b (as offsets from the ends), positions, signs.
use sort_xplore::bp::*;
use std::collections::BTreeMap;

fn insert2(s: &[i8], a: i8, b: i8, pa: usize, pb: usize, sa: i8, sb: i8) -> Stack {
    let m = s.len() + 2;
    let others: Vec<i8> = (1..=m as i8).filter(|&v| v != a && v != b).collect();
    let mut it = s.iter();
    (0..m)
        .map(|p| {
            if p == pa { sa * a } else if p == pb { sb * b } else {
                let &x = it.next().unwrap();
                let v = others[(x.abs() - 1) as usize];
                if x < 0 { -v } else { v }
            }
        })
        .collect()
}

/// Size-independent label of a value/position: "k" from the start or "E-k" from the end.
fn lab(x: usize, m: usize) -> String {
    if x <= 3 { format!("{x}") } else if m - x <= 3 { format!("E-{}", m - x) } else { "mid".into() }
}

fn main() {
    let dir = "D:/tools/sort_xplore_data";
    let mut pattern_by_n: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for n in 4..=7usize {
        let tm = Table::load_or_build(n + 2, dir, 16);
        let s = minus_identity(n);
        let ds = tm_dist_small(n);
        let m = n + 2;
        let mut hist = [0u64; 8];
        let mut list = Vec::new();
        for a in 1..=m as i8 {
            for b in (a + 1)..=m as i8 {
                for pa in 0..m {
                    for pb in 0..m {
                        if pa == pb { continue; }
                        for sa in [-1i8, 1] {
                            for sb in [-1i8, 1] {
                                let t = insert2(&s, a, b, pa, pb, sa, sb);
                                let delta = tm.d(&t) as i32 - ds as i32;
                                hist[delta.clamp(0, 7) as usize] += 1;
                                if delta >= 3 {
                                    let key = format!("a={} b={} pa={} pb={} sa={} sb={}",
                                        lab(a as usize, m), lab(b as usize, m), lab(pa + 1, m), lab(pb + 1, m), sa, sb);
                                    pattern_by_n.entry(key).or_default().push(n);
                                    list.push(t);
                                }
                            }
                        }
                    }
                }
            }
        }
        let all_minus_identity = list.iter().all(|t| *t == minus_identity(m));
        println!("n={n} d(-I_n)={ds} Delta histogram {:?}; Delta>=3 count {}; all of them equal -I_(n+2): {}", hist, list.len(), all_minus_identity);
        for t in list.iter().take(12) { println!("   {:?}", t); }
    }
    println!("\nsize-independent patterns with Delta>=3 and the n where they hold:");
    for (k, v) in &pattern_by_n { println!("  {k}: {:?}", v); }
}

fn tm_dist_small(n: usize) -> u8 {
    Table::load_or_build(n, "D:/tools/sort_xplore_data", 16).d(&minus_identity(n))
}
