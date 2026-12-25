//! Which row acts: the one the person chose, and none that took its place meanwhile.
use gpui::TestAppContext;

use super::tests::{Host, Rows, open_with, press_at, state};
use super::{RowHeights, RowKey, SelectionMode};
use crate::testing::ViewTest;

fn open(cx: &mut TestAppContext, selection: SelectionMode) -> ViewTest<Host> {
    open_with(cx, Rows::new(8), RowHeights::Uniform(20.0), selection)
}

/// The rows start at key `base` now: the ones before it went, and the others moved up. The list is
/// drawn with them only if `drawn`.
fn start_at(view: &mut ViewTest<Host>, base: u64, drawn: bool) {
    view.read(|host, _| {
        host.rows.count.set(8);
        host.rows.base.set(base);
        host.rows.revision.set(host.rows.revision.get() + 1);
    });
    if drawn {
        view.update(|_, _, cx| cx.notify());
        view.settle();
    }
}

/// The rows that acted since the last time.
fn acted(view: &ViewTest<Host>) -> Vec<RowKey> {
    let all = view.read(|host, _| host.activated.take());
    all.into_iter().map(|(key, _)| key).collect()
}

#[gpui::test]
fn enter_chooses_a_row_that_took_the_place(cx: &mut TestAppContext) {
    for drawn in [true, false] {
        let mut view = open(cx, SelectionMode::Single);
        view.click("items-row-0");
        start_at(&mut view, 1, drawn);
        let own = state(&view);
        if drawn {
            assert_eq!((own.cursor(), own.selected()), (Some((1, 0)), vec![]));
        }
        view.press("enter");
        assert_eq!(acted(&view), [0; 0], "nobody chose it: {drawn}");
        assert_eq!((own.cursor(), own.selected()), (Some((1, 0)), vec![1]));
        view.press("enter");
        assert_eq!(acted(&view), [1]);
        // The same row at another place is the one that was chosen.
        view.press("down down");
        assert_eq!(own.cursor(), Some((3, 2)));
        start_at(&mut view, 2, drawn);
        view.press("enter");
        assert_eq!(acted(&view), [3]);
        // It goes after a frame that nothing followed: a key is heard then before the next one.
        view.update(|_, _, cx| cx.notify());
        view.settle();
        assert_eq!(own.cursor(), Some((3, 1)));
        start_at(&mut view, 4, drawn);
        view.press("enter");
        assert_eq!(acted(&view), [0; 0], "nobody chose this one: {drawn}");
        view.press("enter");
        assert_eq!(acted(&view), [5]);
    }
}

/// With several rows to choose, what is chosen of the others stays.
#[gpui::test]
fn among_several_the_others_stay_chosen(cx: &mut TestAppContext) {
    let mut view = open(cx, SelectionMode::Multiple);
    view.click("items-row-0");
    view.press("shift-down shift-down ctrl-up ctrl-up");
    let own = state(&view);
    let chosen = |of: &super::ListState| {
        let mut all = of.selected();
        all.sort_unstable();
        all
    };
    assert_eq!((own.cursor(), chosen(&own)), (Some((0, 0)), vec![0, 1, 2]));
    start_at(&mut view, 1, true);
    assert_eq!(chosen(&own), [1, 2]);
    view.press("enter");
    assert_eq!((acted(&view), chosen(&own)), (vec![], vec![1]));
    view.press("enter");
    assert_eq!(acted(&view), [1]);
}

/// The rows moved between the presses of a double click: the second one is on a row that the
/// first one did not choose.
#[gpui::test]
fn a_double_click_is_on_one_row(cx: &mut TestAppContext) {
    let mut view = open(cx, SelectionMode::Single);
    let place = view.bounds("items-row-2");
    press_at(&mut view, "items-row-2", 1);
    start_at(&mut view, 1, true);
    assert_eq!(view.bounds("items-row-3"), place);
    press_at(&mut view, "items-row-3", 2);
    assert_eq!(acted(&view), [0; 0]);
    assert_eq!(state(&view).selected(), [3], "it is chosen");
    press_at(&mut view, "items-row-3", 1);
    press_at(&mut view, "items-row-3", 2);
    assert_eq!(acted(&view), [3]);
}
