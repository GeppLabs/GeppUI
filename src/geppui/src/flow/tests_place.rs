//! The place that a flow has: its width and its height.
use gpui::{Pixels, TestAppContext, px};

use super::tests::{Page, Parts, assert_full, go_to, page, state, top_of, wheel};
use crate::PartKey;
use crate::testing::ViewTest;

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

#[gpui::test]
fn a_part_without_a_height_takes_none(cx: &mut TestAppContext) {
    let parts = Parts::new(500, 30.0);
    parts.are(|key| if key % 2 == 0 { 30.0 } else { 0.0 });
    let mut view = page(cx, &parts);
    assert_eq!(top_of(&mut view, 12), px(180.0));
    for _ in 0..5 {
        wheel(&mut view, -7.0);
    }
    assert_eq!(top_of(&mut view, 12), px(145.0));
    assert_full(&mut view);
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

/// Each part in view that is there is on whole pixels of the screen, and right below the one before it
/// unless one between them was left for later. Where the last one ends.
#[track_caller]
fn assert_on_pixels(view: &mut ViewTest<Page>, scale: f32, what: &str) -> Pixels {
    let seen = state(view).visible_range();
    let keys: Vec<_> = view.read(|page, _| page.parts.keys.borrow()[seen].to_vec());
    let mut end = None;
    for key in keys {
        if !view.exists(&format!("part-{key}")) {
            // One without a height is not built, and takes nothing between the two around it.
            end = end.filter(|_| !view.read(|page, _| page.parts.later.borrow().contains(&key)));
            continue;
        }
        let own = view.bounds(&format!("part-{key}"));
        let top = f32::from(own.top()) * scale;
        assert!(
            (top - top.round()).abs() < 0.01,
            "{what}: {key} is at {top} of the screen"
        );
        let between = end.map_or(0.0, |end| f32::from(own.top() - end) * scale);
        assert!(between.abs() < 0.01, "{what}: {between} above {key}");
        end = Some(own.bottom());
    }
    end.expect("the last one is there")
}

/// What is not built is as high as the program says: 21px are 31.5 of the screen at 150%.
fn at_scale(cx: &mut TestAppContext, count: usize, scale: f32) -> ViewTest<Page> {
    let parts = Parts::new(count, 30.0);
    parts.say(|_| 21.0);
    scaled(page(cx, &parts), scale)
}

fn scaled(mut view: ViewTest<Page>, scale: f32) -> ViewTest<Page> {
    view.cx().simulate_scale_factor_change(scale);
    view.settle();
    view
}

/// Shows the end of the flow, and checks that it is there to the pixel.
#[track_caller]
fn assert_ends(view: &mut ViewTest<Page>, scale: f32, what: &str) {
    view.update(|page, _, cx| {
        page.state.scroll_to_end();
        cx.notify();
    });
    view.settle();
    let end = assert_on_pixels(view, scale, what);
    let away = f32::from(view.bounds("items").bottom() - end) * scale;
    assert!(away.abs() < 0.01, "{what}: the end is {away} away");
    view.assert_quiet();
}

/// A part that is held far above is on a pixel of its own, and those in view are as without it: also in
/// one group with it, and when the flow stays at its end.
#[gpui::test]
fn a_part_held_out_of_view_moves_nothing_in_it(cx: &mut TestAppContext) {
    for (scale, grouped) in [(1.25, false), (1.25, true), (1.5, false), (1.5, true)] {
        // One of them has a half of a pixel between the two.
        for count in [40, 41, 42, 43] {
            for news in [None, Some(0)] {
                let mut view = at_scale(cx, count, scale);
                view.update(|page, _, cx| {
                    (page.held, page.news) = (Some(3), news);
                    if grouped {
                        *page.parts.within.borrow_mut() = Box::new(|_| vec![7]);
                    }
                    cx.notify();
                });
                let what = format!("{count} at {scale}, {grouped}, {news:?}");
                assert_ends(&mut view, scale, &what);
                assert!(view.exists("part-3"), "{what}");
                // Away from the end, by a part of a pixel too.
                for by in [70.0, 0.4, 0.3] {
                    wheel(&mut view, by);
                    assert_on_pixels(&mut view, scale, &what);
                }
            }
        }
    }
}

/// A part that is left for later has a height that the program says, in the middle of the view.
#[gpui::test]
fn below_a_part_left_for_later_the_others_are_on_pixels(cx: &mut TestAppContext) {
    for scale in [1.25, 1.5] {
        for grouped in [false, true] {
            let mut view = at_scale(cx, 40, scale);
            view.update(|page, _, cx| {
                page.parts.later.borrow_mut().insert(37);
                if grouped {
                    *page.parts.within.borrow_mut() = Box::new(|_| vec![7]);
                }
                cx.notify();
            });
            assert_ends(&mut view, scale, &format!("{scale}, {grouped}"));
            assert!(!view.exists("part-37"));
        }
    }
}

/// A part without a height is not built, and the two around it touch: also where only the frame that
/// builds it finds that out.
#[gpui::test]
fn around_a_part_without_a_height_the_others_touch(cx: &mut TestAppContext) {
    for scale in [1.0, 1.5] {
        for says_so in [true, false] {
            let parts = Parts::new(200, 30.0);
            let high = |key: PartKey| [30.0, 0.0, 9.0, 0.0, 0.0][key as usize % 5];
            parts.are(high);
            if says_so {
                parts.say(high);
            }
            let mut view = scaled(page(cx, &parts), scale);
            let what = format!("{scale}, {says_so}");
            for step in 0..50 {
                wheel(&mut view, -0.5 / scale);
                let end = assert_on_pixels(&mut view, scale, &format!("{step} at {what}"));
                // And the next frame has them where this one has.
                view.update(|_, _, cx| cx.notify());
                let again = assert_on_pixels(&mut view, scale, &what);
                assert_eq!(again, end, "{step} at {what}");
            }
        }
    }
}

/// Each goes to the pixel next to it where it is between two, and all of them to the same side.
#[gpui::test]
fn a_scroll_of_half_a_pixel_parts_no_two(cx: &mut TestAppContext) {
    for scale in [1.0, 1.25, 1.5, 1.75] {
        let parts = Parts::new(200, 30.0);
        parts.are(|key| 7.0 + (key % 7) as f32 * 1.3);
        let mut view = scaled(page(cx, &parts), scale);
        for step in 0..60 {
            wheel(&mut view, -0.5 / scale);
            assert_on_pixels(&mut view, scale, &format!("{step} at {scale}"));
        }
    }
}
