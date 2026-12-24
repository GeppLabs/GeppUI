//! The sets of row keys: keys numbered in any regular order spread over them, and several rows
//! found again in one pass.
use std::cell::Cell;
use std::collections::HashSet;
use std::hash::BuildHasher;

use gpui::{AnyElement, App, SharedString, Window};

use super::row_keys::{KeySet, find_rows};
use super::{ListRows, RowKey, RowState};

/// How many keys fall in the fullest of the `1 << bits` places that `place` gives.
fn fullest(hashes: &[u64], bits: u32, place: impl Fn(u64) -> u64) -> usize {
    let mut places = vec![0; 1 << bits];
    for hash in hashes {
        places[place(*hash) as usize] += 1;
    }
    places.into_iter().max().unwrap_or(0)
}

/// A way to number keys: its name, and the key of each number.
type Order = (&'static str, fn(RowKey) -> RowKey);

/// Keys as hosts number them. A set finds a key by the low bits of its hash, then by the top
/// seven, so neither may put many keys together.
#[test]
fn keys_in_any_regular_order_spread_over_the_set() {
    const KEYS: RowKey = 4096;
    const TOP: RowKey = 1 << 63;
    let orders: [Order; 11] = [
        ("in a row", |i| i),
        ("in a row, the top bit set", |i| TOP | i),
        ("a thousand apart", |i| i * 1_000),
        ("a million apart, the top bit set", |i| {
            TOP | (i * 1_000_000)
        }),
        ("2^12 apart", |i| i << 12),
        ("2^20 apart", |i| i << 20),
        ("2^32 apart", |i| i << 32),
        ("2^44 apart", |i| i << 44),
        ("2^51 apart", |i| i << 51),
        ("the same number in both halves", |i| (i << 32) | i),
        ("both halves 2^12 apart", |i| (i << 44) | (i << 12)),
    ];
    let set = KeySet::default();
    for (order, key) in orders {
        let hashes: Vec<u64> = (0..KEYS).map(|i| set.hasher().hash_one(key(i))).collect();
        let apart: HashSet<&u64> = hashes.iter().collect();
        assert_eq!(apart.len(), hashes.len(), "{order}: no two alike");
        // As many places as keys; then 128 places, for 32 keys each on average.
        let low = fullest(&hashes, 12, |hash| hash % KEYS);
        assert!(low <= 10, "{order}: {low} keys in one place");
        let top = fullest(&hashes, 7, |hash| hash >> 57);
        assert!(top <= 56, "{order}: {top} keys with the same top bits");
    }
}

/// Rows that answer only what every host must, and count the keys read.
struct Plain {
    keys: Vec<RowKey>,
    read: Cell<usize>,
}

impl ListRows for Plain {
    fn count(&self) -> usize {
        self.keys.len()
    }
    fn key(&self, index: usize) -> RowKey {
        self.read.set(self.read.get() + 1);
        self.keys[index]
    }
    fn name(&self, _: usize) -> SharedString {
        SharedString::default()
    }
    fn render(&self, _: &[RowState], _: &mut Window, _: &mut App) -> Vec<AnyElement> {
        Vec::new()
    }
}

#[test]
fn a_host_that_answers_only_for_its_keys_has_them_read_once() {
    // The rows 0 to 99, of which row 50 went.
    let rows = Plain {
        keys: (0..100).filter(|key| *key != 50).collect(),
        read: Cell::new(0),
    };
    // One in its place; one a place up, found by reading as far as it.
    assert_eq!(rows.indices_of(&[(60, 60), (3, 3)]), [Some(59), Some(3)]);
    assert_eq!(rows.read.replace(0), 2 + 60);
    // One went, one was the last: every key once, and none past the end.
    let asked = [(50, 50), (99, 99), (3, 3)];
    assert_eq!(rows.indices_of(&asked), [None, Some(98), Some(3)]);
    assert_eq!(rows.read.get(), 2 + 99);
}

#[test]
fn several_rows_are_found_in_one_pass_that_ends_with_the_last_of_them() {
    let read = Cell::new(0);
    // Rows of the keys 100 to 199, and what finding `rows` among them read.
    let find = |rows: &[(RowKey, usize)]| {
        read.set(0);
        let keys = (100..200).inspect(|_| read.set(read.get() + 1));
        let at_once = |key: RowKey, was: usize| (key == 100 + was as RowKey).then_some(was);
        let found = find_rows(rows, at_once, keys);
        (found, read.get())
    };
    // Where they were, in the order asked: nothing is read.
    assert_eq!(find(&[(150, 50), (103, 3)]), (vec![Some(50), Some(3)], 0));
    // Two moved: the keys are read up to the farther one, the 41st.
    let moved = [(150, 50), (140, 7), (103, 9)];
    assert_eq!(find(&moved), (vec![Some(50), Some(40), Some(3)], 41));
    // One went: every key once, whatever the number of rows.
    let went = [(7, 7), (140, 7), (103, 9)];
    assert_eq!(find(&went), (vec![None, Some(40), Some(3)], 100));
    assert_eq!(find(&[]), (vec![], 0));
}
