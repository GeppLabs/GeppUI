//! The start and the end of a flow: who goes there comes there, and a program can stay there.
use gpui::{Modifiers, Pixels, TestAppContext, point, px};

use super::FlowState;
use super::tests::{Page, Parts, assert_full, page, state, top_of, wheel};
use crate::list::ScrollTo;
use crate::scrollbar::ScrollTarget;
use crate::testing::ViewTest;

/// Drags the thumb of a view that is at its start, or near it, to this height in the window.
fn drag(view: &mut ViewTest<Page>, to: Pixels) {
    let bar = view.bounds("items");
    let from = point(bar.right() - px(7.0), bar.top() + px(20.0));
    let (cx, held) = (view.cx(), gpui::MouseButton::Left);
    cx.simulate_mouse_down(from, held, Modifiers::none());
    cx.simulate_mouse_move(point(from.x, to), held, Modifiers::none());
    cx.simulate_mouse_up(point(from.x, to), held, Modifiers::none());
    view.settle();
}

#[gpui::test]
fn the_end_is_the_end(cx: &mut TestAppContext) {
    // They say 100px and are 250, so the end is much farther than it seems.
    let at_the_end = |view: &mut ViewTest<Page>| {
        assert_eq!(top_of(view, 499), px(-50.0));
        let state = state(view);
        assert!((state.scroll_top() - state.max_scroll()).abs() < 0.01);
    };
    let mut view = page(cx, &Parts::new(500, 250.0));
    view.update(|page, window, cx| window.focus(&page.focus, cx));
    view.press("end");
    at_the_end(&mut view);
    view.press("home");
    assert_eq!(top_of(&mut view, 0), px(0.0));
    assert_eq!(state(&view).scroll_top(), 0.0);
    // The thumb, in one that was never there.
    let mut view = page(cx, &Parts::new(500, 250.0));
    let bar = view.bounds("items");
    drag(&mut view, bar.bottom() + px(50.0));
    at_the_end(&mut view);
}

#[gpui::test]
fn the_start_is_the_start(cx: &mut TestAppContext) {
    let parts = Parts::new(500, 250.0);
    let mut view = page(cx, &parts);
    view.update(|page, window, cx| window.focus(&page.focus, cx));
    let mut new = 1_000;
    let mut one_comes_above = |view: &mut ViewTest<Page>| {
        // It says 100px and is 250, so the view is farther from the start than it seems.
        new += 1;
        parts.edit(|keys| keys.insert(0, new));
        view.update(|_, _, cx| cx.notify());
        assert_eq!(state(view).scroll_top(), 100.0);
        new
    };
    let first = one_comes_above(&mut view);
    view.press("home");
    assert_eq!(top_of(&mut view, first), px(0.0));
    let first = one_comes_above(&mut view);
    let bar = view.bounds("items");
    drag(&mut view, bar.top() - px(50.0));
    assert_eq!(top_of(&mut view, first), px(0.0));
}

/// A conversation: what comes at the end shows, for as long as the person is there.
#[gpui::test]
fn a_program_can_stay_at_the_end(cx: &mut TestAppContext) {
    let parts = Parts::new(500, 60.0);
    let mut view = page(cx, &parts);
    assert!(!state(&view).is_at_end());
    view.update(|page, _, cx| {
        page.stays_at_end = true;
        page.state.scroll_to_end();
        assert!(page.state.is_at_end(), "it goes there");
        cx.notify();
    });
    assert_eq!(top_of(&mut view, 499), px(140.0));
    parts.take_frames();
    // One comes, and then the last one gets higher as it is written.
    parts.edit(|keys| keys.push(600));
    view.update(|_, _, cx| cx.notify());
    assert_eq!(top_of(&mut view, 600), px(140.0));
    for height in [90.0, 250.0] {
        parts.are(move |key| if key == 600 { height } else { 60.0 });
        view.update(|_, _, cx| cx.notify());
        assert_eq!(top_of(&mut view, 600), px(200.0 - height));
        assert_full(&mut view);
    }
    assert_eq!(parts.take_frames().len(), 3, "a frame for each");
    view.assert_quiet();
    // The person reads something above, and it stays.
    wheel(&mut view, 400.0);
    assert!(!state(&view).is_at_end());
    let top = top_of(&mut view, 498);
    parts.edit(|keys| keys.push(601));
    view.update(|_, _, cx| cx.notify());
    assert_eq!(top_of(&mut view, 498), top);
    // Less than a pixel from it is there.
    wheel(&mut view, -9_000.0);
    wheel(&mut view, 0.5);
    assert!(state(&view).is_at_end());
    wheel(&mut view, 1.0);
    assert!(!state(&view).is_at_end());
    view.update(|page, _, cx| {
        page.state.scroll_to_start();
        cx.notify();
    });
    assert_eq!(top_of(&mut view, 0), px(0.0));
}

/// What comes at the start is seen there, for as long as the person is there too.
#[gpui::test]
fn a_program_can_stay_at_the_start(cx: &mut TestAppContext) {
    // Before the first frame.
    let (new, back) = (FlowState::new(), FlowState::scrolled(80.0));
    assert!(new.is_at_start() && !new.is_at_end());
    assert!(!back.is_at_start() && !back.is_at_end());
    let parts = Parts::new(500, 60.0);
    let mut view = page(cx, &parts);
    assert!(state(&view).is_at_start());
    let comes = |view: &mut ViewTest<Page>, key: u64| {
        parts.take_frames();
        parts.edit(|keys| keys.insert(0, key));
        view.update(|_, _, cx| cx.notify());
        assert_eq!(parts.take_frames().len(), 1);
    };
    // Without that, what is in view stays where it is.
    comes(&mut view, 600);
    assert_eq!(top_of(&mut view, 0), px(0.0));
    assert!(!state(&view).is_at_start());
    view.update(|page, _, cx| {
        page.stays_at_start = true;
        page.state.scroll_to_start();
        assert!(page.state.is_at_start(), "it goes there");
        cx.notify();
    });
    comes(&mut view, 601);
    assert_eq!(top_of(&mut view, 601), px(0.0));
    view.assert_quiet();
    // The person reads something below, and it stays.
    wheel(&mut view, -1.0);
    assert!(!state(&view).is_at_start());
    let top = top_of(&mut view, 600);
    comes(&mut view, 602);
    assert_eq!(top_of(&mut view, 600), top);
    // Who begins to leave it is not held, and who goes to the end is not there either.
    wheel(&mut view, 9_000.0);
    assert!(state(&view).is_at_start());
    wheel(&mut view, -0.25);
    assert!(!state(&view).is_at_start());
    wheel(&mut view, 9_000.0);
    view.update(|page, _, cx| {
        page.state.scroll_to_end();
        assert!(!page.state.is_at_start());
        cx.notify();
    });
    assert_eq!(top_of(&mut view, 499), px(140.0));
}

/// Two parts in a view with room for three are at both ends. The program asks for the end first, so it
/// follows that.
#[gpui::test]
fn a_flow_that_is_lower_than_its_view_follows_the_end_that_is_asked_first(cx: &mut TestAppContext) {
    let parts = Parts::new(2, 60.0);
    let mut view = page(cx, &parts);
    assert!(state(&view).is_at_start() && state(&view).is_at_end());
    view.update(|page, _, cx| {
        (page.stays_at_start, page.stays_at_end) = (true, true);
        cx.notify();
    });
    assert_eq!(top_of(&mut view, 0), px(0.0));
    for last in [2, 3, 4] {
        parts.edit(|keys| keys.push(last));
        view.update(|_, _, cx| cx.notify());
        let bottom = top_of(&mut view, last) + px(60.0);
        assert_eq!(bottom, px(200.0).min(px(60.0 * (last as f32 + 1.0))));
    }
    assert!(!state(&view).is_at_start() && state(&view).is_at_end());
    view.assert_quiet();
}

#[gpui::test]
fn what_was_not_drawn_is_not_at_its_end(cx: &mut TestAppContext) {
    assert!(!FlowState::new().is_at_end());
    // All of it is in view.
    let view = page(cx, &Parts::new(2, 60.0));
    assert!(state(&view).is_at_end());
}

/// The last thing that was asked for before a frame is what the frame does.
#[gpui::test]
fn a_newer_scroll_wins(cx: &mut TestAppContext) {
    let mut view = page(cx, &Parts::new(500, 100.0));
    let mut after = |ask: fn(&FlowState)| {
        view.update(|page, _, cx| {
            ask(&page.state);
            cx.notify();
        });
        state(&view).scroll_top()
    };
    // A thumb that was dragged to the end and back within a frame.
    let back = after(|own| {
        own.scroll_to_end();
        own.set_offset(point(px(0.0), px(-1_230.0)));
    });
    assert_eq!(back, 1_230.0);
    let on = after(|own| {
        own.scroll_to(300, ScrollTo::Top);
        own.scroll_by(px(20.0));
    });
    assert_eq!(on, 1_250.0);
    // A wheel that goes sideways moves nothing here, and nothing is newer for it.
    let there = after(|own| {
        own.scroll_to(300, ScrollTo::Top);
        own.scroll_by(px(0.0));
    });
    assert_eq!(there, 30_000.0);
    let end = after(|own| {
        own.scroll_by(px(20.0));
        own.scroll_to_end();
    });
    assert_eq!(end, 500.0 * 100.0 - 200.0);
}
