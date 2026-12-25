//! A segmented control in a place narrower than its segments, and in one that is wide enough.
use gpui::{
    Context, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Pixels,
    Render, Styled, TestAppContext, Window, div, px,
};

use super::{Segment, segmented};
use crate::testing::ViewTest;

const COUNT: usize = 8;

struct Page {
    /// The focus of the page itself, before the control has it.
    host: FocusHandle,
    width: f32,
    chosen: usize,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let segment = |at| Segment::new(format!("segment-{at}"), format!("Segment {at}"));
        let page = cx.entity();
        let control = segmented("segments", (0..COUNT).map(segment).collect())
            .selected(Some(self.chosen))
            .on_select(move |at, _, cx| {
                page.update(cx, |page, cx| {
                    page.chosen = at;
                    cx.notify();
                })
            });
        div()
            .on_key_down(|e: &KeyDownEvent, window, cx| {
                if e.keystroke.key == "tab" {
                    window.focus_next(cx);
                }
            })
            .track_focus(&self.host)
            .size_full()
            .child(div().w(px(self.width)).child(control))
    }
}

fn page(cx: &mut TestAppContext, width: f32, chosen: usize) -> ViewTest<Page> {
    ViewTest::open(cx, (900.0, 100.0), move |window, cx| {
        let host = cx.focus_handle();
        window.focus(&host, cx);
        Page {
            host,
            width,
            chosen,
        }
    })
}

fn resize(view: &mut ViewTest<Page>, width: f32) {
    view.update(|page, _, cx| {
        page.width = width;
        cx.notify();
    });
    view.settle();
}

/// Whether the segment is whole inside the control.
fn seen(view: &mut ViewTest<Page>, at: usize) -> bool {
    let (track, own) = (
        view.bounds("segments"),
        view.bounds(&format!("segment-{at}")),
    );
    own.left() >= track.left() && own.right() <= track.right()
}

/// Where each segment starts.
fn places(view: &mut ViewTest<Page>) -> Vec<Pixels> {
    (0..COUNT)
        .map(|at| view.bounds(&format!("segment-{at}")).left())
        .collect()
}

#[gpui::test]
fn the_keyboard_reaches_every_segment_in_view(cx: &mut TestAppContext) {
    let mut view = page(cx, 200.0, 0);
    assert_eq!(view.bounds("segments").size.width, px(200.0));
    assert!(!seen(&mut view, COUNT - 1));
    for at in 0..COUNT {
        view.press("tab");
        let on = view.focused_control();
        assert_eq!(on.as_deref(), Some(&*format!("segment-{at}")));
        assert!(seen(&mut view, at), "Tab to {at}");
    }
    for at in (0..COUNT - 1).rev() {
        view.press("left");
        let on = view.focused_control();
        assert_eq!(on.as_deref(), Some(&*format!("segment-{at}")));
        assert!(seen(&mut view, at), "Left to {at}");
    }
    view.press("left");
    assert!(seen(&mut view, COUNT - 1), "round to the last");
    view.assert_quiet();
}

#[gpui::test]
fn the_chosen_segment_is_in_view(cx: &mut TestAppContext) {
    let mut view = page(cx, 200.0, 6);
    assert!(seen(&mut view, 6), "from the first");
    for at in [1, 7, 3] {
        view.update(|page, _, cx| {
            page.chosen = at;
            cx.notify();
        });
        assert!(seen(&mut view, at), "{at}");
    }
    // It stays in view as the place gets narrower.
    resize(&mut view, 120.0);
    assert!(seen(&mut view, 3));
    view.assert_quiet();
}

#[gpui::test]
fn with_enough_room_it_is_as_wide_as_its_segments(cx: &mut TestAppContext) {
    let mut view = page(cx, 880.0, 6);
    let (whole, wide) = (view.bounds("segments"), places(&mut view));
    assert!(whole.size.width > px(400.0) && whole.size.width < px(880.0));
    // Its own width is enough, and nothing moves there.
    resize(&mut view, f32::from(whole.size.width));
    assert_eq!(
        (view.bounds("segments"), places(&mut view)),
        (whole, wide.clone())
    );
    resize(&mut view, 200.0);
    assert_ne!(places(&mut view), wide);
    resize(&mut view, 880.0);
    assert_eq!((view.bounds("segments"), places(&mut view)), (whole, wide));
    view.assert_quiet();
}
