//! A view in a part of the window that scrolls: what brings its controls, and what opened its
//! modal, into view.
use gpui::{
    AppContext, Context, InteractiveElement, IntoElement, ParentElement, Pixels, Render,
    ScrollHandle, Styled, TestAppContext, Window, div, point, px,
};

use super::tests_program::hears;
use super::{Place, View, in_place, modal};
use crate::testing::ViewTest;
use crate::{AutomationId, button, scroll_area};

/// What the view shows: a control in its lower half.
struct Low;

impl Render for Low {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let low = button("low").label("Low");
        div().size_full().pt(px(100.0)).child(low)
    }
}

/// An area for the view, `aside`, over a page 100px high that scrolls: the control `before` in
/// 150px, then the area `below`.
struct Page {
    view: View,
    scroll: ScrollHandle,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let row = |id: &'static str| div().automation_id(id).h(px(150.0)).flex_none();
        let open = cx.listener(|page, _, window, cx| page.view.clone().open_modal(window, cx));
        let before = button("before").label("Before").on_click(open);
        let page = scroll_area("page", &self.scroll)
            .child(row("above").child(before))
            .child(row("below").child(in_place(&self.view, "below")));
        div()
            .size_full()
            .on_key_down(hears)
            .child(row("aside").child(in_place(&self.view, "aside")))
            .child(div().h(px(100.0)).child(page))
            .child(modal(&self.view))
    }
}

fn page(cx: &mut TestAppContext, area: &'static str) -> ViewTest<Page> {
    let mut view = ViewTest::open(cx, (400.0, 300.0), |_, cx| {
        let low = cx.new(|_| Low);
        let view = View::new("leaf", "Leaf", low, area, cx);
        Page {
            view,
            scroll: ScrollHandle::new(),
        }
    });
    view.activate();
    view
}

/// Scrolls the page by the program, which moves no focus.
fn scroll(view: &mut ViewTest<Page>, down: f32) {
    view.update(|page, window, _| {
        page.scroll.set_offset(point(px(0.0), px(-down)));
        window.refresh();
    });
}

fn down(view: &ViewTest<Page>) -> Pixels {
    view.read(|page, _| -page.scroll.offset().y)
}

/// Whether the control has the focus, and is in the part of the page that is seen.
fn seen(view: &mut ViewTest<Page>, control: &str) -> bool {
    assert_eq!(view.focused_control().as_deref(), Some(control));
    let (page, control) = (view.bounds("page"), view.bounds(control));
    control.top() >= page.top() && control.bottom() <= page.bottom()
}

#[gpui::test]
fn the_keyboard_brings_a_control_of_a_view_into_view(cx: &mut TestAppContext) {
    let mut view = page(cx, "below");
    view.click("before");
    view.press("escape");
    view.press("tab");
    assert!(seen(&mut view, "low"));
    view.assert_quiet();
}

/// It is the same focus all the time, somewhere else on screen.
#[gpui::test]
fn a_focus_that_moves_with_its_view_is_brought_into_view(cx: &mut TestAppContext) {
    let mut view = page(cx, "aside");
    let move_to = |view: &mut ViewTest<Page>, area: &'static str| {
        view.update(|page, window, cx| page.view.clone().move_to(area, window, cx));
    };
    view.click("low");
    move_to(&mut view, "below");
    assert!(!seen(&mut view, "low"), "the person used the pointer");
    assert_eq!(down(&view), px(0.0));
    move_to(&mut view, "aside");
    view.press("tab shift-tab");
    move_to(&mut view, "below");
    assert!(seen(&mut view, "low"));
    // The modal closes, and what opened it is in the view too.
    view.update(|page, window, cx| page.view.clone().open_modal(window, cx));
    scroll(&mut view, 0.0);
    view.press("escape");
    assert!(seen(&mut view, "low"));
    view.assert_quiet();
    // One that is not in the view is left where it is.
    view.press("shift-tab");
    scroll(&mut view, 150.0);
    move_to(&mut view, "aside");
    assert!(!seen(&mut view, "before"));
    assert_eq!(down(&view), px(150.0));
}

#[gpui::test]
fn closing_the_modal_with_a_key_shows_what_opened_it(cx: &mut TestAppContext) {
    let mut view = page(cx, "aside");
    type Close = fn(&mut ViewTest<Page>);
    let ways: [(Close, bool); 2] = [
        (|view| view.press("escape"), true),
        (|view| view.click("leaf-modal-close"), false),
    ];
    for (close, shows) in ways {
        scroll(&mut view, 0.0);
        view.click("before");
        assert_eq!(view.read(|page, cx| page.view.place(cx)), Place::Modal);
        scroll(&mut view, 150.0);
        close(&mut view);
        assert_eq!(seen(&mut view, "before"), shows);
        assert_eq!(down(&view) == px(150.0), !shows);
    }
}
