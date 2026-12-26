//! What a frame builds at the most, whatever the parts say of their heights.
use gpui::{TestAppContext, px};

use super::FlowState;
use super::tests::{Page, Parts, assert_full, page, state, top_of, wheel};
use crate::testing::ViewTest;

/// How many parts each frame since the last look asked for.
fn asked(parts: &Parts) -> Vec<usize> {
    parts.take_frames().iter().map(Vec::len).collect()
}

#[gpui::test]
fn a_part_that_is_not_as_high_as_it_said_costs_no_others(cx: &mut TestAppContext) {
    // Nobody saw it yet: the view begins in the middle of what it says.
    let parts = Parts::new(500, 20.0);
    parts.say(|key| if key == 0 { 1_000_000.0 } else { 20.0 });
    let mut view = ViewTest::open(cx, (400.0, 400.0), {
        let parts = parts.clone();
        move |_, cx| Page {
            state: FlowState::scrolled(500_000.0),
            ..Page::of(parts, cx.focus_handle())
        }
    });
    assert_eq!(parts.take_frames()[0], (0..11).collect::<Vec<_>>());
    assert_eq!(top_of(&mut view, 1), px(0.0));
    // It was that high, and is so no more.
    let parts = Parts::new(500, 20.0);
    parts.are(|key| if key == 0 { 9_400.0 } else { 20.0 });
    let mut view = page(cx, &parts);
    wheel(&mut view, -9_000.0);
    assert_eq!(top_of(&mut view, 0), px(-9_000.0));
    parts.take_frames();
    parts.are(|_| 20.0);
    view.update(|_, _, cx| cx.notify());
    assert_eq!(asked(&parts), [11]);
    assert_eq!(top_of(&mut view, 1), px(0.0));
    assert_full(&mut view);
}

#[gpui::test]
fn parts_that_say_they_have_no_height_are_not_built(cx: &mut TestAppContext) {
    // What a filter leaves out, between two that it does not.
    let hidden = |key| (1..90_000).contains(&key);
    let parts = Parts::new(90_010, 60.0);
    parts.say(move |key| if hidden(key) { 0.0 } else { 100.0 });
    let mut view = page(cx, &parts);
    assert_eq!(parts.take_frames()[0], [0, 90_000, 90_001, 90_002]);
    assert_eq!(top_of(&mut view, 90_000), px(60.0));
    wheel(&mut view, -90.0);
    wheel(&mut view, 90.0);
    assert!(asked(&parts).iter().all(|asked| *asked <= 5));
    // The filter lets them in.
    parts.say(|_| 100.0);
    parts.edit(|_| {});
    view.update(|_, _, cx| cx.notify());
    assert_eq!(top_of(&mut view, 1), px(60.0));
    assert_full(&mut view);
}

#[gpui::test]
fn a_part_that_turned_out_to_have_none_is_built_when_the_parts_change(cx: &mut TestAppContext) {
    let parts = Parts::new(500, 30.0);
    parts.are(|key| if key % 2 == 0 { 30.0 } else { 0.0 });
    let mut view = page(cx, &parts);
    parts.take_frames();
    let mut next = |change: fn(&mut Page)| {
        view.update(|page, _, cx| {
            change(page);
            cx.notify();
        });
        parts.take_frames()[0].contains(&3)
    };
    assert!(!next(|_| {}));
    assert!(next(|page| page.parts.edit(|_| {})), "another revision");
    assert!(!next(|_| {}));
    assert!(next(|page| page.width = 280.0), "another width");
    parts.are(|_| 30.0);
    parts.edit(|_| {});
    view.update(|_, _, cx| cx.notify());
    assert_eq!(top_of(&mut view, 3), px(90.0));
}

#[gpui::test]
fn many_that_turn_out_to_have_none_take_several_frames(cx: &mut TestAppContext) {
    let parts = Parts::new(5_000, 60.0);
    parts.are(|key| if (1..1_500).contains(&key) { 0.0 } else { 60.0 });
    let mut view = page(cx, &parts);
    // Each of them asks for the next one, by itself.
    for _ in 0..3 {
        view.settle();
    }
    let frames = asked(&parts);
    assert!(frames.len() >= 8, "{frames:?}");
    assert!(frames.iter().all(|asked| *asked <= 203), "{frames:?}");
    assert_eq!(top_of(&mut view, 1_500), px(60.0));
    assert_full(&mut view);
    view.assert_quiet();
}

#[gpui::test]
fn parts_that_are_left_for_later_have_a_limit_too(cx: &mut TestAppContext) {
    for says in [f32::NAN, f32::INFINITY, -1.0, 0.001] {
        let parts = Parts::new(5_000, 60.0);
        parts.say(move |_| says);
        parts.later.borrow_mut().extend(0..5_000);
        let mut view = page(cx, &parts);
        let frames = asked(&parts);
        assert!(frames.iter().all(|asked| *asked <= 203), "{frames:?}");
        view.assert_quiet();
        // Their turn comes, and they are as high as they are.
        parts.later.borrow_mut().clear();
        view.update(|_, _, cx| cx.notify());
        assert_full(&mut view);
        assert!(state(&view).max_scroll().is_finite());
    }
}

/// The host is not to do it, and a frame goes on with the parts that there were when it began.
#[gpui::test]
fn parts_that_come_while_a_frame_is_drawn_are_for_the_next(cx: &mut TestAppContext) {
    let parts = Parts::new(3, 30.0);
    let mut view = page(cx, &parts);
    parts.take_frames();
    parts.comes.set(1_000);
    view.update(|_, _, cx| cx.notify());
    assert_eq!(parts.take_frames(), [[0, 1, 2]]);
    assert_eq!(state(&view).total(), 3);
    view.update(|_, _, cx| cx.notify());
    assert_eq!(state(&view).total(), 1_003);
    assert_full(&mut view);
}
