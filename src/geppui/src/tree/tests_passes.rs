//! The passes over the shown rows that find a row again wherever it went, alone or with others.
use super::TreeState;
use super::tests_one::{Lists, rows};
use crate::list::RowKey;

/// A key no node has.
const NONE: RowKey = 1 << 41;

/// Five unfolded roots of four children each, changed twice since a list last read its rows:
/// the last change alone does not say where a row went.
fn changed_twice() -> TreeState {
    let lists = Lists::new(5, 4);
    let state = TreeState::new(20.0);
    state.mark_expanded(1..=5);
    state.build(&lists);
    lists.edit(Some(2), |listed| listed.truncate(1));
    assert!(state.replace_children(Some(2), &lists));
    lists.edit(Some(4), |listed| listed.insert(1, 9_000_000));
    assert!(state.insert_child(Some(4), 1, &lists));
    assert_eq!(state.shown(), 5 * 5 - 3 + 1);
    state
}

#[test]
fn a_row_is_found_again_wherever_it_was() {
    let state = changed_twice();
    // From every row of either tree, and from past the end.
    for was in 0..state.shown() + 5 {
        for (index, row) in rows(&state).iter().enumerate() {
            assert_eq!(state.locate(row.0, was), Some(index), "from {was}");
        }
        assert_eq!(state.locate(NONE, was), None, "from {was}");
    }
}

#[test]
fn several_rows_are_found_together_as_each_alone() {
    let state = changed_twice();
    let shown = rows(&state);
    // Every row, from the last to the first, between two that went; each from its own place,
    // one near it or one past the end.
    for off in [0, 1, 3, state.shown()] {
        let kept = (0..shown.len()).rev().map(|i| (shown[i].0, i + off));
        let asked: Vec<(RowKey, usize)> = std::iter::once((NONE, 5))
            .chain(kept)
            .chain([(NONE + 1, 6)])
            .collect();
        let alone: Vec<Option<usize>> = asked
            .iter()
            .map(|(key, was)| state.locate(*key, *was))
            .collect();
        assert_eq!(alone.iter().flatten().count(), shown.len());
        assert_eq!(state.locate_all(&asked), alone, "{off} rows off");
    }
    assert!(state.locate_all(&[]).is_empty());
}
