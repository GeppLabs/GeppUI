//! A list as high as its rows inside a scroll area, which is what scrolls then: the keys, the
//! program and the focus bring a row into view, and only the rows in view are built.
use std::rc::Rc;

use gpui::{
    Context, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Pixels, Render,
    ScrollDelta, ScrollEvent, ScrollHandle, Styled, TestAppContext, Window, div, point, px,
};

use super::tests::Rows;
use super::{ListState, OVERSCAN, RowHeights, ScrollTo, SelectionMode, list};
use crate::testing::ViewTest;
use crate::{AutomationId, button, scroll_area};

/// An area 200px high over 100px, a list of rows of 20px, or of their own heights, and what comes
/// after it.
struct Page {
    after: f32,
    state: ListState,
    rows: Rc<Rows>,
    area: ScrollHandle,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let items = list("items", &self.state, self.rows.clone()).name("Items");
        let area = scroll_area("area", &self.area)
            .child(div().h(px(100.0)).child(button("before").label("Before")))
            .child(items.fits_rows())
            .child(div().automation_id("after").h(px(self.after)));
        div()
            .on_key_down(|e: &KeyDownEvent, window, cx| {
                if e.keystroke.key == "tab" {
                    window.focus_next(cx);
                }
            })
            .w(px(300.0))
            .h(px(200.0))
            .child(area)
    }
}

fn open(cx: &mut TestAppContext, rows: Rc<Rows>, heights: RowHeights) -> ViewTest<Page> {
    ViewTest::open(cx, (400.0, 400.0), |_, _| Page {
        after: 60.0,
        state: ListState::new(heights, SelectionMode::Single),
        rows,
        area: ScrollHandle::new(),
    })
}

fn uniform(cx: &mut TestAppContext, count: usize) -> ViewTest<Page> {
    open(cx, Rows::new(count), RowHeights::Uniform(20.0))
}

fn cursor(view: &ViewTest<Page>) -> usize {
    let cursor = view.read(|page, _| page.state.cursor());
    cursor.expect("there is a cursor").1
}

/// Where row `at` starts and ends below the area's top; none when it is not built.
fn row(view: &mut ViewTest<Page>, at: usize) -> Option<(Pixels, Pixels)> {
    let id = format!("items-row-{at}");
    let own = view.exists(&id).then(|| view.bounds(&id))?;
    let top = view.bounds("area").top();
    Some((own.top() - top, own.bottom() - top))
}

/// Whether row `at` is whole in view.
fn seen(view: &mut ViewTest<Page>, at: usize) -> bool {
    row(view, at).is_some_and(|(top, bottom)| top >= px(0.0) && bottom <= px(200.0))
}

fn scroll(view: &mut ViewTest<Page>, down: f32) {
    view.update(|page, _, cx| {
        page.area.set_offset(point(px(0.0), px(-down)));
        cx.notify();
    });
}

/// Turns the wheel by `by` over the middle of the area.
fn wheel(view: &mut ViewTest<Page>, by: f32) {
    let at = view.bounds("area").center();
    view.cx().simulate_event(ScrollEvent {
        position: at,
        delta: ScrollDelta::Pixels(point(px(0.0), px(by))),
        modifiers: gpui::Modifiers::none(),
        ..Default::default()
    });
    view.settle();
}

fn down(view: &ViewTest<Page>) -> Pixels {
    view.read(|page, _| -page.area.offset().y)
}

#[gpui::test]
fn the_keys_keep_their_row_in_view(cx: &mut TestAppContext) {
    let mut view = uniform(cx, 100);
    view.click("items-row-0");
    for at in 1..30 {
        view.press("down");
        assert_eq!(cursor(&view), at);
        assert!(seen(&mut view, at), "{at}: {:?}", row(&mut view, at));
    }
    for at in (5..29).rev() {
        view.press("up");
        assert!(seen(&mut view, at), "{at}: {:?}", row(&mut view, at));
    }
    for (key, at) in [("end", 99), ("home", 0)] {
        view.press(key);
        assert_eq!(cursor(&view), at);
        assert!(seen(&mut view, at), "{at}: {:?}", row(&mut view, at));
    }
    view.assert_quiet();
}

#[gpui::test]
fn a_page_is_what_is_seen_of_the_list(cx: &mut TestAppContext) {
    let mut view = uniform(cx, 100);
    view.click("items-row-0");
    // Five rows are seen whole below what comes before the list, one more after the first page, and
    // then ten.
    for at in [5, 11, 21] {
        view.press("pagedown");
        assert_eq!(cursor(&view), at);
        assert!(seen(&mut view, at), "{at}: {:?}", row(&mut view, at));
    }
    view.press("pageup");
    assert_eq!(cursor(&view), 11);
}

#[gpui::test]
fn the_program_shows_a_row(cx: &mut TestAppContext) {
    let mut view = uniform(cx, 1_000);
    let ask = |view: &mut ViewTest<Page>, ask: fn(&ListState)| {
        view.update(|page, _, cx| {
            ask(&page.state);
            cx.notify();
        });
    };
    ask(&mut view, |state| state.select(500, 500));
    assert_eq!(row(&mut view, 500), Some((px(180.0), px(200.0))));
    ask(&mut view, |state| state.scroll_to(300, ScrollTo::Top));
    assert_eq!(row(&mut view, 300), Some((px(0.0), px(20.0))));
    ask(&mut view, |state| state.scroll_to(700, ScrollTo::Center));
    assert_eq!(row(&mut view, 700), Some((px(90.0), px(110.0))));
    ask(&mut view, |state| state.scroll_to(701, ScrollTo::Nearest));
    assert_eq!(
        row(&mut view, 701),
        Some((px(110.0), px(130.0))),
        "it is in view"
    );
    // The last one, at the top, as far as what comes after the list lets it.
    ask(&mut view, |state| state.scroll_to(999, ScrollTo::Top));
    assert_eq!(row(&mut view, 999), Some((px(120.0), px(140.0))));
    view.assert_quiet();
}

/// A row out of view stays there when nothing asks for it, and a press moves nothing.
#[gpui::test]
fn the_wheel_and_a_press_leave_the_view(cx: &mut TestAppContext) {
    let mut view = uniform(cx, 100);
    view.click("items-row-0");
    wheel(&mut view, -410.0);
    assert_eq!(down(&view), px(410.0), "the list hands the wheel on");
    assert!(!view.exists("items-row-0"));
    // Row 25 ends 10px below the area.
    let at = view.bounds("items-row-25").origin + point(px(20.0), px(5.0));
    view.cx().simulate_click(at, gpui::Modifiers::none());
    view.settle();
    assert_eq!((cursor(&view), down(&view)), (25, px(410.0)));
    view.press("down");
    assert_eq!(cursor(&view), 26);
    assert!(seen(&mut view, 26));
}

/// What rounding to the window's pixels leaves of a list with room for all its rows is no scroll:
/// the area has every turn of the wheel, whatever the zoom.
#[gpui::test]
fn the_wheel_goes_on_at_every_zoom(cx: &mut TestAppContext) {
    for zoom in [0.8, 0.9, 1.1, 1.25, 1.33] {
        for count in [21, 22, 23] {
            let mut view = open(cx, Rows::new(count), RowHeights::Uniform(20.3));
            view.update_appearance(|appearance| appearance.zoom = zoom);
            for turns in [1.0, 2.0] {
                wheel(&mut view, -3.0);
                assert_eq!(down(&view), px(3.0 * turns), "{count} at {zoom}");
            }
        }
    }
}

/// The keyboard comes to the list where its cursor is.
#[gpui::test]
fn tab_to_the_list_shows_its_cursor(cx: &mut TestAppContext) {
    let mut view = uniform(cx, 100);
    view.update(|page, _, cx| {
        page.state.set_cursor(60, 60);
        cx.notify();
    });
    assert_eq!(down(&view), px(0.0), "a cursor that is set scrolls nothing");
    view.click("before");
    view.press("tab");
    assert_eq!(view.focused_control().as_deref(), Some("items"));
    assert!(seen(&mut view, 60));
}

/// Every tenth row is three times as high as a row counts until it is measured.
#[gpui::test]
fn rows_measured_on_the_way_do_not_hide_the_one_asked_for(cx: &mut TestAppContext) {
    let high = |at| if at % 10 == 0 { 60.0 } else { 20.0 };
    let mut view = open(cx, Rows::sized(300, high), RowHeights::Measured(20.0));
    view.click("items-row-1");
    for at in 2..40 {
        view.press("down");
        view.settle();
        assert_eq!(cursor(&view), at);
        assert!(seen(&mut view, at), "{at}: {:?}", row(&mut view, at));
    }
    for (key, at) in [("end", 299), ("home", 0)] {
        view.press(key);
        view.settle();
        assert!(seen(&mut view, at), "{key}: {:?}", row(&mut view, at));
    }
    view.update(|page, _, cx| {
        page.state.select(150, 150);
        cx.notify();
    });
    view.settle();
    assert!(seen(&mut view, 150), "{:?}", row(&mut view, 150));
    view.assert_quiet();
}

#[gpui::test]
fn only_the_rows_in_view_are_built(cx: &mut TestAppContext) {
    let rows = Rows::new(100_000);
    let mut view = open(cx, rows.clone(), RowHeights::Uniform(20.0));
    let whole = view.bounds("items").size.height;
    assert_eq!(whole, px(2_000_000.0), "it has room for all");
    let built = |view: &mut ViewTest<Page>, down: f32| {
        rows.reset_counts();
        scroll(view, down);
        (rows.rendered.get(), rows.renders.get())
    };
    // Eleven rows are seen, ten and a part of two, and the ones beside them come with them.
    let (most, frames) = built(&mut view, 1_000_010.0);
    assert!(most >= 11 && most <= frames * (11 + 2 * OVERSCAN), "{most}");
    assert!(frames <= 2, "{frames}");
    // Past the list nobody sees any of it.
    view.update(|page, _, _| page.after = 400.0);
    let (rendered, _) = built(&mut view, 2_000_300.0);
    assert_eq!(down(&view), px(2_000_300.0));
    assert!(view.bounds("items").bottom() < view.bounds("area").top());
    assert_eq!(rendered, 0);
    let (rendered, _) = built(&mut view, 0.0);
    assert!(rendered > 0, "and they come back");
}
