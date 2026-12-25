//! Segments that nobody can choose, by pointer, keyboard and as assistive technology sees them, and
//! segments with focus handles of the host's own.
use gpui::{
    Context, FocusHandle, IntoElement, ParentElement, Render, Styled, TestAppContext, Window, div,
};

use super::{Segment, segmented};
use crate::testing::ViewTest;

/// Four segments, the second and the last of them off.
struct Page {
    chosen: usize,
    /// The whole control is off.
    disabled: bool,
    /// The host's own handle of each segment, if it keeps them.
    own: Vec<FocusHandle>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let segment = |at: usize| {
            let segment = Segment::new(format!("segment-{at}"), format!("Segment {at}"))
                .disabled(at == 1 || at == 3);
            match self.own.get(at) {
                Some(own) => segment.focus(own),
                None => segment,
            }
        };
        div().size_full().child(
            segmented("segments", (0..4).map(segment).collect())
                .selected(Some(self.chosen))
                .disabled(self.disabled)
                .on_select({
                    let page = cx.entity();
                    move |at, _, cx| {
                        page.update(cx, |page, cx| {
                            page.chosen = at;
                            cx.notify();
                        })
                    }
                }),
        )
    }
}

fn page(cx: &mut TestAppContext) -> ViewTest<Page> {
    ViewTest::open(cx, (600.0, 100.0), |_, _| Page {
        chosen: 0,
        disabled: false,
        own: Vec::new(),
    })
}

fn states(view: &mut ViewTest<Page>, id: &str) -> Vec<&'static str> {
    let mut all = view.elements().into_iter();
    all.find(|own| own.id == id).expect("it is drawn").states
}

#[gpui::test]
fn a_segment_that_is_off_is_not_chosen(cx: &mut TestAppContext) {
    let mut view = page(cx);
    view.click("segment-1");
    assert_eq!(view.read(|page, _| page.chosen), 0);
    assert_ne!(view.focused_control().as_deref(), Some("segment-1"));
    assert!(states(&mut view, "segment-1").contains(&"disabled"));
    assert!(!states(&mut view, "segment-2").contains(&"disabled"));
    view.click("segment-2");
    assert_eq!(view.read(|page, _| page.chosen), 2, "the others answer");
}

#[gpui::test]
fn the_arrows_pass_over_a_segment_that_is_off(cx: &mut TestAppContext) {
    let mut view = page(cx);
    view.click("segment-0");
    for (key, next) in [
        ("right", "segment-2"),
        ("right", "segment-0"),
        ("left", "segment-2"),
        ("left", "segment-0"),
    ] {
        view.press(key);
        assert_eq!(view.focused_control().as_deref(), Some(next), "{key}");
    }
}

#[gpui::test]
fn a_control_that_is_off_has_no_segment_to_choose(cx: &mut TestAppContext) {
    let mut view = page(cx);
    view.update(|page, _, cx| {
        page.disabled = true;
        cx.notify();
    });
    view.click("segment-2");
    assert_eq!(view.read(|page, _| page.chosen), 0);
    assert!(states(&mut view, "segment-2").contains(&"disabled"));
}

#[gpui::test]
fn a_segment_has_the_focus_of_the_handle_it_is_given(cx: &mut TestAppContext) {
    let mut view = page(cx);
    view.update(|page, _, cx| {
        page.own = (0..4).map(|_| cx.focus_handle()).collect();
        cx.notify();
    });
    view.click("segment-2");
    let focused = |view: &mut ViewTest<Page>| {
        view.update(|page, window, _| page.own.iter().position(|own| own.is_focused(window)))
    };
    assert_eq!(focused(&mut view), Some(2));
    view.press("left");
    assert_eq!(focused(&mut view), Some(0), "the arrows go by them");
}
