//! Split-view row pairing so added and removed blocks stay aligned with filler rows.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SplitPair {
    pub left: Option<usize>,
    pub right: Option<usize>,
}

/// Pair a hunk's lines. `origins[i]` is `+`, `-`, or a context marker.
pub fn pair_split(origins: &[&str]) -> Vec<SplitPair> {
    let mut rows = Vec::new();
    let mut i = 0;
    while i < origins.len() {
        if matches!(origins[i], "+" | "-") {
            let left = i;
            while i < origins.len() && origins[i] == "-" {
                i += 1;
            }
            let right = i;
            while i < origins.len() && origins[i] == "+" {
                i += 1;
            }
            for j in 0..(right - left).max(i - right) {
                rows.push(SplitPair {
                    left: (left + j < right).then_some(left + j),
                    right: (right + j < i).then_some(right + j),
                });
            }
        } else {
            rows.push(SplitPair { left: Some(i), right: Some(i) });
            i += 1;
        }
    }
    rows
}

#[cfg(test)]
pub fn filler_count(pairs: &[SplitPair]) -> usize {
    pairs.iter().map(|p| p.left.is_none() as usize + p.right.is_none() as usize).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uneven_change_blocks_insert_fillers_so_sides_stay_aligned() {
        let origins: Vec<&str> = std::iter::repeat("-").take(10).chain(["+", "+"]).collect();
        let pairs = pair_split(&origins);
        assert_eq!(pairs.len(), 10);
        assert_eq!(pairs[0], SplitPair { left: Some(0), right: Some(10) });
        assert_eq!(pairs[1], SplitPair { left: Some(1), right: Some(11) });
        for (i, pair) in pairs.iter().enumerate().skip(2) {
            assert_eq!(*pair, SplitPair { left: Some(i), right: None });
        }
        assert_eq!(filler_count(&pairs), 8);
        assert_eq!(pairs.iter().filter(|p| p.left.is_some()).count(), 10);
        assert_eq!(pairs.iter().filter(|p| p.right.is_some()).count(), 2);
    }
}
