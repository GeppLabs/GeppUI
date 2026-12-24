//! Row keys looked up at once: a set and a map of them that answer at the cost of two
//! multiplications, and where several rows are now, in one pass over the keys. A tree asks its
//! unfolded nodes about every row that goes, up to hundreds of thousands in one change.
//!
//! The hash has no secret. Row keys are numbers the host gives its own rows, not text that
//! comes from outside, so nobody chooses them to fall together.
use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

use super::RowKey;

/// A set of row keys.
pub(crate) type KeySet = HashSet<RowKey, BuildHasherDefault<KeyHasher>>;

/// Values by row key.
pub(crate) type KeyMap<T> = HashMap<RowKey, T, BuildHasherDefault<KeyHasher>>;

/// The hash of one row key.
#[derive(Default)]
pub(crate) struct KeyHasher(u64);

/// 2^64 divided by the golden ratio, an odd number: numbers in a row, multiplied by it, spread
/// evenly.
const SPREAD: u64 = 0x9e37_79b9_7f4a_7c15;

/// `key` with every bit of it moving bits all over the result: a multiplication carries a bit
/// up, a fold brings the top down, twice. Each step can be undone, so two keys never give the
/// same number.
fn mix(key: u64) -> u64 {
    let once = key.wrapping_mul(SPREAD);
    let twice = (once ^ (once >> 32)).wrapping_mul(SPREAD);
    twice ^ (twice >> 32)
}

impl Hasher for KeyHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write_u64(&mut self, key: u64) {
        self.0 = mix(self.0 ^ key);
    }
    /// A row key never comes here: it writes itself as one number.
    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.write_u64(u64::from(*byte));
        }
    }
}

/// Where each of `rows` (a key and the index it had; no key twice) is now: where `at_once`
/// says, else where its key is among `keys`, those of every row in order; none for a row that
/// went. `keys` are read once, whatever the number of `rows`, and only until all are found.
pub(crate) fn find_rows(
    rows: &[(RowKey, usize)],
    at_once: impl Fn(RowKey, usize) -> Option<usize>,
    keys: impl Iterator<Item = RowKey>,
) -> Vec<Option<usize>> {
    let mut found: Vec<Option<usize>> = rows.iter().map(|(key, was)| at_once(*key, *was)).collect();
    // The rows still looked for, by key: their places in `rows`.
    let mut missing: KeyMap<usize> = rows
        .iter()
        .enumerate()
        .filter(|(place, _)| found[*place].is_none())
        .map(|(place, (key, _))| (*key, place))
        .collect();
    let mut keys = keys.enumerate();
    while !missing.is_empty()
        && let Some((index, key)) = keys.next()
    {
        if let Some(place) = missing.remove(&key) {
            found[place] = Some(index);
        }
    }
    found
}
