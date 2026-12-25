//! Where the cursor goes when its node does ([`super::lost`]): the nearest node above it that
//! is still shown, however the tree reads its rows again.
use super::TreeState;
use super::tests_one::Lists;
use crate::list::{RowKey, ScrollTo};

/// The nodes on the way to the cursor, each the only one unfolded among its siblings: a root, a
/// child of it, a node below that and the cursor's own.
const WAY: [RowKey; 4] = [2, 2_000_001, 20, 200];

/// A way of reading the rows again.
type Read = fn(&TreeState, &Lists);

/// The whole tree in place, the whole tree at its next build, and a part of it.
const ALL: Read = |state, lists| assert!(state.replace_children(None, lists));
const LATER: Read = |state, lists| {
    state.reload();
    state.build(lists);
};
const ROOT: Read = |state, lists| assert!(state.replace_children(Some(WAY[0]), lists));
const CHILD: Read = |state, lists| assert!(state.replace_children(Some(WAY[1]), lists));

/// Three roots of three children each, the way of [`WAY`] unfolded with a sibling on each side
/// of every node of it, and the cursor on its end.
fn deep() -> (TreeState, Lists) {
    let (state, lists) = (TreeState::new(20.0), Lists::new(3, 3));
    lists.edit(Some(WAY[1]), |listed| *listed = vec![19, WAY[2], 21]);
    lists.edit(Some(WAY[2]), |listed| *listed = vec![199, WAY[3], 201]);
    state.mark_expanded(WAY[..3].iter().copied());
    state.build(&lists);
    let at = state.index_of(WAY[3]).expect("shown");
    state.list().select(at, WAY[3]);
    (state, lists)
}

/// [`now`], after the nodes `gone` left the host's lists and the tree read its rows again.
fn after(gone: &[RowKey], read: Read) -> (Option<RowKey>, Option<RowKey>) {
    let (state, lists) = deep();
    for parent in [None, Some(WAY[0]), Some(WAY[1]), Some(WAY[2])] {
        lists.edit(parent, |listed| listed.retain(|key| !gone.contains(key)));
    }
    read(&state, &lists);
    now(&state)
}

/// Where the cursor is, the only selected row, and what the host is still to hear of it. A root,
/// which has no node above it, took the cursor for its place alone: it is not selected.
fn now(state: &TreeState) -> (Option<RowKey>, Option<RowKey>) {
    let (key, index) = state.list().cursor().expect("a cursor");
    let by_place = key == 3;
    assert_eq!(state.list().0.borrow().left, by_place);
    let selected: &[RowKey] = if by_place { &[] } else { &[key] };
    assert_eq!(state.list().selected(), selected);
    if key != WAY[3] {
        assert_eq!(state.index_of(key), Some(index), "a cursor that moved");
    }
    let told = state.take_moved();
    assert!(told.is_none_or(|told| told == (key, index)));
    (Some(key), told.map(|(key, _)| key))
}

#[test]
fn the_cursor_goes_to_the_nearest_node_above_that_stays() {
    // One node more of the way goes each time, from its end.
    for (left, gone) in [(3, &WAY[3..]), (2, &WAY[2..]), (1, &WAY[1..])] {
        let near = Some(WAY[left - 1]);
        assert_eq!(after(gone, ALL), (near, near), "{gone:?} gone");
        assert_eq!(
            after(gone, LATER),
            (near, None),
            "{gone:?} gone, read later"
        );
        assert_eq!(
            after(gone, ROOT),
            (near, near),
            "{gone:?} gone, the root alone"
        );
    }
    // A node that is not shown any more takes no cursor, though the host still has it.
    let gone = [WAY[1], WAY[3]];
    assert_eq!(after(&gone, ALL).0, Some(WAY[0]));
}

/// What a tree that is read later does beside the cursor: nobody asked for it.
#[test]
fn a_tree_read_later_selects_nothing_new_and_keeps_the_scroll_asked_for() {
    let scroll = |state: &TreeState| state.list().0.borrow().pending;
    let read = |asked: fn(&TreeState)| {
        let (state, lists) = deep();
        asked(&state);
        lists.edit(Some(WAY[2]), |listed| listed.retain(|key| *key != WAY[3]));
        LATER(&state, &lists);
        assert_eq!(state.list().cursor().map(|(key, _)| key), Some(WAY[2]));
        state
    };
    // A scroll to the cursor's row (`deep` selected it) goes where the cursor went.
    let state = read(|_| ());
    let asked = scroll(&state).map(|scroll| (scroll.key, scroll.index));
    assert_eq!(
        asked,
        Some((Some(WAY[2]), state.index_of(WAY[2]).expect("shown")))
    );
    // One to another place stays, and none comes by itself.
    let state = read(|state| state.list().scroll_to(0, ScrollTo::Top));
    let asked = scroll(&state).map(|scroll| (scroll.key, scroll.index, scroll.to));
    assert_eq!(asked, Some((None, 0, ScrollTo::Top)));
    let state = read(|state| state.list().0.borrow_mut().pending = None);
    assert!(scroll(&state).is_none());
    // A selection that was cleared stays empty.
    let state = read(|state| state.list().clear_selection());
    assert!(state.list().selected().is_empty());
}

#[test]
fn the_node_read_again_takes_the_cursor_when_none_nearer_stays() {
    assert_eq!(after(&WAY[2..], CHILD).0, Some(WAY[1]));
    // Its own node and the one above it, among others that stay.
    assert_eq!(after(&[19, WAY[2], 199], CHILD).0, Some(WAY[1]));
}

#[test]
fn a_cursor_is_known_by_its_node_after_an_earlier_change_in_the_same_frame() {
    let (state, lists) = deep();
    // Root 1 goes, so every row moves up before the list has heard of it.
    lists.edit(None, |listed| listed.retain(|key| *key != 1));
    assert!(state.remove_child(None, 1, &lists));
    lists.edit(Some(WAY[2]), |listed| listed.retain(|key| *key != WAY[3]));
    assert!(state.replace_children(Some(WAY[0]), &lists));
    assert_eq!(now(&state), (Some(WAY[2]), Some(WAY[2])));
}

#[test]
fn a_cursor_with_no_node_above_keeps_its_place_at_the_top_level() {
    // Rows before: root 1, root 2, its first child, the second, 19, 20, 199, 200 (the cursor),
    // 201, 21, the third child, root 3. With root 2 gone two are left: the last one takes it.
    assert_eq!(after(&WAY[..1], ALL), (Some(3), Some(3)));
    assert_eq!(after(&WAY[..1], LATER), (Some(3), None));
}

#[test]
fn a_cursor_whose_node_stays_does_not_move() {
    assert_eq!(after(&[199, 19, 1], ALL), (Some(WAY[3]), None));
    assert_eq!(after(&[199, 19, 1], LATER), (Some(WAY[3]), None));
}
