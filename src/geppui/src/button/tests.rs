//! The label of a button in less room than it needs.
use gpui::{
    Bounds, Context, IntoElement, ParentElement, Pixels, Render, Styled, TestAppContext, Window,
    div, px,
};

use super::button;
use crate::testing::ViewTest;

const LONG: &str = "A label that is far longer than the button that has it";

/// Three buttons: as wide as its label, of one width, and of a widest.
struct Page {
    label: &'static str,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let own = |id: &'static str| button(id).label(self.label);
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_start()
            .child(own("free"))
            .child(own("fixed").width(120.0))
            .child(own("widest").max_width(120.0))
    }
}

fn open(cx: &mut TestAppContext, label: &'static str) -> ViewTest<Page> {
    ViewTest::open(cx, (800.0, 200.0), move |_, _| Page { label })
}

/// The bounds of a button and of its label.
fn both(view: &mut ViewTest<Page>, id: &str, label: &'static str) -> [Bounds<Pixels>; 2] {
    let label = view.cx().debug_bounds(label);
    [view.bounds(id), label.expect("the button has a label")]
}

#[gpui::test]
fn a_label_that_does_not_fit_is_cut_at_its_end(cx: &mut TestAppContext) {
    let mut view = open(cx, LONG);
    assert!(view.bounds("free").size.width > px(300.0));
    for (id, label) in [("fixed", "fixed-label"), ("widest", "widest-label")] {
        let [own, label] = both(&mut view, id, label);
        assert_eq!(own.size.width, px(120.0), "{id}");
        assert!(label.left() > own.left(), "{id} starts at its start");
        assert!(label.right() < own.right(), "{id} ends in the button");
        assert!(label.size.height < px(24.0), "{id} is one line");
    }
}

#[gpui::test]
fn a_label_that_fits_is_in_the_middle(cx: &mut TestAppContext) {
    let mut view = open(cx, "Go");
    let [own, label] = both(&mut view, "fixed", "fixed-label");
    assert_eq!(own.size.width, px(120.0));
    let (before, after) = (label.left() - own.left(), own.right() - label.right());
    assert!(
        (before - after).abs() <= px(1.0),
        "{before:?} and {after:?}"
    );
    let free = view.bounds("free").size.width;
    assert_eq!(view.bounds("widest").size.width, free);
}

/// Two cards can have ids of which one begins as the other, and their buttons too.
#[test]
fn a_button_within_another_id_shares_its_own_with_nobody() {
    let pairs = [
        ("a", "b-c"),
        ("a-b", "c"),
        ("a", "b::c"),
        ("a::b", "c"),
        ("a:", ":c"),
        ("a", "::c"),
        ("a::", "c"),
        ("a:.", "c"),
        ("a", ".::c"),
    ];
    let ids = pairs.map(|(card, own)| button(own).within(card).id);
    for (at, id) in ids.iter().enumerate() {
        assert!(!ids[..at].contains(id), "{id} of {:?}", pairs[at]);
    }
    assert_eq!(ids[0], "a::b-c");
}
