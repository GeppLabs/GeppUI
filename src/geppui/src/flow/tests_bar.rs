//! The room of the bar, in a flow that gives it some only as it needs it: at 300px a part is 285px
//! wide beside it.
use gpui::{TestAppContext, px};

use super::tests::{Page, Parts, page, state};
use crate::scrollbar::ScrollTarget;

#[gpui::test]
fn the_bar_comes_by_itself_and_the_flow_rests(cx: &mut TestAppContext) {
    let parts = Parts::new(3, 40.0);
    let mut view = page(cx, &parts);
    assert_eq!(view.bounds("part-0").size.width, px(300.0));
    view.assert_quiet();
    parts.edit(|keys| keys.extend(10..20));
    view.update(|_, _, cx| cx.notify());
    assert_eq!(view.bounds("part-0").size.width, px(285.0));
    view.assert_quiet();
}

/// A picture as wide as the flow, that is too high for the view without the bar and not beside it:
/// the bar has its room, and the flow is at rest.
#[gpui::test]
fn a_bar_does_not_come_and_go(cx: &mut TestAppContext) {
    for limit in [Some(200.0), None] {
        let parts = Parts::new(1, 0.0);
        parts.ratio.set(Some(300.0 / 204.0));
        let mut view = page(cx, &parts);
        let mut width = |change: fn(&mut Page), what: &str| {
            view.update(|page, _, cx| {
                page.height = limit;
                change(page);
                cx.notify();
            });
            view.assert_quiet();
            // Another draw changes nothing.
            let width = view.bounds("part-0").size.width;
            view.update(|_, _, cx| cx.notify());
            assert_eq!(view.bounds("part-0").size.width, width, "{what}");
            width
        };
        assert_eq!(width(|_| {}, "beside the bar"), px(285.0));
        // Beside the bar it would be higher than the picture was: in another place that says nothing.
        let another = |page: &mut Page| {
            page.width = 290.0;
            page.parts.ratio.set(None);
            page.parts.are(|_| 198.0);
        };
        assert_eq!(width(another, "another place"), px(290.0));
        let picture = |page: &mut Page| {
            page.width = 280.0;
            page.parts.ratio.set(Some(300.0 / 204.0));
        };
        assert_eq!(width(picture, "it fits"), px(280.0));
        assert_eq!(width(|page| page.width = 310.0, "no more"), px(295.0));
        let lower = |page: &mut Page| {
            page.parts.ratio.set(Some(2.0));
            page.parts.edit(|keys| keys[0] = 7);
        };
        view.update(|page, _, cx| {
            lower(page);
            cx.notify();
        });
        view.assert_quiet();
        assert_eq!(view.bounds("part-7").size.width, px(310.0), "lower parts");
    }
}

/// What changes beside the bar keeps it, without a frame in which it is gone: also when the parts
/// change in the very frame that has it first, and in each one after that.
#[gpui::test]
fn a_bar_stays_while_the_parts_change(cx: &mut TestAppContext) {
    let parts = Parts::new(1, 0.0);
    parts.ratio.set(Some(2.0));
    let mut view = page(cx, &parts);
    assert_eq!(view.bounds("part-0").size.width, px(300.0));
    parts.take_frames();
    view.update(|page, _, cx| {
        page.edits = true;
        page.parts.ratio.set(Some(300.0 / 204.0));
        cx.notify();
    });
    assert_eq!(view.bounds("part-0").size.width, px(285.0));
    // One without it, one with it, and one since a place that goes by the parts would be lower now.
    assert_eq!(parts.take_frames().len(), 3);
    for _ in 0..4 {
        view.update(|_, _, cx| cx.notify());
        assert_eq!(parts.take_frames().len(), 1);
        assert_eq!(view.bounds("part-0").size.width, px(285.0));
    }
}

/// Parts that get lower by themselves, and fewer of them, need no bar, and no revision says so.
#[gpui::test]
fn a_bar_goes_with_what_needed_it(cx: &mut TestAppContext) {
    let parts = Parts::new(3, 100.0);
    let mut view = page(cx, &parts);
    assert_eq!(view.bounds("part-0").size.width, px(285.0));
    parts.are(|_| 40.0);
    view.update(|_, _, cx| cx.notify());
    assert_eq!(view.bounds("part-0").size.width, px(300.0), "lower");
    view.assert_quiet();
    parts.edit_silently(|keys| keys.extend(10..20));
    view.update(|_, _, cx| cx.notify());
    assert_eq!(view.bounds("part-0").size.width, px(285.0), "more");
    parts.edit_silently(|keys| keys.truncate(2));
    view.update(|_, _, cx| cx.notify());
    assert_eq!(view.bounds("part-0").size.width, px(300.0), "fewer");
    view.assert_quiet();
}

/// What needed the bar before the program gave it its room says nothing of what needs it after that:
/// parts that fit without it have none, though they are no lower than those beside it were.
#[gpui::test]
fn a_bar_that_is_always_there_leaves_no_trace(cx: &mut TestAppContext) {
    let parts = Parts::new(1, 0.0);
    parts.ratio.set(Some(300.0 / 204.0));
    let mut view = page(cx, &parts);
    let mut width = |keeps_bar: bool| {
        view.update(|page, _, cx| {
            page.keeps_bar = keeps_bar;
            cx.notify();
        });
        view.assert_quiet();
        view.bounds("part-0").size.width
    };
    assert_eq!(width(false), px(285.0), "they need it");
    parts.ratio.set(None);
    parts.are(|_| 196.0);
    assert_eq!(width(false), px(285.0), "they may need it still");
    assert_eq!(width(true), px(285.0));
    assert_eq!(width(false), px(300.0), "they do not");
}

/// What the first of them takes the parts to be would bring a bar that nothing needs, and nothing
/// would get lower beside it.
#[gpui::test]
fn frames_that_go_on_say_nothing_of_the_bar(cx: &mut TestAppContext) {
    let parts = Parts::new(1_502, 60.0);
    parts.say(|_| 60.0);
    parts.are(|key| if key < 1_500 { 0.0 } else { 60.0 });
    let mut view = page(cx, &parts);
    for _ in 0..4 {
        view.settle();
    }
    assert_eq!(view.bounds("part-1500").size.width, px(300.0));
    assert_eq!(state(&view).max_scroll(), 0.0);
    view.assert_quiet();
}

/// A place that is as high as the parts grows after them, and no frame in between has a bar.
#[gpui::test]
fn a_place_that_grows_brings_no_bar(cx: &mut TestAppContext) {
    let parts = Parts::new(1, 120.0);
    let mut view = page(cx, &parts);
    view.update(|page, _, cx| {
        page.height = None;
        cx.notify();
    });
    parts.take_frames();
    parts.are(|_| 180.0);
    view.update(|_, _, cx| cx.notify());
    assert_eq!(parts.take_frames().len(), 2);
    assert_eq!(view.bounds("items").size.height, px(180.0));
    view.assert_quiet();
}

#[gpui::test]
fn a_place_that_may_be_higher_needs_no_bar(cx: &mut TestAppContext) {
    let parts = Parts::new(1, 200.0);
    let mut view = page(cx, &parts);
    let mut width = |most: f32| {
        view.update(|page, _, cx| {
            (page.height, page.most) = (None, most);
            cx.notify();
        });
        view.assert_quiet();
        view.bounds("part-0").size.width
    };
    let widths = [100.0, 150.0, 300.0, 100.0].map(&mut width);
    assert_eq!(widths, [285.0, 285.0, 300.0, 285.0].map(px));
}

/// The room comes by what parts are taken to be, as they are left for later, and goes when they turn
/// out to be lower.
#[gpui::test]
fn a_bar_does_not_wait_for_the_parts(cx: &mut TestAppContext) {
    let parts = Parts::new(3, 40.0);
    parts.later.borrow_mut().extend([1, 2]);
    let mut view = page(cx, &parts);
    assert_eq!(view.bounds("part-0").size.width, px(285.0));
    view.assert_quiet();
    parts.later.borrow_mut().clear();
    view.update(|_, _, cx| cx.notify());
    assert_eq!(view.bounds("part-0").size.width, px(300.0));
    view.assert_quiet();
}

/// A program that leaves a part for the next frame at each new width, as the bar comes and goes too:
/// whatever the part is taken to be, the flow comes to rest. While the program tells of other parts in
/// every draw as well, the bar may go on coming and going, but no longer than that.
#[gpui::test]
fn a_part_that_comes_late_at_each_width_lets_the_flow_rest(cx: &mut TestAppContext) {
    // The picture that fits only beside the bar, and one that turns out to have no height.
    for (ratio, width) in [(Some(300.0 / 204.0), 285.0), (None, 300.0)] {
        for (says, edits) in [(100.0, false), (300.0, false), (100.0, true), (300.0, true)] {
            let parts = Parts::new(1, 0.0);
            parts.ratio.set(ratio);
            parts.say(move |_| says);
            parts.later.borrow_mut().insert(0);
            let mut view = page(cx, &parts);
            *parts.late.borrow_mut() = Some((state(&view), px(0.0)));
            parts.later.borrow_mut().clear();
            for edits in [edits, false] {
                view.update(|page, _, cx| {
                    page.edits = edits;
                    cx.notify();
                });
                for _ in 0..3 {
                    view.settle();
                }
            }
            view.assert_quiet();
            let has = state(&view).viewport().size.width;
            assert_eq!(has, px(width), "{ratio:?}, taken to be {says} high");
            assert_eq!(state(&view).max_scroll(), 0.0);
        }
    }
}
