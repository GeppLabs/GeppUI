//! That the person has the name, the place and the facts in view before the answer that gives
//! something, and how they come to the end of them.
use std::rc::Rc;

use gpui::{
    InputEvent, IntoElement, Modifiers, MouseButton, ParentElement, ScrollDelta, ScrollEvent,
    Styled, TestAppContext, div, point, px, size,
};

use super::tests::{
    FIRST, NOT_YET, Page, WAIT, all_in_view, asked, at_twice_the_size, by_key, centre, is_open,
    key_down, key_up, noted, notes, page, set, shown, wheel,
};
use crate::testing::ViewTest;
use crate::{checkbox, select};

const NONE: [&str; 0] = [];

/// More facts than the smallest window of a program has room for, with everything twice as large.
fn small(cx: &mut TestAppContext) -> ViewTest<Page> {
    let mut view = at_twice_the_size(cx, (1000.0, 720.0));
    set(&mut view, |page| page.facts = 12);
    view
}

/// Whether the question says that there is more to see, above its buttons and of the one that waits.
#[track_caller]
fn lacks(view: &mut ViewTest<Page>) -> bool {
    let line = shown(view, "ask-see-first").and_then(|line| line.value);
    let button = shown(view, "ask-accept").expect("the button");
    assert_eq!(line, button.description);
    assert!(line.as_ref().is_none_or(|line| line == FIRST));
    line.is_some()
}

/// The answer can be given a second from now on, and not before.
#[track_caller]
fn counts_from_now(view: &mut ViewTest<Page>) {
    assert!(!lacks(view));
    view.advance(NOT_YET);
    assert!(!is_open(view), "it counted before");
    view.advance(WAIT - NOT_YET);
    assert!(is_open(view));
    view.click("ask-accept");
    assert_eq!(noted(view), ["ask yes"]);
}

/// Does `goes_on` until the question says that all of it was seen, and says how often.
#[track_caller]
fn until_seen(view: &mut ViewTest<Page>, goes_on: impl Fn(&mut ViewTest<Page>)) -> usize {
    let mut times = 0;
    while lacks(view) {
        goes_on(view);
        times += 1;
        assert!(times < 100, "it has no end");
    }
    times
}

/// How far the end of the last fact is below what is in view.
fn below(view: &mut ViewTest<Page>) -> f32 {
    let (last, facts) = (view.bounds("ask-fact-11"), view.bounds("ask-facts"));
    f32::from(last.bottom() - facts.bottom())
}

/// Turns the wheel until the end of the last fact is `rest` below what is in view, or less.
#[track_caller]
fn turns_to(view: &mut ViewTest<Page>, rest: f32) {
    for _ in 0..100 {
        let more = below(view) - rest;
        if more <= 0.0 {
            return;
        }
        wheel(view, "ask-facts", -more.min(100.0));
    }
    panic!("it has no end");
}

#[gpui::test]
fn what_fits_is_seen_when_the_question_comes(cx: &mut TestAppContext) {
    let mut view = asked(cx);
    counts_from_now(&mut view);
}

#[gpui::test]
fn what_does_not_fit_is_to_be_seen_first(cx: &mut TestAppContext) {
    let mut view = small(cx);
    assert!(lacks(&mut view));
    let ids = ["ask-see-first", "ask-refuse", "ask-accept"];
    all_in_view(&mut view, &ids);
    assert!(view.bounds("ask-see-first").bottom() < view.bounds("ask-accept").top());
    // Nothing counts meanwhile.
    view.assert_quiet();
    for _ in 0..3 {
        view.advance(WAIT * 3);
        assert!(!is_open(&mut view));
        view.click("ask-accept");
        view.advance(WAIT * 3);
        view.press("tab enter space shift-tab");
    }
    assert_eq!(noted(&view), NONE);
    assert!(lacks(&mut view));
    // The other answer does not wait for that.
    view.click("ask-refuse");
    assert_eq!(noted(&view), ["ask no"]);
}

#[gpui::test]
fn one_line_short_of_the_end_is_not_the_end(cx: &mut TestAppContext) {
    let mut view = small(cx);
    let line = 2.0 * 19.0;
    turns_to(&mut view, line);
    for by in [0.0, line - 1.0] {
        wheel(&mut view, "ask-facts", -by);
        assert!(lacks(&mut view), "{by}");
        view.advance(WAIT * 3);
        view.click("ask-accept");
        assert_eq!(noted(&view), NONE);
    }
    wheel(&mut view, "ask-facts", -1.0);
    counts_from_now(&mut view);
}

/// With the focus where it was from the beginning.
#[gpui::test]
fn page_down_goes_to_the_end(cx: &mut TestAppContext) {
    let mut view = small(cx);
    let pages = until_seen(&mut view, |view| {
        assert_eq!(view.focused_control().as_deref(), Some("ask-refuse"));
        view.advance(WAIT);
        view.press("pagedown");
    });
    assert!(pages > 1, "{pages}");
    assert_eq!(noted(&view), NONE);
    view.press("tab enter");
    assert_eq!(noted(&view), NONE);
    view.advance(WAIT);
    view.press("enter");
    assert_eq!(noted(&view), by_key("ask yes"));
}

/// The second begins with the frame that shows the end, however long the question was there.
#[gpui::test]
fn the_wheel_and_a_press_in_one_movement_give_nothing(cx: &mut TestAppContext) {
    let mut view = small(cx);
    until_seen(&mut view, |view| {
        view.advance(WAIT * 3);
        wheel(view, "ask-facts", -100.0);
    });
    view.click("ask-accept");
    assert_eq!(noted(&view), NONE);
    counts_from_now(&mut view);
}

/// Also when it is turned more than once between two frames.
#[gpui::test]
fn no_turn_of_the_wheel_leaves_a_line_out(cx: &mut TestAppContext) {
    let mut view = small(cx);
    let (before, room) = (view.bounds("ask-place"), view.bounds("ask-facts").size);
    let position = centre(&mut view, "ask-facts");
    let turns = |by: f32| ScrollEvent {
        position,
        delta: ScrollDelta::Pixels(point(px(0.0), px(by))),
        ..Default::default()
    };
    view.cx().update(|window, cx| {
        for _ in 0..3 {
            window.dispatch_event(turns(-300.0).to_platform_input(), cx);
        }
    });
    view.settle();
    let by = before.top() - view.bounds("ask-place").top();
    assert!(by > px(200.0) && by < room.height, "{by:?} of {room:?}");
    let turns = until_seen(&mut view, |view| wheel(view, "ask-facts", -5_000.0));
    assert!((2..20).contains(&turns), "{turns}");
    // Seen once, it goes as far as it is turned.
    view.press("home");
    wheel(&mut view, "ask-facts", -5_000.0);
    assert!(below(&mut view) < 0.0);
}

/// Keys that come faster than the window shows what they do. A page is seen when it is shown.
#[gpui::test]
fn what_no_frame_shows_was_not_seen(cx: &mut TestAppContext) {
    let mut view = small(cx);
    let one = until_seen(&mut view, |view| view.press("pagedown"));
    let mut view = small(cx);
    let (before, room) = (view.bounds("ask-place"), view.bounds("ask-facts").size);
    // The window is drawn between them, and nobody sees that.
    view.press("pagedown pagedown pagedown pagedown");
    let by = before.top() - view.bounds("ask-place").top();
    assert!(by > px(0.0) && by < room.height, "{by:?} of {room:?}");
    let four = 1 + until_seen(&mut view, |view| view.press("pagedown pagedown pagedown"));
    assert_eq!(four, one);
    counts_from_now(&mut view);
}

#[gpui::test]
fn what_a_jump_left_out_was_not_seen(cx: &mut TestAppContext) {
    for back in ["pageup", "home"] {
        let mut view = small(cx);
        view.press("end");
        assert!(below(&mut view) < 0.0);
        assert!(lacks(&mut view));
        view.press(back);
        assert!(lacks(&mut view));
        let on = if back == "home" { "pagedown" } else { back };
        until_seen(&mut view, |view| view.press(on));
        counts_from_now(&mut view);
    }
}

#[gpui::test]
fn what_was_seen_stays_seen(cx: &mut TestAppContext) {
    let mut view = small(cx);
    until_seen(&mut view, |view| view.press("pagedown"));
    view.press("home");
    assert!(below(&mut view) > 0.0);
    assert!(!lacks(&mut view));
    // Also in less room.
    view.cx().simulate_resize(size(px(900.0), px(640.0)));
    view.settle();
    counts_from_now(&mut view);
}

#[gpui::test]
fn in_less_room_it_begins_again(cx: &mut TestAppContext) {
    let mut view = small(cx);
    turns_to(&mut view, 30.0);
    view.cx().simulate_resize(size(px(1000.0), px(640.0)));
    view.settle();
    for _ in 0..20 {
        wheel(&mut view, "ask-facts", -100.0);
    }
    assert!(below(&mut view) < 0.0, "it is at the end");
    assert!(lacks(&mut view));
    view.press("home");
    until_seen(&mut view, |view| view.press("pagedown"));
    counts_from_now(&mut view);
}

type Changes = fn(&mut Page);

const OTHERS: [(&str, Changes); 3] = [
    ("the name", |page| page.name = "notas".into()),
    ("the place", |page| page.place = "/home/ana/other".into()),
    ("the facts", |page| page.facts += 1),
];

#[gpui::test]
fn other_words_are_seen_anew(cx: &mut TestAppContext) {
    for (what, change) in OTHERS {
        let mut view = small(cx);
        until_seen(&mut view, |view| view.press("pagedown"));
        view.press("home");
        view.advance(WAIT);
        assert!(is_open(&mut view));
        // They came while the answer was being pressed.
        let at = centre(&mut view, "ask-accept");
        let (left, none) = (MouseButton::Left, Modifiers::none());
        view.cx().simulate_mouse_down(at, left, none);
        set(&mut view, change);
        view.cx().simulate_mouse_up(at, left, none);
        view.settle();
        assert_eq!(noted(&view), NONE, "{what}");
        assert!(lacks(&mut view), "{what}");
        view.advance(WAIT * 3);
        view.click("ask-accept");
        assert_eq!(noted(&view), NONE, "{what}");
        until_seen(&mut view, |view| view.press("pagedown"));
        counts_from_now(&mut view);
        // Where they fit, they have their own second.
        let mut view = asked(cx);
        view.advance(WAIT);
        assert!(is_open(&mut view));
        set(&mut view, change);
        counts_from_now(&mut view);
    }
}

#[gpui::test]
fn the_keys_that_scroll_answer_nothing(cx: &mut TestAppContext) {
    let mut view = small(cx);
    let top = |view: &mut ViewTest<Page>| view.bounds("ask-place").top();
    let keys = [
        ("down", "up"),
        ("pagedown", "pageup"),
        ("space", "shift-space"),
        ("end", "home"),
    ];
    // On the answer that gives nothing, and on what scrolls.
    for control in ["ask-refuse", "ask-facts"] {
        assert_eq!(view.focused_control().as_deref(), Some(control));
        for (on, back) in keys {
            let before = top(&mut view);
            view.press(on);
            assert!(top(&mut view) < before, "{on} on {control}");
            view.press(back);
            assert_eq!(top(&mut view), before, "{back} on {control}");
        }
        view.press("shift-tab");
    }
    // The button that waits scrolls it too, but for the keys that press it.
    assert_eq!(view.focused_control().as_deref(), Some("ask-accept"));
    let before = top(&mut view);
    view.press("space enter");
    assert_eq!(top(&mut view), before);
    view.press("pagedown");
    assert!(top(&mut view) < before);
    assert_eq!(noted(&view), NONE);
}

#[gpui::test]
fn where_all_of_it_fits_space_presses_the_button(cx: &mut TestAppContext) {
    let mut view = asked(cx);
    view.press("pagedown down");
    assert_eq!(noted(&view), NONE);
    view.press("space");
    assert_eq!(noted(&view), by_key("ask no"));
}

#[gpui::test]
fn a_choice_keeps_its_keys(cx: &mut TestAppContext) {
    let mut view = small(cx);
    set(&mut view, |page| {
        let log = page.log.clone();
        page.choice = Some(Rc::new(move |_, _| {
            let options = vec![("a".into(), "Read".into()), ("b".into(), "Change".into())];
            let own = log.clone();
            let choice = select("choice", options, "a")
                .on_change(move |chosen, _, _| own.borrow_mut().push(chosen.to_string()));
            let own = checkbox("box", false).on_toggle(notes("box", &log));
            let both = [choice.into_any_element(), own.into_any_element()];
            div().children(both).into_any_element()
        }));
    });
    let keys = [
        ("choice", "down", Some("b")),
        ("box", "space", Some("box")),
        // The box does nothing with this one.
        ("box", "up", None),
    ];
    for (control, key, says) in keys {
        view.update(|_, window, cx| {
            let own = crate::focus::handle(control, window, cx);
            window.focus(&own, cx);
        });
        let before = view.bounds("ask-place").top();
        view.press(key);
        let noted = noted(&view);
        assert_eq!(noted.first().map(String::as_str), says, "{control}");
        let is_same = view.bounds("ask-place").top() == before;
        assert_eq!(is_same, says.is_some(), "{key} on {control}");
    }
}

/// The question was asked with a key that is still down, and has more to show than fits.
fn asked_by_key(cx: &mut TestAppContext) -> ViewTest<Page> {
    let mut view = page(cx);
    view.update(|page, window, cx| {
        (page.asks_on_click, page.facts) = (true, 80);
        let behind = crate::focus::handle("behind", window, cx);
        window.focus(&behind, cx);
    });
    key_down(&mut view, "space", false);
    assert!(lacks(&mut view));
    view
}

/// The key that asked the question, and is held down, does not take the person through it.
#[gpui::test]
fn a_key_of_before_the_question_does_not_scroll_it(cx: &mut TestAppContext) {
    let mut view = asked_by_key(cx);
    let before = view.bounds("ask-place");
    for _ in 0..5 {
        key_down(&mut view, "space", true);
    }
    assert_eq!(view.bounds("ask-place"), before);
    key_up(&mut view, "space");
    assert_eq!(noted(&view), ["behind"]);
    // The next one is of the person, and goes on while they hold it.
    for is_held in [false, true, true] {
        let before = view.bounds("ask-place").top();
        key_down(&mut view, "space", is_held);
        assert!(view.bounds("ask-place").top() < before);
    }
    assert!(lacks(&mut view));
}

/// Nobody may hear that key go up. Once the second is over the next one is another.
#[gpui::test]
fn after_the_second_each_key_is_of_the_question(cx: &mut TestAppContext) {
    let mut view = asked_by_key(cx);
    view.advance(WAIT);
    let before = view.bounds("ask-place").top();
    key_down(&mut view, "pagedown", false);
    assert!(view.bounds("ask-place").top() < before);
}

#[gpui::test]
fn what_the_person_chooses_is_not_waited_for(cx: &mut TestAppContext) {
    let mut view = page(cx);
    set(&mut view, |page| {
        let long = || div().h(px(2_000.0)).into_any_element();
        page.choice = Some(Rc::new(move |_, _| long()));
        page.asks.push("ask");
    });
    let content = view.bounds("ask-facts");
    assert!(content.size.height < px(600.0), "it scrolls: {content:?}");
    counts_from_now(&mut view);
}

#[gpui::test]
fn a_question_about_nothing_has_nothing_to_see(cx: &mut TestAppContext) {
    let mut view = page(cx);
    set(&mut view, |page| {
        page.is_bare = true;
        page.asks.push("ask");
    });
    assert!(!view.exists("ask-subject"));
    counts_from_now(&mut view);
}

/// With a clock that stands still there is no end of a second that would ask for the frame.
#[gpui::test]
fn it_looks_open_at_once_where_time_stands_still(cx: &mut TestAppContext) {
    let mut view = page(cx);
    view.update_appearance(|own| own.clock.freeze(Some(0.0)));
    set(&mut view, |page| page.asks.push("ask"));
    assert!(is_open(&mut view));
    set(&mut view, |page| page.name = "notas".into());
    assert!(is_open(&mut view));
    view.assert_quiet();
}
