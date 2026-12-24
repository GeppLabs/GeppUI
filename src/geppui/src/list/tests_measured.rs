//! Rows measured as they are first shown, above the row that must not move: the one that stayed
//! through a change, or the one a scroll was asked for.
use gpui::{TestAppContext, px};

use super::tests_hold::{below_the_top, change, change_after, open_with, state};
use super::{ListState, RowHeights, ScrollTo};

/// Rows of 20px until they are measured.
const HEIGHTS: RowHeights = RowHeights::Measured(20.0);

#[gpui::test]
fn a_taller_row_that_comes_into_view_moves_no_row_that_stays(cx: &mut TestAppContext) {
    // Row 14, above the view and never drawn, counts 20px until it is measured at 60.
    let mut view = open_with(cx, HEIGHTS, 14);
    assert_eq!(below_the_top(&mut view, 27), px(135.0));
    // Everything in view above row 27 goes: rows 13 to 19 come down above it.
    let host = view.view().clone();
    view.cx().update(|_, cx| {
        host.update(cx, |h, cx| {
            h.edit(|keys| keys.retain(|key| !(20..27).contains(key)));
            cx.notify();
        });
    });
    // In the first frame and in the end, each row right after the one before it.
    for _ in 0..2 {
        assert_eq!(below_the_top(&mut view, 27), px(135.0));
        let tall = view.bounds("items-row-14");
        assert_eq!(tall.size.height, px(60.0));
        assert_eq!(view.bounds("items-row-13").bottom(), tall.top());
        assert_eq!(tall.bottom(), view.bounds("items-row-15").top());
        view.settle();
    }
    assert_eq!(state(&view).scroll_top(), 305.0);
}

#[gpui::test]
fn a_taller_row_above_a_view_that_was_scrolled_meanwhile_moves_nothing(cx: &mut TestAppContext) {
    let mut view = open_with(cx, HEIGHTS, 38);
    // The wheel moves two views down, to row 40 and past every row drawn so far, and a row above
    // goes: row 38, right above the view, is laid out for the first time.
    let wheel = |s: &ListState| s.0.borrow_mut().scroll += 400.0;
    change_after(&mut view, wheel, |keys| keys.retain(|key| *key != 3));
    assert_eq!(below_the_top(&mut view, 45), px(95.0));
}

#[gpui::test]
fn a_scroll_shows_its_row_whole_whatever_is_measured_on_the_way(cx: &mut TestAppContext) {
    // Shown at the bottom, with a taller row above it, or taller itself.
    for (tall, top) in [(895, 180.0), (900, 140.0)] {
        let mut view = open_with(cx, HEIGHTS, tall);
        view.update(|h, _, cx| {
            h.state.select(900, 900);
            cx.notify();
        });
        assert_eq!(below_the_top(&mut view, 900), px(top), "{tall} is taller");
    }
    // The last row of all, by its key.
    let mut view = open_with(cx, HEIGHTS, 999);
    view.click("items-row-25");
    view.press("end");
    assert_eq!(below_the_top(&mut view, 999), px(140.0));
}

#[gpui::test]
fn a_scroll_and_a_change_in_one_turn_leave_one_row_in_place(cx: &mut TestAppContext) {
    let twenty_to_26 = |keys: &mut Vec<u64>| keys.retain(|key| !(20..27).contains(key));
    // Row 27 would hold the view; row 13 is asked to the top of it.
    let mut view = open_with(cx, HEIGHTS, 14);
    let ask = |s: &ListState| s.scroll_to(13, ScrollTo::Top);
    change_after(&mut view, ask, twenty_to_26);
    assert_eq!(below_the_top(&mut view, 13), px(0.0));
    assert_eq!(below_the_top(&mut view, 15), px(80.0));
    // Row 27 itself is asked for, in view already: it holds the view.
    let mut view = open_with(cx, HEIGHTS, 14);
    change_after(&mut view, |s| s.select(27, 27), twenty_to_26);
    assert_eq!(below_the_top(&mut view, 27), px(135.0));
    // Nothing asked, and nothing taller: row 27 as well.
    let mut view = open_with(cx, HEIGHTS, 999);
    change(&mut view, twenty_to_26);
    assert_eq!(below_the_top(&mut view, 27), px(135.0));
}
