//! What a scroll area brings into view: what the keyboard comes to and what asks, in one area and in
//! one inside another, and what it leaves alone.
use gpui::{
    AnyElement, App, Context, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, Pixels, Render, ScrollHandle, Styled, TestAppContext, Window, canvas, div, px,
};

use super::into_view::nearest;
use super::scroll_area;
use crate::testing::ViewTest;
use crate::{AutomationId, button};

/// Twenty buttons of 20px in rows of 30px, one below the other, in an area 200px high; the area `inner`, 90px high
/// with ten more, after the tenth.
struct Page {
    own: Vec<FocusHandle>,
    /// The focus of the page itself, which asks for nothing.
    host: FocusHandle,
    outer: ScrollHandle,
    inner: ScrollHandle,
    /// The button that asks by itself to be seen, at each frame.
    asks: Option<usize>,
    locked: bool,
}

impl Page {
    fn button(&self, at: usize) -> AnyElement {
        let asks = self.asks == Some(at);
        let ask = move |bounds, window: &mut Window, _: &mut App| {
            if asks {
                window.request_autoscroll(bounds);
            }
        };
        div()
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .h(px(30.0))
            .child(
                button(format!("button-{at}"))
                    .label("Go")
                    .height(20.0, 5.0)
                    .focus(&self.own[at]),
            )
            .child(canvas(ask, |_, (), _, _| ()).absolute().size_full())
            .into_any_element()
    }
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let inner = scroll_area("inner", &self.inner).children((20..30).map(|at| self.button(at)));
        let area = scroll_area("outer", &self.outer)
            .locked(self.locked)
            .children((0..10).map(|at| self.button(at)))
            .child(div().flex_none().h(px(90.0)).child(inner))
            .children((10..20).map(|at| self.button(at)));
        div()
            .on_key_down(|e: &KeyDownEvent, window, cx| {
                if e.keystroke.key == "tab" {
                    window.focus_next(cx);
                }
            })
            .on_key_down(cx.listener(|page, e: &KeyDownEvent, window, cx| {
                if e.keystroke.key == "b" {
                    window.focus(&page.own[0], cx);
                }
            }))
            .track_focus(&self.host)
            .automation_id("page")
            .w(px(300.0))
            .h(px(200.0))
            .child(area)
    }
}

fn page(cx: &mut TestAppContext) -> ViewTest<Page> {
    ViewTest::open(cx, (400.0, 400.0), |window, cx| {
        let host = cx.focus_handle();
        window.focus(&host, cx);
        Page {
            own: (0..30).map(|_| cx.focus_handle()).collect(),
            host,
            outer: ScrollHandle::new(),
            inner: ScrollHandle::new(),
            asks: None,
            locked: false,
        }
    })
}

/// The button that has the focus.
fn on(view: &mut ViewTest<Page>) -> Option<usize> {
    view.update(|page, window, _| page.own.iter().position(|own| own.is_focused(window)))
}

/// How far each area went down.
fn down(view: &ViewTest<Page>) -> (Pixels, Pixels) {
    view.read(|page, _| (-page.outer.offset().y, -page.inner.offset().y))
}

/// Whether the button is whole in view, with its ring.
fn seen(view: &mut ViewTest<Page>, at: usize) -> bool {
    let own = view.bounds(&format!("button-{at}")).dilate(px(2.0));
    let inside =
        |area: gpui::Bounds<Pixels>| own.top() >= area.top() && own.bottom() <= area.bottom();
    let outer = inside(view.bounds("outer"));
    outer && (at < 20 || inside(view.bounds("inner")))
}

#[gpui::test]
fn what_the_keyboard_comes_to_is_seen_in_every_area_around_it(cx: &mut TestAppContext) {
    let mut view = page(cx);
    for step in 0..30 {
        view.press("tab");
        // The second area's buttons come between the two halves of the first one's.
        let at = match step {
            0..10 => step,
            10..20 => step + 10,
            _ => step - 10,
        };
        assert_eq!(on(&mut view), Some(at));
        assert!(seen(&mut view, at), "button {at}, at {:?}", down(&view));
    }
    // From the last one Tab comes back to the first.
    view.press("tab");
    assert_eq!(on(&mut view), Some(0));
    assert!(seen(&mut view, 0));
    let (outer, inner) = down(&view);
    assert!(outer < px(10.0) && inner > px(0.0), "{outer:?} {inner:?}");
}

#[gpui::test]
fn it_moves_only_as_far_as_that_needs_and_once(cx: &mut TestAppContext) {
    let mut view = page(cx);
    for _ in 0..6 {
        view.press("tab");
    }
    assert_eq!(down(&view).0, px(0.0), "six are whole in 200px");
    view.press("tab");
    // Button 6 ends at 205, and the room for its ring 3px later.
    assert_eq!(down(&view).0, px(8.0));
    view.assert_quiet();
    // The person scrolls it out of view, and it stays out whatever is drawn.
    view.update(|page, _, cx| {
        page.outer.set_offset(gpui::point(px(0.0), px(-300.0)));
        cx.notify();
    });
    for _ in 0..2 {
        view.update(|_, window, _| window.refresh());
    }
    assert_eq!((on(&mut view), down(&view).0), (Some(6), px(300.0)));
}

#[gpui::test]
fn a_press_moves_nothing(cx: &mut TestAppContext) {
    let mut view = page(cx);
    view.click("button-5");
    view.update(|page, _, cx| {
        page.outer.set_offset(gpui::point(px(0.0), px(-160.0)));
        cx.notify();
    });
    assert!(!seen(&mut view, 5), "its top is above the area's");
    let below = view.bounds("button-5").bottom_left() + gpui::point(px(3.0), px(-3.0));
    view.cx().simulate_click(below, gpui::Modifiers::none());
    view.settle();
    assert_eq!((on(&mut view), down(&view).0), (Some(5), px(160.0)));
    // Nor does the program that moves the focus after it.
    view.update(|page, window, cx| window.focus(&page.own[19].clone(), cx));
    view.settle();
    assert_eq!((on(&mut view), down(&view).0), (Some(19), px(160.0)));
}

#[gpui::test]
fn what_asks_is_seen(cx: &mut TestAppContext) {
    for at in [15, 27] {
        let mut view = page(cx);
        view.update(|page, _, cx| {
            page.asks = Some(at);
            cx.notify();
        });
        assert!(seen(&mut view, at), "button {at}, at {:?}", down(&view));
        view.assert_quiet();
    }
}

/// The keyboard goes to a control again, after the focus was on what asks for nothing.
#[gpui::test]
fn what_the_keyboard_comes_back_to_is_seen(cx: &mut TestAppContext) {
    let mut view = page(cx);
    view.press("tab");
    assert_eq!(on(&mut view), Some(0));
    view.update(|page, window, cx| {
        window.focus(&page.host.clone(), cx);
        page.outer.set_offset(gpui::point(px(0.0), px(-300.0)));
        cx.notify();
    });
    assert_eq!((on(&mut view), down(&view).0), (None, px(300.0)));
    view.press("b");
    assert_eq!(on(&mut view), Some(0));
    assert!(seen(&mut view, 0), "{:?}", down(&view));
}

#[gpui::test]
fn what_asks_before_an_area_does_not_move_it(cx: &mut TestAppContext) {
    let mut view = page(cx);
    view.update(|page, _, cx| {
        page.inner.set_offset(gpui::point(px(0.0), px(-100.0)));
        page.asks = Some(9);
        cx.notify();
    });
    assert!(seen(&mut view, 9));
    assert_eq!(down(&view).1, px(100.0));
}

/// A button far to the right and far down in an area that scrolls both ways, with its two bars.
struct Wide {
    own: FocusHandle,
    host: FocusHandle,
    scroll: ScrollHandle,
}

impl Render for Wide {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let far = button("far").label("Go").width(50.0).focus(&self.own);
        let content = div().flex_none().w(px(900.0)).h(px(900.0)).relative();
        let content = content.child(div().absolute().left(px(600.0)).top(px(500.0)).child(far));
        div()
            .on_key_down(|e: &KeyDownEvent, window, cx| {
                if e.keystroke.key == "tab" {
                    window.focus_next(cx);
                }
            })
            .track_focus(&self.host)
            .w(px(300.0))
            .h(px(200.0))
            .child(
                scroll_area("wide", &self.scroll)
                    .both_axes((900.0, 900.0), (300.0, 200.0))
                    .child(content),
            )
    }
}

#[gpui::test]
fn the_bars_cover_nothing_that_comes_into_view(cx: &mut TestAppContext) {
    let mut view = ViewTest::open(cx, (400.0, 400.0), |window, cx| {
        let (own, host) = (cx.focus_handle(), cx.focus_handle());
        window.focus(&host, cx);
        let scroll = ScrollHandle::new();
        Wide { own, host, scroll }
    });
    view.press("tab");
    let (area, far) = (view.bounds("wide"), view.bounds("far"));
    assert!(far.left() >= area.left() && far.top() >= area.top());
    // A bar's 10px and the room for the button's ring, and no more.
    assert_eq!(area.right() - far.right(), px(13.0));
    assert_eq!(area.bottom() - far.bottom(), px(13.0));
}

#[gpui::test]
fn a_locked_area_stays(cx: &mut TestAppContext) {
    let mut view = page(cx);
    view.update(|page, _, cx| {
        (page.locked, page.asks) = (true, Some(15));
        cx.notify();
    });
    for _ in 0..12 {
        view.press("tab");
    }
    assert_eq!(down(&view).0, px(0.0));
}

#[test]
fn nearest_is_as_little_as_can_be() {
    let to = |from, to| f32::from(nearest((px(from), px(to)), (px(100.0), px(200.0))));
    assert_eq!(to(100.0, 200.0), 0.0);
    assert_eq!(to(80.0, 110.0), 20.0, "down to the top");
    assert_eq!(to(190.0, 230.0), -30.0, "up to the bottom");
    // What does not fit shows its beginning, wherever it was.
    assert_eq!(to(150.0, 400.0), -50.0);
    assert_eq!(to(50.0, 400.0), 50.0);
}
