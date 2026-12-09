/// Rectangular classroom / single-block warehouse aisle grid.
///
/// Aisles are indexed `0..num_aisles`. Within each aisle, positions run from
/// `0` (bottom cross-aisle) to `aisle_len` (top cross-aisle).
/// Pick locations sit at integer coordinates `1..aisle_len` (or `0..=aisle_len`).
#[derive(Debug, Clone)]
pub struct WarehouseGrid {
    pub num_aisles: usize,
    pub aisle_len: usize,
    pub aisle_spacing: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Pick {
    pub aisle: usize,
    pub pos: usize,
}

impl WarehouseGrid {
    pub fn new(num_aisles: usize, aisle_len: usize, aisle_spacing: usize) -> Self {
        assert!(num_aisles >= 1, "num_aisles must be >= 1");
        assert!(aisle_len >= 1, "aisle_len must be >= 1");
        Self {
            num_aisles,
            aisle_len,
            aisle_spacing,
        }
    }

    /// Exact shortest-path distance on the rectangular aisle graph between two picks.
    pub fn dist(&self, a: Pick, b: Pick) -> usize {
        if a.aisle == b.aisle {
            a.pos.abs_diff(b.pos)
        } else {
            let horiz = a.aisle.abs_diff(b.aisle) * self.aisle_spacing;
            let via_bottom = a.pos + b.pos;
            let via_top = (self.aisle_len - a.pos) + (self.aisle_len - b.pos);
            horiz + via_bottom.min(via_top)
        }
    }

    /// Distance from depot at `(0, 0)` (bottom of aisle 0) to a pick.
    pub fn dist_from_depot(&self, p: Pick) -> usize {
        self.dist(Pick { aisle: 0, pos: 0 }, p)
    }

    /// Group picks by aisle, sorted in ascending position order within each aisle.
    pub fn group_by_aisle(&self, picks: &[Pick]) -> Vec<Vec<usize>> {
        let mut by_aisle = vec![Vec::new(); self.num_aisles];
        for &p in picks {
            assert!(p.aisle < self.num_aisles, "aisle out of range");
            assert!(p.pos <= self.aisle_len, "pos out of range");
            by_aisle[p.aisle].push(p.pos);
        }
        for v in &mut by_aisle {
            v.sort_unstable();
            v.dedup();
        }
        by_aisle
    }
}
