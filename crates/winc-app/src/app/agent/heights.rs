//! Incremental prefix-sum index for variable-height Agent transcript cards.

use std::collections::VecDeque;

/// Fenwick-tree index of card display heights supporting `O(log N)` prefix queries.
#[derive(Default)]
pub(crate) struct HeightIndex {
    values: VecDeque<f32>,
    tree: Vec<f64>,
    total: f64,
    dirty: bool,
}

impl HeightIndex {
    /// Removes all recorded card heights.
    pub(crate) fn clear(&mut self) {
        self.values.clear();
        self.tree.clear();
        self.total = 0.0;
        self.dirty = false;
    }

    /// Appends one card height to the end of the transcript.
    pub(crate) fn push_back(&mut self, height: f32) {
        let height = height.max(0.0);
        self.values.push_back(height);
        if self.dirty {
            return;
        }
        if self.tree.is_empty() {
            self.tree.push(0.0);
        }
        let val = f64::from(height);
        let one_based = self.values.len();
        let target = one_based - (one_based & one_based.wrapping_neg());
        let mut node_sum = val;
        let mut j = one_based - 1;
        while j > target {
            node_sum += self.tree[j];
            j -= j & j.wrapping_neg();
        }
        self.tree.push(node_sum);
        self.total += val;
    }

    /// Prepends one card height to the front of the transcript (amortized rebuild).
    pub(crate) fn push_front(&mut self, height: f32) {
        self.values.push_front(height.max(0.0));
        self.dirty = true;
    }

    /// Removes the oldest card height from the front of the transcript (amortized rebuild).
    pub(crate) fn pop_front(&mut self) {
        if self.values.pop_front().is_some() {
            self.dirty = true;
        }
    }

    /// Updates a card's recorded height when it changes meaningfully.
    pub(crate) fn set(&mut self, index: usize, height: f32) {
        let height = height.max(0.0);
        let Some(slot) = self.values.get_mut(index) else {
            return;
        };
        if (*slot - height).abs() <= 1e-4 {
            return;
        }
        let delta = f64::from(height) - f64::from(*slot);
        *slot = height;
        if !self.dirty {
            self.total += delta;
            self.add_tree(index, delta);
        }
    }

    /// Returns the sum of display heights for cards `[0..count)`.
    pub(crate) fn prefix_sum(&mut self, count: usize) -> f32 {
        self.ensure_built();
        let mut i = count.min(self.values.len());
        let mut sum = 0.0f64;
        while i > 0 {
            sum += self.tree[i];
            i -= i & i.wrapping_neg();
        }
        sum.max(0.0) as f32
    }

    /// Returns the sum of display heights for all cards.
    pub(crate) fn total(&mut self) -> f32 {
        self.ensure_built();
        self.total.max(0.0) as f32
    }

    /// Returns the sum of display heights for cards `[start..len)`.
    pub(crate) fn suffix_sum(&mut self, start: usize) -> f32 {
        let total = f64::from(self.total());
        let prefix = f64::from(self.prefix_sum(start));
        (total - prefix).max(0.0) as f32
    }

    fn add_tree(&mut self, index: usize, delta: f64) {
        let mut i = index + 1;
        while i < self.tree.len() {
            self.tree[i] += delta;
            i += i & i.wrapping_neg();
        }
    }

    fn ensure_built(&mut self) {
        if !self.dirty {
            return;
        }
        self.tree.clear();
        self.tree.resize(self.values.len() + 1, 0.0);
        let mut total = 0.0f64;
        for (idx, &val) in self.values.iter().enumerate() {
            let val = f64::from(val.max(0.0));
            total += val;
            let one_based = idx + 1;
            self.tree[one_based] += val;
            let parent = one_based + (one_based & one_based.wrapping_neg());
            if parent < self.tree.len() {
                let cur = self.tree[one_based];
                self.tree[parent] += cur;
            }
        }
        self.total = total;
        self.dirty = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_matches_naive(index: &mut HeightIndex, expected: &VecDeque<f32>) {
        let naive_total: f32 = expected.iter().sum();
        assert!((index.total() - naive_total).abs() < 1e-2);
        let step = (expected.len() / 25).max(1);
        for k in (0..=expected.len()).step_by(step) {
            let naive_prefix: f32 = expected.iter().take(k).sum();
            let naive_suffix: f32 = expected.iter().skip(k).sum();
            assert!((index.prefix_sum(k) - naive_prefix).abs() < 1e-2);
            assert!((index.suffix_sum(k) - naive_suffix).abs() < 1e-2);
        }
    }

    #[test]
    fn fenwick_height_index_tracks_push_pop_prepend_and_updates() {
        let mut index = HeightIndex::default();
        let mut expected = VecDeque::new();

        for i in 0..2_500usize {
            let h = 24.0 + (i % 97) as f32 * 1.5;
            index.push_back(h);
            expected.push_back(h);
        }
        assert_matches_naive(&mut index, &expected);

        for i in (0..expected.len()).step_by(17) {
            let h = 10.0 + (i % 43) as f32 * 3.25;
            index.set(i, h);
            expected[i] = h;
        }
        assert_matches_naive(&mut index, &expected);

        for i in 0..120 {
            let h = 50.0 + i as f32;
            index.push_front(h);
            expected.push_front(h);
        }
        for _ in 0..75 {
            index.pop_front();
            expected.pop_front();
        }
        // Mutate and append while dirty, then query.
        index.set(10, 999.5);
        expected[10] = 999.5;
        index.push_back(77.25);
        expected.push_back(77.25);
        assert_matches_naive(&mut index, &expected);

        index.clear();
        expected.clear();
        assert_matches_naive(&mut index, &expected);
    }
}
