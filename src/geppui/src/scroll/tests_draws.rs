//! What a step of scrolling draws again: the view in which it scrolls, and no cached one beside it.
use gpui::{
    AppContext, Context, Entity, FocusHandle, IntoElement, Modifiers, MouseButton, ParentElement,
    Render, Role, ScrollHandle, StyleRefinement, Styled, TestAppContext, Window, div, point, px,
};

use crate::scroll_area;
use crate::testing::ViewTest;

/// A view of 200px in height over 1000px of content.
struct Tall {
    name: &'static str,
    scroll: ScrollHandle,
    focus: FocusHandle,
    draws: usize,
}

impl Render for Tall {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.draws += 1;
        scroll_area(self.name, &self.scroll)
            .keyboard(&self.focus, Role::ScrollView, self.name)
            .child(div().h(px(1000.0)).w_full())
    }
}

/// Two of them side by side, each drawn again only when something in it changed.
struct Page([Entity<Tall>; 2]);

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let place = |own: &Entity<Tall>| {
            let filled = StyleRefinement::default().size_full();
            let own = own.clone().cached(filled);
            div().w(px(100.0)).h(px(200.0)).child(own)
        };
        div()
            .size_full()
            .flex()
            .children(self.0.each_ref().map(place))
    }
}

/// How often each was drawn since the last look.
fn draws(view: &mut ViewTest<Page>) -> [usize; 2] {
    view.update(|page, _, cx| {
        let each = page.0.each_ref();
        each.map(|own| own.update(cx, |own, _| std::mem::take(&mut own.draws)))
    })
}

#[gpui::test]
fn a_step_draws_the_view_that_scrolls(cx: &mut TestAppContext) {
    let mut view = ViewTest::open(cx, (300.0, 300.0), |_, cx| {
        Page(["one", "other"].map(|name| {
            cx.new(|cx| Tall {
                name,
                scroll: ScrollHandle::new(),
                focus: cx.focus_handle(),
                draws: 0,
            })
        }))
    });
    let scrolled = |view: &ViewTest<Page>| {
        view.read(|page, cx| f32::from(page.0[0].read(cx).scroll.offset().y))
    };
    view.update(|page, window, cx| {
        let focus = page.0[0].read(cx).focus.clone();
        window.focus(&focus, cx);
    });
    // With the first key the whole window hears that the keyboard is in use.
    view.press("down");
    draws(&mut view);
    for (key, to) in [
        ("down", -80.0),
        ("pagedown", -255.0),
        ("end", -800.0),
        ("home", 0.0),
    ] {
        view.press(key);
        assert_eq!((scrolled(&view), draws(&mut view)), (to, [1, 0]), "{key}");
    }
    // The bar is the right 15px of the area, and its thumb is below an arrow.
    let area = view.bounds("one");
    let on_thumb = point(area.right() - px(7.5), area.top() + px(20.0));
    view.cx()
        .simulate_mouse_move(on_thumb, None, Modifiers::none());
    view.settle();
    draws(&mut view);
    let left = MouseButton::Left;
    view.cx()
        .simulate_mouse_down(on_thumb, left, Modifiers::none());
    assert_eq!(draws(&mut view), [1, 0], "the press");
    for down in [10.0, 30.0] {
        let before = scrolled(&view);
        let to = point(on_thumb.x, on_thumb.y + px(down));
        view.cx().simulate_mouse_move(to, left, Modifiers::none());
        assert_eq!(draws(&mut view), [1, 0], "the drag");
        assert!(scrolled(&view) < before);
    }
    view.cx()
        .simulate_mouse_up(on_thumb, left, Modifiers::none());
    assert_eq!(draws(&mut view), [1, 0], "the release");
    // One whose button went up where the window could not hear it.
    let on_thumb = point(on_thumb.x, on_thumb.y + px(30.0));
    view.cx()
        .simulate_mouse_down(on_thumb, left, Modifiers::none());
    draws(&mut view);
    view.cx()
        .simulate_mouse_move(on_thumb, None, Modifiers::none());
    assert_eq!(draws(&mut view), [1, 0], "the end of a drag");
}
