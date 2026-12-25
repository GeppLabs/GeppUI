//! The panel of a layer that stands in another one, past the edge of its panel: in a view that is
//! not drawn again with the layer, and gone.
use gpui::{
    AnyView, AppContext, Context, Entity, IntoElement, ParentElement, Render, StyleRefinement,
    Styled, TestAppContext, Window, div, px,
};

use super::tests::{Log, stack, take};
use super::{Band, layer, panel};
use crate::AutomationId;
use crate::testing::ViewTest;

/// What the inner layer holds, in a panel or not.
struct Inner {
    panel: bool,
    renders: usize,
}

impl Render for Inner {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.renders += 1;
        let inside = div().automation_id("inside").size_full();
        if self.panel {
            panel(inside).into_any_element()
        } else {
            inside.into_any_element()
        }
    }
}

/// A layer that notes a press outside, and in it the inner one.
struct Outer {
    inner: Entity<Inner>,
    /// The band of the inner one.
    band: Band,
    left: Log,
}

impl Render for Outer {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let left = self.left.clone();
        let inner = AnyView::from(self.inner.clone());
        let inner = inner.cached(StyleRefinement::default().size_full());
        let past = div().absolute().top_0().left(px(200.0)).size(px(100.0));
        let past = layer("past", self.band, past.child(inner));
        let owner = div().automation_id("owner").relative().size(px(100.0));
        let owner = panel(owner.child(past));
        let owner = owner.on_press_outside(move |_, _| left.borrow_mut().push("left"));
        div().size_full().child(layer("owner", Band::MENU, owner))
    }
}

fn outer(cx: &mut TestAppContext) -> (ViewTest<Outer>, Log) {
    let left = Log::default();
    let view = ViewTest::open(cx, (320.0, 200.0), |_, cx| Outer {
        inner: cx.new(|_| Inner {
            panel: true,
            renders: 0,
        }),
        band: Band::LIST,
        left: left.clone(),
    });
    (view, left)
}

#[gpui::test]
fn a_panel_in_a_cached_view_stays_the_layers(cx: &mut TestAppContext) {
    let (mut view, left) = outer(cx);
    let renders = |view: &ViewTest<Outer>| view.read(|outer, cx| outer.inner.read(cx).renders);
    assert_eq!(stack(&mut view), ["owner", "past"]);
    let before = renders(&view);
    for _ in 0..2 {
        view.update(|_, _, cx| cx.notify());
        view.click("inside");
        assert_eq!(take(&left), [""; 0]);
    }
    assert_eq!(renders(&view), before, "the inner view was drawn again");
}

/// The layer opens again, and its panel is in a view that nothing else draws again.
#[gpui::test]
fn a_panel_in_a_cached_view_goes_with_its_layer_to_another_band(cx: &mut TestAppContext) {
    let (mut view, left) = outer(cx);
    for band in [Band::MENU, Band::LIST] {
        view.update(|outer, _, cx| {
            outer.band = band;
            cx.notify();
        });
        view.click("inside");
        assert_eq!(take(&left), [""; 0], "in {band:?}");
    }
    view.assert_quiet();
}

#[gpui::test]
fn a_layer_drawn_again_without_its_panel_has_none(cx: &mut TestAppContext) {
    let (mut view, left) = outer(cx);
    for panel in [true, false, true, false] {
        view.update(|outer, _, cx| {
            outer.inner.update(cx, |inner, cx| {
                inner.panel = panel;
                cx.notify();
            });
            cx.notify();
        });
        view.click("inside");
        let noted: &[&str] = if panel { &[] } else { &["left"] };
        assert_eq!(take(&left), noted, "with a panel: {panel}");
        assert_eq!(stack(&mut view), ["owner", "past"]);
    }
}
