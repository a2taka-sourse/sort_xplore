//! Strategy item 4: distance increase when two pancakes are inserted.
//! For every stack S of size n and every way to insert two new pancakes (values, positions,
//! signs), Delta = d(S') - d(S) >= 0 (deletion bound). Tabulate Delta by simple features.
//! Mode "full n": all S of size n (n <= 6). Mode "sample n k": k random S of size n (n = 7).
use sort_xplore::bp::*;
use std::collections::BTreeMap;

struct Lcg(u64);
impl Lcg {
    fn next(&mut self, b: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % b
    }
}

/// Key: (values consecutive, positions adjacent, breakpoint increase, pair is a sorted adjacency
/// (a, a+1) in place, d(S) == diameter(n)).
type Key = (bool, bool, i32, bool, bool);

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

fn scan(n: usize, idxs: &[usize], tn: &Table, tm: &Table, diam_n: u8) -> (BTreeMap<Key, [u64; 8]>, Vec<(Stack, Stack, u8)>) {
    let threads = 16;
    let chunk = (idxs.len() + threads - 1) / threads;
    let results: Vec<(BTreeMap<Key, [u64; 8]>, Vec<(Stack, Stack, u8)>)> = std::thread::scope(|sc| {
        let hs: Vec<_> = idxs.chunks(chunk.max(1)).map(|part| sc.spawn(move || {
            let mut map: BTreeMap<Key, [u64; 8]> = BTreeMap::new();
            let mut ex = Vec::new();
            let m = n + 2;
            for &idx in part {
                let s = unrank(n, idx);
                let ds = tn.dist[idx];
                let bps = breakpoints(&s) as i32;
                for a in 1..=m as i8 {
                    for b in (a + 1)..=m as i8 {
                        for pa in 0..m {
                            for pb in 0..m {
                                if pa == pb { continue; }
                                for sa in [-1i8, 1] {
                                    for sb in [-1i8, 1] {
                                        let t = insert2(&s, a, b, pa, pb, sa, sb);
                                        let dt = tm.d(&t);
                                        let delta = dt - ds;
                                        let in_place = pb == pa + 1 && sa == 1 && sb == 1 && b == a + 1;
                                        let key = (b == a + 1, pa.abs_diff(pb) == 1, breakpoints(&t) as i32 - bps, in_place, ds == diam_n);
                                        map.entry(key).or_insert([0; 8])[delta.min(7) as usize] += 1;
                                        if delta >= 4 && ex.len() < 20 { ex.push((s.clone(), t, delta)); }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            (map, ex)
        })).collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut map: BTreeMap<Key, [u64; 8]> = BTreeMap::new();
    let mut ex = Vec::new();
    for (m, e) in results {
        for (k, v) in m { let acc = map.entry(k).or_insert([0; 8]); for i in 0..8 { acc[i] += v[i]; } }
        ex.extend(e);
    }
    (map, ex)
}

fn report(n: usize, map: &BTreeMap<Key, [u64; 8]>) {
    let mut tot = [0u64; 8];
    for v in map.values() { for i in 0..8 { tot[i] += v[i]; } }
    let all: u64 = tot.iter().sum();
    println!("### n = {n} -> {}: Delta histogram (0..7+): {:?} (total {all})\n", n + 2, tot);
    println!("| consecutive values | adjacent positions | bp increase | sorted pair in place | S hardest | count | P(Delta>=3) | Delta histogram |");
    println!("|---|---|---:|---|---|---:|---:|---|");
    for (k, v) in map {
        let c: u64 = v.iter().sum();
        let ge3: u64 = v[3..].iter().sum();
        if c == 0 { continue; }
        println!("| {} | {} | {} | {} | {} | {c} | {:.4} | {:?} |", k.0, k.1, k.2, k.3, k.4, ge3 as f64 / c as f64, v);
    }
    println!();
}

fn main() {
    let dir = "D:/tools/sort_xplore_data";
    let mode = std::env::args().nth(1).unwrap_or("full".into());
    let n: usize = std::env::args().nth(2).map(|s| s.parse().unwrap()).unwrap_or(6);
    let tn = Table::load_or_build(n, dir, 16);
    let tm = Table::load_or_build(n + 2, dir, 16);
    let diam = tn.diameter();
    let idxs: Vec<usize> = if mode == "full" {
        (0..num_states(n)).collect()
    } else {
        let k: usize = std::env::args().nth(3).map(|s| s.parse().unwrap()).unwrap_or(2000);
        let mut rng = Lcg(4);
        let mut v: Vec<usize> = (0..k).map(|_| rng.next(num_states(n))).collect();
        v.push(sort_xplore::bp::rank(&minus_identity(n)));
        v
    };
    let (map, ex) = scan(n, &idxs, &tn, &tm, diam);
    report(n, &map);
    println!("examples with Delta >= 4: {}", ex.len());
    for (s, t, d) in ex.iter().take(10) { println!("  {:?} -> {:?}  Delta={d}", s, t); }
}
