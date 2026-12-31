//! When the answer that gives something is taken from a press, and what starts its wait again.
use std::time::Duration;

use gpui::{
    InputEvent, Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, TestAppContext,
    accesskit::Live, px, size,
};

use super::tests::{NOT_YET, Page, WAIT, asked, centre, is_open, noted, page, set};
use crate::automation::said;
use crate::testing::ViewTest;

const NONE: [&str; 0] = [];

/// Presses `button` over `id` and lets it go, with the pointer brought there in no other way.
pub(super) fn presses(view: &mut ViewTest<Page>, id: &str, button: MouseButton) {
    let at = centre(view, id);
    view.cx().simulate_mouse_down(at, button, Modifiers::none());
    view.cx().simulate_mouse_up(at, button, Modifiers::none());
    view.settle();
}

/// The answer is not taken now, and it is a whole wait after that.
#[track_caller]
pub(super) fn waits_again(view: &mut ViewTest<Page>) {
    view.advance(NOT_YET);
    view.click("ask-accept");
    assert_eq!(noted(view), NONE, "the wait began before");
    view.advance(WAIT);
    view.click("ask-accept");
    assert_eq!(noted(view), ["ask yes"]);
    assert!(!view.exists("ask"));
}

#[gpui::test]
fn the_answer_is_taken_when_its_second_is_over(cx: &mut TestAppContext) {
    let mut view = asked(cx);
    view.click("ask-accept");
    assert_eq!(noted(&view), NONE);
    // That press started it again.
    waits_again(&mut view);
}

#[gpui::test]
fn the_press_begins_when_the_second_is_over(cx: &mut TestAppContext) {
    let mut view = asked(cx);
    view.advance(NOT_YET);
    let at = centre(&mut view, "ask-accept");
    let (left, none) = (MouseButton::Left, Modifiers::none());
    view.cx().simulate_mouse_down(at, left, none);
    view.advance(WAIT * 2);
    view.cx().simulate_mouse_up(at, left, none);
    view.settle();
    assert_eq!(noted(&view), NONE, "it was held until the end");
    // One that began after it may last.
    view.advance(WAIT);
    view.cx().simulate_mouse_down(at, left, none);
    view.advance(NOT_YET);
    view.cx().simulate_mouse_up(at, left, none);
    view.settle();
    assert_eq!(noted(&view), ["ask yes"]);
}

#[gpui::test]
fn a_press_of_any_button_anywhere_starts_the_second_again(cx: &mut TestAppContext) {
    let mut view = asked(cx);
    let buttons = [MouseButton::Left, MouseButton::Right, MouseButton::Middle];
    for button in buttons {
        for id in ["ask-fact-0", "behind"] {
            view.advance(NOT_YET);
            presses(&mut view, id, button);
        }
    }
    assert_eq!(noted(&view), NONE);
    waits_again(&mut view);
}

/// None of this is a word of the person, and a question that it held back could not be answered.
#[gpui::test]
fn a_pointer_a_frame_and_a_change_behind_do_not_start_it_again(cx: &mut TestAppContext) {
    let mut view = asked(cx);
    let renders = view.read(|page, _| page.renders.clone());
    renders.take();
    for (at, id) in ["ask-fact-0", "ask-refuse", "behind", "ask-accept"]
        .into_iter()
        .cycle()
        .take(10)
        .enumerate()
    {
        view.hover(id);
        view.advance(WAIT / 10);
        set(&mut view, |page| page.asks_on_click = at % 2 == 0);
    }
    assert!(renders.take() >= 20);
    view.click("ask-accept");
    assert_eq!(noted(&view), ["ask yes"]);
}

#[gpui::test]
fn a_button_that_comes_to_another_place_waits_again(cx: &mut TestAppContext) {
    let mut view = asked(cx);
    view.advance(WAIT);
    set(&mut view, |page| page.facts = 3);
    waits_again(&mut view);
    // So does one that the window moves.
    set(&mut view, |page| page.asks.push("ask"));
    view.advance(WAIT);
    assert!(is_open(&mut view));
    view.cx().simulate_resize(size(px(700.0), px(600.0)));
    view.settle();
    assert!(!is_open(&mut view), "it looks like it");
    waits_again(&mut view);
}

/// Another choice by the program's own number: also when no press or key of now made it.
#[gpui::test]
fn another_choice_waits_again(cx: &mut TestAppContext) {
    let mut view = asked(cx);
    view.advance(WAIT);
    set(&mut view, |page| page.revision += 1);
    waits_again(&mut view);
    // It came to be while the answer was being pressed.
    set(&mut view, |page| page.asks.push("ask"));
    view.advance(WAIT);
    let at = centre(&mut view, "ask-accept");
    let (left, none) = (MouseButton::Left, Modifiers::none());
    view.cx().simulate_mouse_down(at, left, none);
    set(&mut view, |page| page.revision += 1);
    view.cx().simulate_mouse_up(at, left, none);
    view.settle();
    assert_eq!(noted(&view), NONE);
}

#[gpui::test]
fn the_window_has_to_be_the_active_one(cx: &mut TestAppContext) {
    let mut view = asked(cx);
    view.advance(WAIT);
    view.deactivate();
    view.click("ask-accept");
    view.advance(WAIT * 5);
    view.click("ask-accept");
    assert_eq!(noted(&view), NONE);
    view.assert_quiet();
    view.activate();
    waits_again(&mut view);
}

#[gpui::test]
fn a_question_in_a_window_behind_waits_for_the_person(cx: &mut TestAppContext) {
    let mut view = page(cx);
    view.deactivate();
    set(&mut view, |page| page.asks.push("ask"));
    view.advance(WAIT * 5);
    view.assert_quiet();
    view.activate();
    waits_again(&mut view);
}

/// The second click finds a question that the first one asked, or one that comes in its place.
#[gpui::test]
fn the_second_press_of_a_double_click_is_no_answer(cx: &mut TestAppContext) {
    let mut view = asked(cx);
    set(&mut view, |page| page.stays = true);
    view.advance(WAIT);
    view.click("ask-accept");
    view.click("ask-accept");
    assert_eq!(noted(&view), ["ask yes"]);
}

/// Two buttons of the pointer, the left one held on the answer from before the end of its second.
#[gpui::test]
fn no_other_button_makes_a_press_of_before_an_answer(cx: &mut TestAppContext) {
    for lets_go_first in [true, false] {
        for other in [MouseButton::Right, MouseButton::Middle] {
            let mut view = asked(cx);
            let (left, none) = (MouseButton::Left, Modifiers::none());
            view.advance(WAIT / 5);
            let at = centre(&mut view, "ask-accept");
            view.cx().simulate_mouse_down(at, left, none);
            view.settle();
            view.advance(WAIT);
            view.cx().simulate_mouse_down(at, other, none);
            let order = if lets_go_first {
                [left, other]
            } else {
                [other, left]
            };
            for button in order {
                view.cx().simulate_mouse_up(at, button, none);
            }
            view.settle();
            assert_eq!(noted(&view), NONE);
            waits_again(&mut view);
        }
    }
}

/// How a button of the pointer goes up, and what the window hears of it.
type Goes<'a> = &'a dyn Fn(&mut ViewTest<Page>);

/// The left button is an answer when no other one is down, as far as the window was told.
#[gpui::test]
fn the_left_button_answers_alone(cx: &mut TestAppContext) {
    let (left, right, none) = (MouseButton::Left, MouseButton::Right, Modifiers::none());
    let mut view = asked(cx);
    let aside = centre(&mut view, "ask-fact-0");
    // It goes up here, or somewhere else: then the pointer comes back without it, or the person turns
    // to the window again.
    let ways: [Goes<'_>; 3] = [
        &|view| view.cx().simulate_mouse_up(aside, right, none),
        &|view| view.hover("ask-fact-0"),
        &|view| {
            view.deactivate();
            view.activate();
        },
    ];
    for goes_up in ways {
        view.cx().simulate_mouse_down(aside, right, none);
        view.settle();
        view.advance(WAIT);
        presses(&mut view, "ask-accept", left);
        assert_eq!(noted(&view), NONE);
        goes_up(&mut view);
        view.advance(WAIT);
        presses(&mut view, "ask-accept", left);
        assert_eq!(noted(&view), ["ask yes"]);
        set(&mut view, |page| page.asks.push("ask"));
    }
}

/// What the window hears in one go, with no frame in between.
fn at_once(view: &mut ViewTest<Page>, ids: &[&str]) {
    let places: Vec<_> = ids.iter().map(|id| centre(view, id)).collect();
    view.cx().update(|window, cx| {
        for position in places {
            let (button, modifiers) = (MouseButton::Left, Modifiers::none());
            let down = MouseDownEvent {
                button,
                position,
                modifiers,
                click_count: 1,
                first_mouse: false,
            };
            let up = MouseUpEvent {
                button,
                position,
                modifiers,
                click_count: 1,
            };
            window.dispatch_event(down.to_platform_input(), cx);
            window.dispatch_event(up.to_platform_input(), cx);
        }
    });
    view.settle();
}

/// The program that asked is to take that as no.
#[gpui::test]
fn a_question_that_goes_answers_nothing(cx: &mut TestAppContext) {
    let mut view = asked(cx);
    view.advance(WAIT);
    set(&mut view, |page| page.asks.clear());
    assert_eq!(noted(&view), NONE);
    set(&mut view, |page| page.asks.push("ask"));
    view.advance(WAIT);
    let log = view.read(|page, _| page.log.clone());
    view.cx().update(|window, _| window.remove_window());
    assert!(log.borrow().is_empty());
}

/// Whichever comes second finds a question that was answered, though it is still there.
#[gpui::test]
fn of_two_answers_in_one_frame_the_first_counts(cx: &mut TestAppContext) {
    let (yes, no) = ("ask-accept", "ask-refuse");
    let ways = [
        ([yes, no], ["ask yes"]),
        ([yes, yes], ["ask yes"]),
        ([no, no], ["ask no"]),
        ([no, yes], ["ask no"]),
    ];
    let mut view = asked(cx);
    set(&mut view, |page| page.stays = true);
    for (ids, says) in ways {
        view.advance(WAIT);
        at_once(&mut view, &ids);
        assert_eq!(noted(&view), says, "{ids:?}");
    }
    // By a key and by Escape too.
    view.cx().update(|window, cx| {
        for key in ["escape", "escape"] {
            let key = Keystroke::parse(key).expect("a key");
            window.dispatch_keystroke(key, cx);
        }
    });
    view.settle();
    assert_eq!(noted(&view), ["ask no"]);
    // One that stays can be answered again.
    view.click(no);
    assert_eq!(noted(&view), ["ask no"]);
}

#[gpui::test]
fn the_other_answer_does_not_wait(cx: &mut TestAppContext) {
    let mut view = asked(cx);
    view.click("ask-refuse");
    assert_eq!(noted(&view), ["ask no"]);
    assert!(!view.exists("ask"));
}

#[gpui::test]
fn a_press_outside_does_nothing(cx: &mut TestAppContext) {
    let mut view = asked(cx);
    view.advance(WAIT);
    view.click("behind");
    assert_eq!(noted(&view), NONE);
    assert!(view.exists("ask"));
}

/// A capture of a test build has the question as it is after its second.
#[gpui::test]
fn a_clock_that_stands_still_does_not_wait(cx: &mut TestAppContext) {
    let mut view = page(cx);
    view.update_appearance(|own| own.clock.freeze(Some(0.0)));
    set(&mut view, |page| page.asks.push("ask"));
    view.assert_quiet();
    view.click("ask-accept");
    assert_eq!(noted(&view), ["ask yes"]);
}

#[gpui::test]
fn one_timer_waits_and_nothing_goes_on_after_it(cx: &mut TestAppContext) {
    let mut view = asked(cx);
    for _ in 0..5 {
        view.advance(WAIT / 10);
        view.click("ask-fact-0");
    }
    // The first one waits again for what the presses added.
    for _ in 0..2 {
        let fired = view.fire_timers();
        assert_eq!((fired.awaited, fired.unawaited), (1, 0));
    }
    view.assert_quiet();
    let renders = view.read(|page, _| page.renders.clone());
    renders.take();
    view.elapse(Duration::from_secs(60));
    assert_eq!(renders.count(), 0, "a question at rest draws nothing");
}

/// Whether the button says that it is not available, in the last frame.
fn is_off(view: &mut ViewTest<Page>) -> bool {
    let shown = view.elements();
    let accept = shown.iter().find(|shown| shown.id == "ask-accept");
    let states = &accept.expect("the button is an element").states;
    states.contains(&"disabled")
}

/// The question asks for the frame itself, and nothing else in the window does.
#[gpui::test]
fn the_button_changes_by_itself(cx: &mut TestAppContext) {
    let mut view = asked(cx);
    view.elapse(NOT_YET);
    assert!(is_off(&mut view));
    view.elapse(WAIT - NOT_YET);
    assert!(!is_off(&mut view));
    // A press elsewhere, and one that is the answer, which looks the same until it is over.
    view.click("ask-fact-0");
    assert!(is_off(&mut view));
    view.elapse(WAIT);
    let at = centre(&mut view, "ask-accept");
    let (left, none) = (MouseButton::Left, Modifiers::none());
    view.cx().simulate_mouse_down(at, left, none);
    view.settle();
    assert!(!is_off(&mut view));
    let aside = centre(&mut view, "ask-fact-0");
    view.cx().simulate_mouse_up(aside, left, none);
    view.settle();
    assert!(is_off(&mut view), "it was let go beside the button");
    // Another button of the pointer is never the answer.
    view.elapse(WAIT);
    assert!(!is_off(&mut view));
    let right = MouseButton::Right;
    view.cx().simulate_mouse_down(at, right, none);
    view.settle();
    assert!(is_off(&mut view), "while it is down");
    view.cx().simulate_mouse_up(at, right, none);
    assert_eq!(noted(&view), NONE);
}

/// The states that the button says, and whether its node has the state too.
fn says(view: &mut ViewTest<Page>) -> (bool, bool) {
    said();
    view.update(|_, window, _| window.refresh());
    let on_node = said() > 0;
    (is_off(view), on_node)
}

/// A reader's own click comes as a press at the middle of the button.
#[gpui::test]
fn the_button_says_that_it_is_not_available(cx: &mut TestAppContext) {
    let mut view = page(cx);
    view.cx().simulate_accessibility_activation();
    set(&mut view, |page| page.asks.push("ask"));
    assert_eq!(says(&mut view), (true, true));
    presses(&mut view, "ask-accept", MouseButton::Left);
    assert_eq!(noted(&view), NONE);
    view.advance(WAIT);
    assert_eq!(says(&mut view), (false, false));
    presses(&mut view, "ask-accept", MouseButton::Left);
    assert_eq!(noted(&view), ["ask yes"]);
}

/// The element that says it comes once and keeps its words, so they are said once.
#[gpui::test]
fn that_it_can_be_given_is_said_once(cx: &mut TestAppContext) {
    let mut view = asked(cx);
    let ready = |view: &mut ViewTest<Page>| {
        let mut shown = view.elements().into_iter();
        let ready = shown.find(|shown| shown.id == "ask-ready");
        ready.map(|ready| (ready.name.unwrap_or_default(), ready.live))
    };
    view.advance(NOT_YET);
    assert_eq!(ready(&mut view), None);
    view.advance(WAIT);
    let words = Some(("It can be shared now".into(), Some(Live::Polite)));
    assert_eq!(ready(&mut view), words);
    // The wait starts again and ends again, with the same words in the same element.
    for _ in 0..2 {
        view.click("ask-fact-0");
        assert_eq!(ready(&mut view), words);
        view.advance(WAIT);
        assert_eq!(ready(&mut view), words);
    }
}
