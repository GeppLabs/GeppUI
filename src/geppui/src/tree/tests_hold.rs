//! What keeps a tree's view still when its nodes change by themselves: the next row in view that is
//! still shown, when the top one went, and a cursor moved before its own row goes.
use gpui::{Pixels, TestAppContext, px};

use super::TreeState;
use super::tests::CHILD;
use super::tests_host::{Host, Listed, cursor, open};
use crate::list::{RowKey, ScrollTo};
use crate::testing::ViewTest;

/// Ten unfolded roots of 100 children each, the view's top at root 3's child 95: root 4 is five
/// rows below it.
fn near_the_end_of_root_3(cx: &mut TestAppContext) -> ViewTest<Host> {
    let state = TreeState::new(20.0);
    state.mark_expanded(1..=10);
    let mut view = open(cx, Listed::new(10, 100), state);
    view.click("files-row-1");
    view.update(|h, _, cx| {
        h.state.list().scroll_to(2 * 101 + 1 + 95, ScrollTo::Top);
        cx.notify();
    });
    assert!(view.exists(&format!("files-row-{}", CHILD + 2095)));
    assert_eq!(root_4(&mut view), px(100.0));
    view.read(|h, _| h.told.take());
    view
}

/// How far below the tree's top root 4 is on screen.
fn root_4(view: &mut ViewTest<Host>) -> Pixels {
    view.bounds("files-row-4").top() - view.bounds("files").top()
}

/// Another program leaves 50 of root 3's children: every row above root 4 in view goes.
fn half_of_root_3_goes(view: &mut ViewTest<Host>) {
    view.read(|h, _| h.nodes.clone()).list(Some(3), 50);
    let changed = view.update(|h, _, cx| {
        cx.notify();
        h.state.replace_children(Some(3), h.nodes.as_ref())
    });
    assert!(changed);
}

#[gpui::test]
fn the_next_node_in_view_that_stays_holds_the_view(cx: &mut TestAppContext) {
    let mut view = near_the_end_of_root_3(cx);
    half_of_root_3_goes(&mut view);
    assert_eq!(root_4(&mut view), px(100.0), "it stays where it was");
    let last = format!("files-row-{}", CHILD + 2049);
    assert!(view.exists(&last), "root 3's last child is right above it");
}

/// Root 3's child 97, two rows below the view's top, and its index.
const HELD: (RowKey, usize) = (CHILD + 2097, 2 * 101 + 1 + 97);

/// The cursor on [`HELD`], the tree changed, and what the host heard.
fn told_of(view: &mut ViewTest<Host>, change: impl FnOnce(&Host)) -> Vec<(RowKey, usize)> {
    view.click(&format!("files-row-{}", HELD.0));
    assert_eq!(cursor(view), Some(HELD));
    view.read(|h, _| h.told.take());
    view.update(|h, _, cx| {
        change(h);
        cx.notify();
    });
    view.read(|h, _| h.told.take())
}

fn selected(view: &ViewTest<Host>) -> Vec<RowKey> {
    view.read(|h, _| h.state.list().selected())
}

#[gpui::test]
fn a_cursor_whose_node_goes_moves_to_its_parent_which_is_shown(cx: &mut TestAppContext) {
    let half = |h: &Host| {
        h.nodes.list(Some(3), 50);
        assert!(h.state.replace_children(Some(3), h.nodes.as_ref()));
    };
    let one = |h: &Host| assert!(h.state.remove_child(Some(3), HELD.0, h.nodes.as_ref()));
    // Then a child of root 1 goes too, before the host hears of the first: root 3 moves up.
    let two = |h: &Host| {
        one(h);
        assert!(h.state.remove_child(Some(1), CHILD + 5, h.nodes.as_ref()));
    };
    let root_3 = 2 * 101;
    let changes: [&dyn Fn(&Host); 3] = [&half, &one, &two];
    for (change, at) in changes.iter().zip([root_3, root_3, root_3 - 1]) {
        let mut view = near_the_end_of_root_3(cx);
        let told = told_of(&mut view, change);
        assert_eq!(cursor(&view), Some((3, at)));
        assert_eq!((told, selected(&view)), (vec![(3, at)], vec![3]));
        assert!(view.exists("files-row-3") && !view.exists("files-row-4"));
    }
}

#[gpui::test]
fn a_cursor_moved_before_its_node_goes_leaves_the_view(cx: &mut TestAppContext) {
    // Half of root 3's children go: the next row that stays is root 4.
    let mut view = near_the_end_of_root_3(cx);
    let told = told_of(&mut view, |h| {
        h.state.list().set_cursor(3 * 101, 4);
        h.nodes.list(Some(3), 50);
        assert!(h.state.replace_children(Some(3), h.nodes.as_ref()));
    });
    assert_eq!(cursor(&view), Some((4, 3 * 101 - 50)));
    assert_eq!((told, selected(&view)), (vec![], vec![4]));
    assert_eq!(root_4(&mut view), px(100.0));
    // One child goes: the next row that stays is its next sibling.
    let mut view = near_the_end_of_root_3(cx);
    let next = (HELD.0 + 1, HELD.1 + 1);
    let told = told_of(&mut view, |h| {
        h.state.list().set_cursor(next.1, next.0);
        assert!(h.state.remove_child(Some(3), HELD.0, h.nodes.as_ref()));
    });
    assert_eq!(cursor(&view), Some((next.0, HELD.1)));
    assert_eq!((told, selected(&view)), (vec![], vec![next.0]));
    assert_eq!(root_4(&mut view), px(80.0), "only the rows below it move");
    assert!(view.exists(&format!("files-row-{}", CHILD + 2095)));
}

#[gpui::test]
fn a_cursor_goes_to_the_row_that_takes_its_node_s_place(cx: &mut TestAppContext) {
    // Another program gives root 3's child 97 a new name, the last among its siblings: the new
    // row comes, takes the cursor, and the old one goes.
    let mut view = near_the_end_of_root_3(cx);
    let (new, last) = (CHILD + 2100, 3 * 101);
    let told = told_of(&mut view, |h| {
        h.nodes.list(Some(3), 101);
        assert!(h.state.insert_child(Some(3), 100, h.nodes.as_ref()));
        h.state.list().set_cursor(last, new);
        assert!(h.state.remove_child(Some(3), HELD.0, h.nodes.as_ref()));
    });
    assert_eq!(cursor(&view), Some((new, last - 1)));
    assert_eq!((told, selected(&view)), (vec![], vec![new]));
    assert_eq!(root_4(&mut view), px(100.0), "one row more and one less");
}
