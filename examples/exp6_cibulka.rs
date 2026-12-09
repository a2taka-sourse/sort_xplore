//! Strategy item 6 (computational part): Cibulka's potential (arXiv:0901.3119, Section 3).
//!
//! v(C) = a - a⁻ - (b - b⁻)/3 + (o - o⁻)/3 + l - l⁻ + (ll - ll⁻)/3, with x⁻(C) = x(-C) (all signs flipped).
//!   a: adjacencies (next = this + 1), a⁻: anti-adjacencies (next = this - 1), both interior only;
//!   block: maximal run of >= 2 plates linked by adjacencies; clan: same with anti-adjacencies;
//!   b: blocks not containing the top plate ("deep"); b⁻: deep clans;
//!   o: top plate is a free -1 (in no block or clan), or 1 is in a block;
//!   l: bottom plate is +n;  ll: the two lowest are +(n-1), +n.
//! Lemma 2: one flip raises v by at most 4/3, so d(C) >= ceil(3/4 (v(I) - v(C))).
//! Checks, on every stack and every flip (n <= 8, and n = 9): 3Δv <= 4; v(I) = n + 2/3; the bound
//! never exceeds the exact distance; how it compares with breakpoints and with the static bound.
use sort_xplore::bp::*;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// 3 * (a - b/3 + o/3 + l + ll/3) for one orientation; v3(C) = part(C) - part(-C).
fn part3(s: &[i8]) -> i32 {
    let n = s.len();
    let adjp = |i: usize| s[i + 1] == s[i] + 1;
    let antip = |i: usize| s[i + 1] == s[i] - 1;
    let a = (0..n - 1).filter(|&i| adjp(i)).count() as i32;
    // deep blocks: maximal adjacency runs not starting at position 0
    let mut b = 0; let mut i = 0;
    while i + 1 < n {
        if adjp(i) { if i > 0 { b += 1; } while i + 1 < n && adjp(i) { i += 1; } }
        i += 1;
    }
    let in_block = |p: usize| (p > 0 && adjp(p - 1)) || (p + 1 < n && adjp(p));
    let in_clan = |p: usize| (p > 0 && antip(p - 1)) || (p + 1 < n && antip(p));
    let pos1 = s.iter().position(|&x| x.abs() == 1).unwrap();
    let o = ((s[0] == -1 && !in_block(0) && !in_clan(0)) || in_block(pos1)) as i32;
    let l = (s[n - 1] == n as i8) as i32;
    let ll = (n >= 2 && s[n - 1] == n as i8 && s[n - 2] == n as i8 - 1) as i32;
    3 * a - b + o + 3 * l + ll
}

pub fn v3(s: &[i8]) -> i32 {
    let neg: Vec<i8> = s.iter().map(|&x| -x).collect();
    part3(s) - part3(&neg)
}

/// ceil(3/4 (v(I) - v(C))) = ceil((v3(I) - v3(C)) / 4)
fn cibulka_lb(s: &[i8], vi3: i32) -> u32 { ((vi3 - v3(s)).max(0) as u32 + 3) / 4 }

fn main() {
    let dir = "D:/tools/sort_xplore_data";
    println!("# Item 6: Cibulka's potential, checked on every stack and flip\n");
    println!("| n | v(I) = n+2/3 | v(-I) = -(n+2/3) | max 3Δv over all flips | flips with 3Δv = 4 | bound > d (must be 0) | bound = d | bound > bp | bound > static h | static h > bound |");
    println!("|---:|---|---|---:|---:|---:|---:|---:|---:|---:|");
    for n in 2..=9usize {
        let t = Table::load_or_build(n, dir, 16);
        let ts = if n >= 3 { Some(Table::load_or_build(n - 1, dir, 16)) } else { None };
        let vi3 = v3(&goal(n));
        let vmi3 = v3(&minus_identity(n));
        let total = num_states(n);
        let threads = 12;
        let maxd = AtomicU64::new(0); let at4 = AtomicU64::new(0); let over = AtomicU64::new(0);
        let eq = AtomicU64::new(0); let gbp = AtomicU64::new(0); let gst = AtomicU64::new(0); let lst = AtomicU64::new(0);
        std::thread::scope(|sc| {
            for th in 0..threads {
                let (t, ts) = (&t, &ts);
                let (maxd, at4, over, eq, gbp, gst, lst) = (&maxd, &at4, &over, &eq, &gbp, &gst, &lst);
                sc.spawn(move || {
                    let (mut m, mut c4, mut ov, mut e, mut g1, mut g2, mut l2) = (i64::MIN, 0, 0, 0, 0, 0, 0);
                    let mut idx = th;
                    while idx < total {
                        let s = unrank(n, idx);
                        let v = v3(&s);
                        for k in 1..=n {
                            let dv = (v3(&flip(&s, k)) - v) as i64;
                            if dv > m { m = dv; }
                            if dv == 4 { c4 += 1; }
                        }
                        let lb = cibulka_lb(&s, vi3);
                        let d = t.dist[idx] as u32;
                        if lb > d { ov += 1; }
                        if lb == d { e += 1; }
                        if lb > breakpoints(&s) { g1 += 1; }
                        let h = static_lb(&s, ts.as_ref(), ts.is_some());
                        if lb > h { g2 += 1; }
                        if h > lb { l2 += 1; }
                        idx += threads;
                    }
                    if m != i64::MIN { maxd.fetch_max((m + 100) as u64, Relaxed); }
                    at4.fetch_add(c4, Relaxed); over.fetch_add(ov, Relaxed); eq.fetch_add(e, Relaxed);
                    gbp.fetch_add(g1, Relaxed); gst.fetch_add(g2, Relaxed); lst.fetch_add(l2, Relaxed);
                });
            }
        });
        println!("| {n} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
                 vi3 == 3 * n as i32 + 2, vmi3 == -(3 * n as i32 + 2), maxd.load(Relaxed) as i64 - 100,
                 at4.load(Relaxed), over.load(Relaxed), eq.load(Relaxed), gbp.load(Relaxed), gst.load(Relaxed), lst.load(Relaxed));
        println!("<!-- n={n}: bound at -I = {} vs d(-I) = {} -->", cibulka_lb(&minus_identity(n), vi3), t.d(&minus_identity(n)));
    }
}
