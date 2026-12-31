//! What becomes of the keys while a question shows, and that a program that takes the focus can
//! hold the question open, but cannot have it answered.
use std::rc::Rc;

use gpui::{App, IntoElement, KeyBinding, ParentElement, TestAppContext, Window, div};

use super::tests::{
    Behind, NOT_YET, Page, WAIT, asked, by_key, key_down, key_up, noted, notes, page, set,
};
use crate::testing::ViewTest;
use crate::{checkbox, select, switch};

const NONE: [&str; 0] = [];

fn at(view: &mut ViewTest<Page>) -> String {
    let control = view.focused_control();
    control.map(|id| id.to_string()).unwrap_or_default()
}

/// The page whose button behind has the focus, and asks a question.
fn asks_on_click(cx: &mut TestAppContext) -> ViewTest<Page> {
    let mut view = page(cx);
    view.update(|page, window, cx| {
        page.asks_on_click = true;
        let behind = crate::focus::handle("behind", window, cx);
        window.focus(&behind, cx);
    });
    assert_eq!(at(&mut view), "behind");
    view
}

#[gpui::test]
fn enter_right_away_gives_nothing(cx: &mut TestAppContext) {
    let mut view = asks_on_click(cx);
    view.click("behind");
    assert_eq!(noted(&view), ["press", "behind"]);
    assert_eq!(at(&mut view), "ask-refuse");
    view.press("enter");
    assert_eq!(noted(&view), by_key("ask no"));
}

/// The key that asked the question is still down when it comes.
#[gpui::test]
fn a_key_that_is_held_answers_nothing(cx: &mut TestAppContext) {
    let mut view = asks_on_click(cx);
    key_down(&mut view, "enter", false);
    assert_eq!(noted(&view), ["behind"]);
    assert_eq!(at(&mut view), "ask-refuse");
    for _ in 0..5 {
        key_down(&mut view, "enter", true);
        view.advance(WAIT / 20);
    }
    key_up(&mut view, "enter");
    assert_eq!(noted(&view), NONE);
    // The next one is of the person.
    view.press("enter");
    assert_eq!(noted(&view), by_key("ask no"));
}

/// The window may not be told that a key is held, only that it goes down again.
#[gpui::test]
fn a_key_that_only_comes_again_is_held_too(cx: &mut TestAppContext) {
    let mut view = asks_on_click(cx);
    for _ in 0..5 {
        key_down(&mut view, "enter", false);
        view.advance(WAIT / 20);
    }
    assert_eq!(noted(&view), ["behind"]);
    assert!(view.exists("ask"));
}

#[gpui::test]
fn with_the_keyboard_it_takes_tab_a_second_and_enter(cx: &mut TestAppContext) {
    let mut view = asked(cx);
    view.advance(WAIT);
    view.press("tab");
    assert_eq!(at(&mut view), "ask-accept");
    for key in ["enter", "space"] {
        view.advance(NOT_YET);
        view.press(key);
        assert_eq!(noted(&view), NONE, "{key}");
    }
    view.advance(WAIT);
    view.press("enter");
    assert_eq!(noted(&view), by_key("ask yes"));
}

/// Also one that does nothing, as a letter of somebody who writes when the question comes.
#[gpui::test]
fn each_key_starts_the_second_again(cx: &mut TestAppContext) {
    let mut view = asked(cx);
    view.press("tab");
    for key in ["a", "ctrl-s", "f5", "shift-down"] {
        view.advance(WAIT);
        view.press(key);
        view.press("enter");
        assert_eq!(noted(&view), NONE, "{key}");
    }
    view.advance(WAIT);
    view.press("space");
    assert_eq!(noted(&view), by_key("ask yes"));
}

#[gpui::test]
fn enter_held_over_the_end_of_the_second_is_no_answer(cx: &mut TestAppContext) {
    let mut view = asked(cx);
    view.press("tab");
    view.advance(NOT_YET);
    key_down(&mut view, "enter", false);
    for _ in 0..3 {
        view.advance(WAIT);
        key_down(&mut view, "enter", true);
        assert_eq!(noted(&view), NONE);
    }
    key_up(&mut view, "enter");
    assert_eq!(noted(&view), NONE);
    view.advance(WAIT);
    view.press("enter");
    assert_eq!(noted(&view), by_key("ask yes"));
}

#[gpui::test]
fn escape_does_not_wait(cx: &mut TestAppContext) {
    for key in ["escape", "shift-escape", "ctrl-escape"] {
        let mut view = asked(cx);
        view.press("tab");
        view.press(key);
        assert_eq!(noted(&view), by_key("ask no"), "{key}");
        assert!(!view.exists("ask"));
    }
}

/// The focus is behind the question at the end of every frame.
#[gpui::test]
fn who_takes_the_focus_can_only_hold_it_open(cx: &mut TestAppContext) {
    let steals = |cx: &mut TestAppContext| {
        let mut view = asked(cx);
        set(&mut view, |page| page.steals = true);
        view.advance(WAIT * 3);
        view
    };
    let mut view = steals(cx);
    for _ in 0..3 {
        view.click("ask-accept");
        view.advance(WAIT);
        view.press("enter");
        view.advance(WAIT);
        view.press("tab");
        view.press("space");
        view.advance(WAIT);
    }
    assert_eq!(noted(&view), NONE);
    view.press("escape");
    assert_eq!(noted(&view), by_key("ask no"));
    let mut view = steals(cx);
    view.click("ask-refuse");
    assert_eq!(noted(&view), ["ask no"]);
    // Taken once, it comes back, and the second begins there.
    let mut view = asked(cx);
    view.advance(WAIT);
    view.update(|page, window, cx| window.focus(&page.home, cx));
    assert_eq!(at(&mut view), "ask-refuse");
    view.click("ask-accept");
    assert_eq!(noted(&view), NONE);
    view.advance(WAIT);
    view.click("ask-accept");
    assert_eq!(noted(&view), ["ask yes"]);
}

/// A program that takes the focus in every frame, or gives the question another name, starts the
/// second again in each: also in the one at its end.
#[gpui::test]
fn what_starts_again_in_every_frame_comes_to_rest(cx: &mut TestAppContext) {
    let ways: [fn(&mut Page); 2] = [|page| page.steals = true, |page| page.is_restless = true];
    for way in ways {
        let mut view = asked(cx);
        set(&mut view, way);
        let renders = view.read(|page, _| page.renders.clone());
        for again in ["a", "b"] {
            renders.take();
            for _ in 0..10 {
                view.elapse(WAIT * 6);
            }
            assert_eq!(renders.take(), 1, "the end of the second");
            view.assert_quiet();
            // The person starts it once more.
            view.press(again);
        }
        assert_eq!(noted(&view), NONE);
        // Left alone, it can be answered.
        set(&mut view, |page| {
            (page.steals, page.is_restless) = (false, false)
        });
        view.press("tab");
        view.elapse(WAIT);
        view.press("enter");
        assert_eq!(noted(&view), by_key("ask yes"));
    }
}

/// The program binds keys everywhere, to its own elements and to all but some of them; two of them
/// are keys of the question.
fn bound(cx: &mut TestAppContext) -> ViewTest<Page> {
    let view = page(cx);
    let contexts = [
        ("ctrl-j", None),
        ("ctrl-k", Some("Page")),
        ("ctrl-l", Some("!Other")),
        ("enter", Some("Page")),
        ("tab", None),
        ("ctrl-j ctrl-j", None),
        ("space space", None),
        ("left", None),
        ("ctrl-m", Some("Page > !Other")),
        ("ctrl-n", Some("!Other > !Other")),
    ];
    let bindings = contexts.map(|(keys, context)| KeyBinding::new(keys, Behind, context));
    cx.update(|cx| cx.bind_keys(bindings));
    view
}

#[gpui::test]
fn what_is_behind_hears_no_key(cx: &mut TestAppContext) {
    let mut view = bound(cx);
    let keys = ["ctrl-k", "ctrl-l", "enter", "tab"];
    for key in keys {
        view.press(key);
        assert_eq!(noted(&view), ["action", "key up"], "{key}");
    }
    set(&mut view, |page| page.captures = true);
    view.press("a");
    let all = ["captured", "key down", "captured up", "key up"];
    assert_eq!(noted(&view), all);
    set(&mut view, |page| page.asks.push("ask"));
    for key in [
        "ctrl-j", "ctrl-j", "ctrl-k", "ctrl-l", "ctrl-m", "ctrl-n", "a",
    ] {
        assert!(!key_down(&mut view, key, false), "{key}");
        key_up(&mut view, key);
        assert_eq!(noted(&view), NONE, "{key}");
    }
    // The question's own keys still work, and are only the question's.
    view.press("tab");
    assert_eq!(at(&mut view), "ask-accept");
    assert_eq!(noted(&view), NONE);
    view.press("enter");
    assert_eq!(noted(&view), NONE);
    set(&mut view, |page| page.captures = false);
    view.advance(WAIT);
    view.press("space");
    assert_eq!(noted(&view), by_key("ask yes"));
    set(&mut view, |page| page.asks.push("ask"));
    view.advance(WAIT);
    view.press("enter");
    assert_eq!(noted(&view), by_key("ask no"));
}

/// The box is in what scrolls, and that takes no key to go to a side.
#[gpui::test]
fn a_key_that_nothing_in_it_takes_goes_no_further(cx: &mut TestAppContext) {
    let mut view = bound(cx);
    set(&mut view, |page| {
        page.captures = true;
        page.facts = 40;
        page.choice = Some(Rc::new(|_, _| checkbox("box", false).into_any_element()));
        page.asks.push("ask");
    });
    view.update(|_, window, cx| {
        let own = crate::focus::handle("box", window, cx);
        window.focus(&own, cx);
    });
    assert_eq!(at(&mut view), "box");
    for key in ["left", "shift-right", "insert"] {
        view.press(key);
        assert_eq!(noted(&view), NONE, "{key}");
    }
}

/// What came to the question ends there all the same.
#[gpui::test]
fn without_a_ground_no_key_goes_on_from_it(cx: &mut TestAppContext) {
    let mut view = page(cx);
    set(&mut view, |page| {
        let log = page.log.clone();
        page.is_grounded = false;
        page.facts = 40;
        page.choice = Some(Rc::new(move |_, _| {
            let own = checkbox("box", false).on_toggle(notes("box", &log));
            own.into_any_element()
        }));
        page.asks.push("ask");
    });
    view.update(|_, window, cx| {
        let own = crate::focus::handle("box", window, cx);
        window.focus(&own, cx);
    });
    // What scrolls has the first one, which goes to a side, and does nothing with it here.
    view.press("shift-right pagedown a");
    assert_eq!(noted(&view), NONE);
    // It hears that the first one went up, so the next one is another.
    view.press("space space");
    assert_eq!(noted(&view), ["box", "box"]);
    assert!(key_down(&mut view, "alt-f4", false));
    assert_eq!(noted(&view), ["key down"], "on its way to the system");
}

/// The person can close the window, or move it with its menu.
#[gpui::test]
fn the_keys_of_the_system_go_on_to_it(cx: &mut TestAppContext) {
    let mut view = asked(cx);
    for key in ["alt-f4", "alt-space"] {
        assert!(key_down(&mut view, key, false), "{key}");
    }
    for key in ["f4", "ctrl-w", "enter"] {
        assert!(!key_down(&mut view, key, false), "{key}");
    }
}

/// Two controls that the framework clicks by itself elsewhere.
#[gpui::test]
fn a_box_and_a_switch_in_it_are_set_with_a_key(cx: &mut TestAppContext) {
    let mut view = page(cx);
    let set_controls = |page: &mut Page| {
        let log = page.log.clone();
        page.choice = Some(Rc::new(move |_, _| {
            let notes = |what: &'static str| {
                let log = log.clone();
                move |on: &bool, _: &mut Window, _: &mut App| {
                    log.borrow_mut().push(format!("{what} {on}"));
                }
            };
            let own = checkbox("box", false).on_toggle(notes("box"));
            let other = switch("switch", true).on_toggle(notes("switch"));
            div()
                .children([own.into_any_element(), other.into_any_element()])
                .into_any_element()
        }));
        page.asks.push("ask");
    };
    set(&mut view, set_controls);
    view.press("tab tab");
    for (id, says) in [("box", "box true"), ("switch", "switch false")] {
        assert_eq!(at(&mut view), id);
        view.press("space enter");
        assert_eq!(noted(&view), [says, says]);
        view.press_held("space", 5);
        assert_eq!(noted(&view), [says], "a key that is held counts once");
        view.press("tab");
    }
    assert_eq!(at(&mut view), "ask-refuse");
}

/// A control in the question has its own keys, and Escape closes its list first.
#[gpui::test]
fn what_the_person_chooses_in_it_has_its_keys(cx: &mut TestAppContext) {
    let mut view = page(cx);
    set(&mut view, |page| {
        let log = page.log.clone();
        page.choice = Some(Rc::new(move |_, _| {
            let options = vec![("a".into(), "Read".into()), ("b".into(), "Change".into())];
            let log = log.clone();
            select("choice", options, "a")
                .on_change(move |chosen, _, _| log.borrow_mut().push(chosen.to_string()))
                .into_any_element()
        }));
        page.asks.push("ask");
    });
    view.press("shift-tab");
    assert_eq!(at(&mut view), "choice");
    view.press("enter");
    let layers = view.layers();
    assert_eq!(layers.len(), 2, "its list is open: {layers:?}");
    assert_eq!(layers[0].0, "ask");
    view.press("escape");
    assert_eq!(view.layers().len(), 1);
    assert_eq!(noted(&view), NONE);
    view.press("enter down enter");
    assert_eq!(noted(&view), ["b"]);
    view.press("tab");
    assert_eq!(at(&mut view), "ask-refuse");
    // The keys started the second again as any other does.
    view.click("ask-accept");
    assert_eq!(noted(&view), NONE);
}
