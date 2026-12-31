//! That a question counts what the person was shown, not what was drawn: with a window that did
//! nothing for a while, and what they did meanwhile.
use std::rc::Rc;

use gpui::{IntoElement, MouseButton, Styled, TestAppContext, div, px};

use super::tests::{Page, WAIT, asked, by_key, is_open, noted, page, set, wheel};
use super::tests_press::{presses, waits_again};
use crate::Appearance;
use crate::testing::{ViewTest, counted};

const NONE: [&str; 0] = [];

/// What becomes of the window.
type Step = fn(&mut ViewTest<Page>);

/// Time goes by, and the window does nothing: no timer, no frame.
fn stalls(view: &mut ViewTest<Page>) {
    view.cx().update(|_, cx| {
        let clock = &mut cx.global_mut::<Appearance>().clock;
        clock.drive(clock.now() + 2_000.0);
    });
}

/// The window is drawn, and that is shown to nobody.
fn draws(view: &mut ViewTest<Page>) {
    view.cx().update(|window, _| window.refresh());
}

/// The screen asks for a frame.
fn frame(view: &mut ViewTest<Page>) {
    view.cx()
        .update(|window, cx| window.simulate_next_frame(cx));
}

/// A press waits in the window until that does something again, and is heard before or after a frame.
#[gpui::test]
fn a_press_that_waited_is_no_answer(cx: &mut TestAppContext) {
    let ways: [&[Step]; 4] = [&[], &[draws], &[draws, frame], &[draws, draws]];
    for (at, way) in ways.into_iter().enumerate() {
        let mut view = asked(cx);
        stalls(&mut view);
        for step in way {
            step(&mut view);
        }
        presses(&mut view, "ask-accept", MouseButton::Left);
        assert_eq!(noted(&view), NONE, "{at}");
        waits_again(&mut view);
    }
    // Neither is one of a button that they had before them, until the second began again.
    let mut view = asked(cx);
    view.advance(WAIT);
    view.click("ask-fact-0");
    stalls(&mut view);
    presses(&mut view, "ask-accept", MouseButton::Left);
    assert_eq!(noted(&view), NONE);
    // The person had a frame with the button as it is now, and then pressed.
    let mut view = asked(cx);
    stalls(&mut view);
    for step in [draws, frame, frame] {
        step(&mut view);
    }
    presses(&mut view, "ask-accept", MouseButton::Left);
    assert_eq!(noted(&view), ["ask yes"]);
}

#[gpui::test]
fn keys_that_waited_are_no_answer(cx: &mut TestAppContext) {
    let mut view = asked(cx);
    // Tab starts the second again, so Enter is no answer whatever was shown.
    stalls(&mut view);
    view.press("tab enter");
    assert_eq!(noted(&view), NONE);
    // Here Enter is the first key after the second: only what was shown keeps it from the answer.
    stalls(&mut view);
    view.press("enter space");
    assert_eq!(noted(&view), NONE);
    view.advance(WAIT);
    view.press("enter");
    assert_eq!(noted(&view), by_key("ask yes"));
}

/// The second begins with the frame that shows the question, and not with one that was drawn before.
#[gpui::test]
fn the_second_begins_with_what_is_shown(cx: &mut TestAppContext) {
    let mut view = page(cx);
    let own = view.view().clone();
    view.cx().update(|_, cx| {
        own.update(cx, |page, cx| {
            page.asks.push("ask");
            cx.notify();
        });
    });
    // It was drawn, and the screen asked for nothing yet.
    stalls(&mut view);
    waits_again(&mut view);
}

/// The person does nothing after it, and the question goes on by itself.
#[gpui::test]
fn a_second_that_starts_again_ends_by_itself(cx: &mut TestAppContext) {
    let ways: [Step; 2] = [
        |view| set(view, |page| page.revision += 1),
        |view| view.update(|page, window, cx| window.focus(&page.home, cx)),
    ];
    for way in ways {
        let mut view = asked(cx);
        view.elapse(WAIT);
        assert!(is_open(&mut view));
        way(&mut view);
        assert!(!is_open(&mut view));
        view.elapse(WAIT);
        assert!(is_open(&mut view));
        assert_eq!(noted(&view), NONE);
    }
}

/// The program moves the button in the very frame that would show it as one that can be pressed.
#[gpui::test]
fn a_button_that_moves_as_its_second_ends_waits_again(cx: &mut TestAppContext) {
    let mut view = asked(cx);
    stalls(&mut view);
    draws(&mut view);
    let own = view.view().downgrade();
    view.cx().update(|window, _| {
        window.on_next_frame(move |_, cx| {
            let _ = own.update(cx, |page, cx| {
                let more = || div().h(px(50.0)).into_any_element();
                page.choice = Some(Rc::new(move |_, _| more()));
                cx.notify();
            });
        });
    });
    let before = view.bounds("ask-accept").top();
    view.settle();
    assert!(view.bounds("ask-accept").top() > before);
    assert!(!is_open(&mut view));
    waits_again(&mut view);
}

/// A place as long as a path of the system can be, of letters of one direction and of the other.
#[gpui::test]
fn a_long_place_is_laid_out_once(cx: &mut TestAppContext) {
    let laid = |first: char, letters: usize| {
        let mut view = page(&mut counted(cx));
        // The numbers in ten letters from the first one on: no line of them is like another.
        let numbers = (0_u32..).flat_map(|number| number.to_string().into_bytes());
        let letter = |digit: u8| char::from_u32(u32::from(first) + u32::from(digit - b'0'));
        let place: String = numbers.filter_map(letter).take(letters).collect();
        let before = view.shaped_lines();
        set(&mut view, |page| {
            page.place = place.into();
            page.asks.push("ask");
        });
        let opening = view.shaped_lines();
        for _ in 0..3 {
            let top = view.bounds("ask-place").top();
            wheel(&mut view, "ask-facts", -120.0);
            assert_eq!(view.bounds("ask-place").top() < top, letters > 100);
        }
        assert_eq!(view.shaped_lines(), opening, "a turn of the wheel");
        opening - before
    };
    let short = laid('a', 20);
    let long = ['a', '\u{5d0}'].map(|first| laid(first, 32_000));
    assert_eq!((short, long), (7, [8, 1393]));
}
