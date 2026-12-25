//! Where a tree's cursor goes when a change of the rows takes its node away.
use std::ops::Range;

use super::entry::Entry;
use crate::list::RowKey;
use crate::list::row_keys::KeySet;

/// The shown row that takes a cursor whose own went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Heir {
    /// The row of a node above it, which becomes the chosen one.
    Above(usize),
    /// The row that has its index now, which may be past the last one: nobody chose it.
    AtItsPlace(usize),
}

/// The shown row that takes a cursor on `key`, at `was` when the list last knew, once the rows
/// `went` of `shown` give their place to `come`: the nearest node above it that is among `come`,
/// else the one that `went` hang from. At the top level nothing is above them: then the row that
/// has its index. None when the cursor is not on a row that goes.
///
/// It reads the rows in memory, and of the host nothing.
pub(super) fn heir(
    (key, was): (RowKey, usize),
    shown: &[Entry],
    went: Range<usize>,
    come: &[Entry],
) -> Option<Heir> {
    let on = |index: &usize| shown.get(*index).is_some_and(|row| row.key == key);
    let held = Some(was).filter(|was| went.contains(was)).filter(on);
    let at = held.or_else(|| went.clone().find(on))?;
    if come.iter().any(|row| row.key == key) {
        return None;
    }
    let above = above(&shown[went.start..=at]);
    let keys: KeySet = above.iter().copied().collect();
    let near = |row: &Entry| above.iter().position(|key| *key == row.key);
    let kept = come.iter().enumerate();
    let kept = kept.filter(|(_, row)| keys.contains(&row.key));
    let nearest = kept.min_by_key(|(_, row)| near(row));
    let place = nearest.map(|(place, _)| went.start + place);
    let place = place.or_else(|| went.start.checked_sub(1));
    Some(place.map_or(Heir::AtItsPlace(at), Heir::Above))
}

/// The nodes above the last of `rows`, the nearest first.
fn above(rows: &[Entry]) -> Vec<RowKey> {
    let mut above = Vec::new();
    let mut depth = rows.last().map_or(0, |row| row.depth);
    for row in rows.iter().rev() {
        if row.depth < depth {
            depth = row.depth;
            above.push(row.key);
        }
    }
    above
}
