use fnv::FnvHasher;
use std::collections::HashMap;

use crate::math::{Real, Vector, DIM};

use std::hash::BuildHasher;

#[derive(Copy, Clone, Debug)]
pub struct DeterministicState;

impl BuildHasher for DeterministicState {
    type Hasher = FnvHasher;

    fn build_hasher(&self) -> FnvHasher {
        FnvHasher::with_key(1820)
    }
}

/// A grid based on spacial hashing.
#[derive(Debug, Clone)]
pub struct HGrid<T> {
    cells: HashMap<Vector<i64>, Vec<T>, DeterministicState>,
    cell_width: Real,
    inv_cell_width: Real,
}

impl<T: PartialEq> PartialEq for HGrid<T> {
    fn eq(&self, other: &Self) -> bool {
        self.cell_width == other.cell_width && self.cells == other.cells
    }
}

impl<T> HGrid<T> {
    /// Initialize a grid where each cell has the width `cell_width`.
    pub fn new(cell_width: Real) -> Self {
        Self {
            cells: HashMap::with_hasher(DeterministicState),
            cell_width,
            inv_cell_width: (1.0 as Real) / cell_width,
        }
    }

    /// The width of a cell of this spacial grid.
    #[inline]
    pub fn cell_width(&self) -> Real {
        self.cell_width
    }

    /// Computes `scaled.floor() as i64` via IEEE-754 magic-`2^52` rounding on the
    /// fast path (`|scaled| < 2^50`) with an exact fallback outside that range.
    ///
    /// Derivation:
    /// - `MAGIC = 1.5 * 2^52 = 6755399441055744.0` (`0x4338_0000_0000_0000`) has unit
    ///   spacing `1.0` in IEEE-754 `binary64`.
    /// - For any finite `|s| < 2^50`, `shifted = s + MAGIC` stays strictly inside
    ///   `[1.25 * 2^52, 1.75 * 2^52]`, so exponent `0x433` never transitions, the low
    ///   52 bits hold `2^51 + round_even(s)` with zero overflow, and
    ///   `rf = shifted - MAGIC` recovers `round_even(s)` exactly (Sterbenz).
    /// - Subtracting `1` when `s < rf` yields exact `floor(s) as i64` for every finite
    ///   value in `(-2^50, 2^50)` (including `-0.0` and subnormals).
    /// - Outside `|s| < 2^50` (including `±inf` and `NaN`), `s.floor() as i64` handles
    ///   the full IEEE-754 domain with Rust's saturating float-to-int semantics.
    #[inline]
    fn floor_to_i64(scaled: f64) -> i64 {
        const FAST_BOUND: f64 = 1_125_899_906_842_624.0; // 2^50
        const MAGIC: f64 = 6_755_399_441_055_744.0; // 1.5 * 2^52
        const MAGIC_BITS: i64 = 0x4338_0000_0000_0000_u64 as i64;

        if scaled.abs() < FAST_BOUND {
            let shifted = scaled + MAGIC;
            let rounded = (shifted.to_bits() as i64).wrapping_sub(MAGIC_BITS);
            let rounded_f = shifted - MAGIC;
            rounded - i64::from(scaled < rounded_f)
        } else {
            scaled.floor() as i64
        }
    }

    /// Computes `scaled.ceil() as i64` using the symmetric magic-`2^52` fast path.
    #[inline]
    fn ceil_to_i64(scaled: f64) -> i64 {
        const FAST_BOUND: f64 = 1_125_899_906_842_624.0; // 2^50
        const MAGIC: f64 = 6_755_399_441_055_744.0; // 1.5 * 2^52
        const MAGIC_BITS: i64 = 0x4338_0000_0000_0000_u64 as i64;

        if scaled.abs() < FAST_BOUND {
            let shifted = scaled + MAGIC;
            let rounded = (shifted.to_bits() as i64).wrapping_sub(MAGIC_BITS);
            let rounded_f = shifted - MAGIC;
            rounded + i64::from(scaled > rounded_f)
        } else {
            scaled.ceil() as i64
        }
    }

    #[inline]
    #[cfg(feature = "f32")]
    fn real_to_f64(value: Real) -> f64 {
        f64::from(value)
    }

    #[inline]
    #[cfg(feature = "f64")]
    fn real_to_f64(value: Real) -> f64 {
        value
    }

    #[inline]
    fn quantify(value: Real, inv_cell_width: Real) -> i64 {
        Self::floor_to_i64(Self::real_to_f64(value * inv_cell_width))
    }

    #[inline]
    fn quantify_ceil(value: Real, cell_width: Real) -> i64 {
        // Keep exact division for `quantify_ceil` so integer-multiple radii
        // (e.g., `3 * 0.29_f32` or `7 * 0.1_f64`) do not overshoot by 1 cell
        // when `(k * cell_width) * (1 / cell_width) > k`.
        Self::ceil_to_i64(Self::real_to_f64(value / cell_width))
    }

    /// Computes the logical grid cell containing `point`.
    #[inline]
    pub fn key(&self, point: &Vector<Real>) -> Vector<i64> {
        Vector::from(point.map(|e| Self::quantify(e, self.inv_cell_width)))
    }

    /// Removes all elements from this grid.
    pub fn clear(&mut self) {
        self.cells.clear();
    }

    /// Inserts the given `element` into the cell containing the given `point`.
    #[inline]
    pub fn insert(&mut self, point: &Vector<Real>, element: T) {
        let key = self.key(point);
        self.cells.entry(key).or_default().push(element)
    }

    /// Returns the element attached to the cell containing the given `point`.
    ///
    /// Returns `None` if the cell is empty.
    pub fn cell_containing_point(&self, point: &Vector<Real>) -> Option<&Vec<T>> {
        let key = self.key(point);
        self.cells.get(&key)
    }

    /// An iterator through all the non-empty cells of this grid.
    ///
    /// The returned tuple include the cell indentifier, and the elements attached to this cell.
    pub fn cells(&self) -> impl Iterator<Item = (&Vector<i64>, &Vec<T>)> {
        self.cells.iter()
    }

    /// The underlying hash map of this spacial grid.
    pub fn inner_table(&self) -> &HashMap<Vector<i64>, Vec<T>, DeterministicState> {
        &self.cells
    }

    /// Get the content of the logical cell identified by `key`.
    pub fn cell(&self, key: &Vector<i64>) -> Option<&Vec<T>> {
        self.cells.get(key)
    }

    /// An iterator through all the neighbors of the given cell.
    ///
    /// The given cell itself will be yielded by this iterator too.
    pub fn neighbor_cells(
        &self,
        cell: &Vector<i64>,
        radius: Real,
    ) -> impl Iterator<Item = (Vector<i64>, &Vec<T>)> {
        let cells = &self.cells;
        let quantified_radius = Self::quantify_ceil(radius, self.cell_width);

        CellRangeIterator::with_center(*cell, quantified_radius)
            .filter_map(move |cell| cells.get(&cell).map(|c| (cell, c)))
    }

    //    pub fn elements_close_to_point<'a>(
    //        &'a self,
    //        point: &Vector<Real>,
    //        radius: Real,
    //    ) -> impl Iterator<Item = &T>
    //    {
    //        let key = self.key(point, self.cell_width);
    //        // FIXME: we could sometimes avoid the `+ 1` by taking into account the point location on the cell.
    //        let quantified_radius = Self::quantify(radius, self.cell_width) + 1;
    //        let cells = &self.cells;
    //
    //        CellRangeIterator::with_center(key, quantified_radius)
    //            .flat_map(move |cell| cells.get(&cell).into_iter())
    //            .flat_map(|cells| cells.iter())
    //    }

    /// An iterator through all the cells intersecting the given AABB.
    pub fn cells_intersecting_aabb(
        &self,
        mins: &Vector<Real>,
        maxs: &Vector<Real>,
    ) -> impl Iterator<Item = (Vector<i64>, &Vec<T>)> {
        let cells = &self.cells;
        let start = self.key(mins);
        let end = self.key(maxs);

        CellRangeIterator::new(start, end)
            .filter_map(move |cell| cells.get(&cell).map(|c| (cell, c)))
    }

    //    pub fn elements_containing_point(&self, point: &Vector<Real>) -> impl Iterator<Item = &T> {
    //        std::iter::empty()
    //    }
}

struct CellRangeIterator {
    start: Vector<i64>,
    end: Vector<i64>,
    curr: Vector<i64>,
    done: bool,
}

impl CellRangeIterator {
    fn new(start: Vector<i64>, end: Vector<i64>) -> Self {
        Self {
            start,
            end,
            curr: start,
            done: false,
        }
    }

    fn with_center(center: Vector<i64>, radius: i64) -> Self {
        let start = center - Vector::repeat(radius);
        Self {
            start,
            end: center + Vector::repeat(radius),
            curr: start,
            done: false,
        }
    }
}

impl Iterator for CellRangeIterator {
    type Item = Vector<i64>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }

        if self.curr == self.end {
            self.done = true;
            Some(self.curr)
        } else {
            let result = self.curr;

            for i in 0..DIM {
                self.curr[i] += 1;

                if self.curr[i] > self.end[i] {
                    self.curr[i] = self.start[i];
                } else {
                    break;
                }
            }

            Some(result)
        }
    }
}

#[cfg(test)]
mod test {
    use super::HGrid;
    use crate::math::{Real, Vector};

    #[test]
    #[cfg(feature = "dim2")]
    fn grid_neighbor_iterator() {
        use super::CellRangeIterator;

        let expected = [
            Vector::new(-1, 0),
            Vector::new(0, 0),
            Vector::new(1, 0),
            Vector::new(2, 0),
            Vector::new(3, 0),
            Vector::new(-1, 1),
            Vector::new(0, 1),
            Vector::new(1, 1),
            Vector::new(2, 1),
            Vector::new(3, 1),
            Vector::new(-1, 2),
            Vector::new(0, 2),
            Vector::new(1, 2),
            Vector::new(2, 2),
            Vector::new(3, 2),
            Vector::new(-1, 3),
            Vector::new(0, 3),
            Vector::new(1, 3),
            Vector::new(2, 3),
            Vector::new(3, 3),
        ];

        let iter = CellRangeIterator::with_center(Vector::new(1, 2), 2);

        assert!(iter.zip(expected.iter()).all(|(a, b)| a == *b))
    }

    #[test]
    fn floor_and_ceil_to_i64_match_std_across_boundaries() {
        let fast_bound = 1_125_899_906_842_624.0_f64; // 2^50
        let cases: &[f64] = &[
            0.0,
            -0.0,
            f64::from_bits(1),
            -f64::from_bits(1),
            f64::MIN_POSITIVE,
            -f64::MIN_POSITIVE,
            1e-12,
            -1e-12,
            0.499_999_999_999_999_94,
            -0.499_999_999_999_999_94,
            0.5,
            -0.5,
            0.500_000_000_000_000_1,
            -0.500_000_000_000_000_1,
            1.0,
            -1.0,
            1.5,
            -1.5,
            2.5,
            -2.5,
            42.999_999,
            -42.000_001,
            fast_bound - 1.0,
            fast_bound - 0.75,
            fast_bound - 0.5,
            fast_bound - 0.25,
            -(fast_bound - 1.0),
            -(fast_bound - 0.75),
            -(fast_bound - 0.5),
            -(fast_bound - 0.25),
            fast_bound,
            -fast_bound,
            fast_bound + 0.5,
            -(fast_bound + 0.5),
            4_503_599_627_370_496.0,  // 2^52
            -4_503_599_627_370_496.0, // -2^52
            9_007_199_254_740_992.0,  // 2^53
            -9_007_199_254_740_992.0,
            9_223_372_036_854_775_808.0, // 2^63
            -9_223_372_036_854_775_808.0,
            1e30,
            -1e30,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NAN,
        ];

        for &x in cases {
            assert_eq!(
                HGrid::<()>::floor_to_i64(x),
                x.floor() as i64,
                "floor mismatch for {x:?} ({:#018x})",
                x.to_bits()
            );
            assert_eq!(
                HGrid::<()>::ceil_to_i64(x),
                x.ceil() as i64,
                "ceil mismatch for {x:?} ({:#018x})",
                x.to_bits()
            );
        }
    }

    #[test]
    fn key_matches_division_for_power_of_two_and_negative_coords() {
        for &cw in &[
            0.0625 as Real,
            0.125 as Real,
            0.25 as Real,
            0.5 as Real,
            2.0 as Real,
        ] {
            let grid = HGrid::<usize>::new(cw);
            assert_eq!(grid.cell_width(), cw);

            for step in -200i64..=200 {
                let v = (step as Real) * (cw * (0.25 as Real));
                for &eps in &[0.0 as Real, -1e-6 as Real, 1e-6 as Real] {
                    let coord = v + eps;
                    let pt = Vector::repeat(coord);
                    let expected = (coord / cw).floor() as i64;
                    assert_eq!(
                        grid.key(&pt),
                        Vector::repeat(expected),
                        "key mismatch for cw={cw} coord={coord}"
                    );
                }
            }
        }
    }

    #[test]
    fn insert_lookup_and_neighbor_cells_exact_radius() {
        // Verify integer-multiple radii where `(k * cw) * (1 / cw) > k` in IEEE-754
        // (k = 3, cw = 0.29 in f32; k = 7, cw = 0.1 in f64) do not overshoot by 1 cell.
        for &(cw, k) in &[(0.29 as Real, 3i64), (0.1 as Real, 7i64)] {
            let mut grid = HGrid::new(cw);
            let origin = Vector::zeros();
            let center_key = grid.key(&origin);
            assert_eq!(center_key, Vector::zeros());

            grid.insert(&origin, 0usize);
            // Place a point (k + 1) cells away along axis 0: strictly outside radius == k * cw.
            let mut far = Vector::zeros();
            far[0] = cw * ((k as Real) + (1.5 as Real));
            grid.insert(&far, 1usize);
            // Place a point in the adjacent negative cell: inside radius == k * cw.
            let mut near_neg = Vector::zeros();
            near_neg[0] = -(cw * (0.5 as Real));
            grid.insert(&near_neg, 2usize);

            assert_eq!(grid.cell_containing_point(&origin), Some(&vec![0usize]));
            assert_eq!(grid.cell_containing_point(&near_neg), Some(&vec![2usize]));

            let mut found: Vec<usize> = grid
                .neighbor_cells(&center_key, (k as Real) * cw)
                .flat_map(|(_, entries)| entries.iter().copied())
                .collect();
            found.sort_unstable();
            assert_eq!(found, vec![0usize, 2usize]);
        }

        // Verify PartialEq treats +0.0 and -0.0 cell_width identically to upstream.
        assert_eq!(
            HGrid::<usize>::new(0.0 as Real),
            HGrid::<usize>::new(-0.0 as Real)
        );
    }
}
