//! The place that a flow has: its width and its height.
use gpui::{TestAppContext, px};

use super::tests::{Page, Parts, assert_full, go_to, page, state, top_of, wheel};

#[gpui::test]
fn another_width_keeps_what_a_person_reads(cx: &mut TestAppContext) {
    let parts = Parts::new(500, 100.0);
    parts.are(|_| 400.0);
    let mut view = page(cx, &parts);
    go_to(&mut view, 40);
    wheel(&mut view, -300.0);
    assert_eq!(top_of(&mut view, 40), px(-300.0));
    parts.heights.take();
    // Half as wide, and twice as high: three quarters of it are above the view, before and after.
    view.update(|page, _, cx| {
        page.width = 150.0;
        page.parts.are(|_| 800.0);
        cx.notify();
    });
    assert_eq!(top_of(&mut view, 40), px(-600.0));
    assert_full(&mut view);
    // Parts 0, 40 and 41 were built, and their old heights stand for them until they show again.
    let below = state(&view).max_scroll();
    assert_eq!(below, 497.0 * 100.0 + 2.0 * 400.0 + 800.0 - 200.0);
    assert_eq!(parts.heights.take(), 497, "of each that was never built");
}

/// A change of the parts or of the width reads each of them once, also where the layout asks first how
/// high they are.
#[gpui::test]
fn a_change_reads_each_part_once(cx: &mut TestAppContext) {
    let parts = Parts::new(500, 30.0);
    let mut view = page(cx, &parts);
    let changes: [fn(&mut Page); 6] = [
        |page| page.width = 280.0,
        |page| page.parts.edit(|keys| keys.push(500)),
        |page| page.height = None,
        |page| page.width = 300.0,
        // Not whole pixels of the window, as a layout asks and a frame does not get them.
        |page| page.width = 0.7013,
        |page| page.parts.edit(|keys| keys.push(501)),
    ];
    for (at, change) in changes.into_iter().enumerate() {
        parts.asked_keys.take();
        parts.heights.take();
        view.update(|page, _, cx| {
            change(page);
            cx.notify();
        });
        let (keys, heights) = (parts.asked_keys.take(), parts.heights.take());
        // One key for each, and some for those in view.
        assert!(keys < 502 + 60, "change {at}: {keys}");
        assert!(heights <= 502, "change {at}: {heights}");
        assert_full(&mut view);
    }
    // At rest none is read again.
    view.update(|_, _, cx| cx.notify());
    assert!(parts.asked_keys.take() < 60);
    assert_eq!(parts.heights.take(), 0);
}

#[gpui::test]
fn a_place_as_high_as_the_parts_may_have_any_width(cx: &mut TestAppContext) {
    let parts = Parts::new(3, 40.0);
    let mut view = page(cx, &parts);
    view.update(|page, _, cx| {
        (page.width, page.height) = (0.6257, None);
        cx.notify();
    });
    assert_eq!(view.bounds("items").size.height, px(120.0));
    parts.are(|key| if key == 1 { 60.0 } else { 40.0 });
    view.update(|_, _, cx| cx.notify());
    assert_eq!(view.bounds("items").size.height, px(140.0));
    view.assert_quiet();
}

#[gpui::test]
fn a_place_without_a_height_is_as_high_as_the_parts(cx: &mut TestAppContext) {
    let parts = Parts::new(3, 40.0);
    let mut view = page(cx, &parts);
    view.update(|page, _, cx| {
        page.height = None;
        cx.notify();
    });
    assert_eq!(view.bounds("items").size.height, px(120.0));
    // One of them gets higher by itself.
    parts.are(|key| if key == 1 { 60.0 } else { 40.0 });
    view.update(|_, _, cx| cx.notify());
    assert_eq!(view.bounds("items").size.height, px(140.0));
    // Lower, too: then nothing scrolls that could tell.
    parts.are(|key| if key == 1 { 60.0 } else { 30.0 });
    view.update(|_, _, cx| cx.notify());
    assert_eq!(view.bounds("items").size.height, px(120.0));
    parts.are(|key| if key == 1 { 60.0 } else { 40.0 });
    // Past the room there is, it scrolls.
    parts.edit(|keys| keys.extend(10..20));
    view.update(|_, _, cx| cx.notify());
    assert_eq!(view.bounds("items").size.height, px(200.0));
    assert!(state(&view).max_scroll() > 0.0);
    parts.edit(|keys| keys.truncate(2));
    view.update(|_, _, cx| cx.notify());
    assert_eq!(view.bounds("items").size.height, px(100.0));
    // Those that say more than there is room for, and are lower than that.
    parts.edit(|keys| *keys = vec![50, 51, 52]);
    view.update(|_, _, cx| cx.notify());
    assert_eq!(view.bounds("items").size.height, px(120.0));
}

#[gpui::test]
fn a_view_that_closes_is_as_it_was_when_it_opens(cx: &mut TestAppContext) {
    let parts = Parts::new(500, 30.0);
    let mut view = page(cx, &parts);
    go_to(&mut view, 40);
    wheel(&mut view, -5.0);
    let top = state(&view).scroll_top();
    parts.take_frames();
    for height in [0.0, 200.0] {
        view.update(|page, _, cx| {
            page.height = Some(height);
            cx.notify();
        });
        assert_eq!(state(&view).scroll_top(), top);
        // Nobody sees a part of a view that is closed.
        assert_eq!(parts.take_frames().is_empty(), height == 0.0);
    }
    assert_eq!(top_of(&mut view, 40), px(-5.0));
}
