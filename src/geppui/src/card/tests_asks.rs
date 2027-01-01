//! Another question under the id of a card ([`super::Card::asks`]).
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    App, Context, EntityId, FocusHandle, Hsla, InputEvent, InteractiveElement, IntoElement,
    KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent,
    ParentElement, Render, RenderOnce, SharedString, Styled, TestAppContext, Window, div,
    prelude::FluentBuilder, px,
};

use super::card;
use crate::focus::{self, ControlFocus};
use crate::testing::ViewTest;
use crate::{AutomationId, Theme, ThemeName, button, layers};

/// How long the buttons take no press, and a moment of it.
const LONG: Duration = Duration::from_millis(500);
const MOMENT: Duration = Duration::from_millis(1);

/// A content that keeps something of its own from frame to frame, and says which one that was.
#[derive(IntoElement)]
struct Content(Rc<RefCell<Vec<EntityId>>>);

impl RenderOnce for Content {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let own = window.use_keyed_state("own", cx, |_, _| ());
        self.0.borrow_mut().push(own.entity_id());
        div().automation_id("content").h(px(30.0))
    }
}

struct Page {
    home: FocusHandle,
    number: u64,
    is_there: bool,
    /// The content has a button.
    inside: bool,
    /// The answer has a focus of the page, the same one for each question.
    owned: Option<ControlFocus>,
    /// The questions that were answered.
    answered: Rc<RefCell<Vec<u64>>>,
    kept: Rc<RefCell<Vec<EntityId>>>,
}

impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        focus::keep(&self.home, window, cx);
        let (number, answered) = (self.number, self.answered.clone());
        let yes = button("yes").label("Yes").width(260.0).height(40.0, 8.0);
        let yes = yes.on_click(move |_, _, _| answered.borrow_mut().push(number));
        let yes = yes.when_some(self.owned.clone(), |yes, own| yes.focus(own));
        let own = card("card", "Go on?").asks(number);
        let own = own.child(Content(self.kept.clone()));
        let own = own.when(self.inside, |own| {
            own.child(button("inside").label("Inside"))
        });
        div()
            .track_focus(&self.home)
            .on_key_down(|event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "tab" {
                    layers::focus_next(window, cx);
                    cx.stop_propagation();
                }
            })
            .w(px(300.0))
            .children(self.is_there.then(|| own.button(yes)))
            .child(button("outside").label("Outside"))
    }
}

/// A card that asks question 1, for long enough to take an answer.
fn open(cx: &mut TestAppContext) -> ViewTest<Page> {
    let mut view = ViewTest::open(cx, (400.0, 300.0), |_, cx| Page {
        home: cx.focus_handle(),
        number: 1,
        is_there: true,
        inside: false,
        owned: None,
        answered: Rc::default(),
        kept: Rc::default(),
    });
    view.activate();
    view.advance(LONG);
    view
}

fn set(view: &mut ViewTest<Page>, change: impl FnOnce(&mut Page)) {
    view.update(|page, _, cx| {
        change(page);
        cx.notify();
    });
}

fn ask(view: &mut ViewTest<Page>, number: u64) {
    set(view, |page| page.number = number);
}

fn answered(view: &ViewTest<Page>) -> Vec<u64> {
    view.read(|page, _| page.answered.take())
}

fn focused(view: &mut ViewTest<Page>) -> Option<SharedString> {
    view.focused_control()
}

#[gpui::test]
fn a_press_that_began_on_the_former_question_answers_nothing(cx: &mut TestAppContext) {
    let mut view = open(cx);
    let at = view.bounds("card::yes").center();
    let (left, none) = (MouseButton::Left, Modifiers::none());
    // The same question, drawn again while the button is held down, is answered.
    view.cx().simulate_mouse_down(at, left, none);
    ask(&mut view, 1);
    view.cx().simulate_mouse_up(at, left, none);
    view.settle();
    assert_eq!(answered(&view), [1]);
    // Another one is not, however long the button is held, nor is the first one that comes back.
    for asked in [&[2][..], &[3, 2]] {
        view.cx().simulate_mouse_down(at, left, none);
        for number in asked {
            ask(&mut view, *number);
        }
        view.advance(LONG);
        assert!(view.bounds("card::yes").contains(&at));
        view.cx().simulate_mouse_up(at, left, none);
        view.settle();
        assert!(answered(&view).is_empty(), "{asked:?}");
        view.click("card::yes");
        assert_eq!(answered(&view), [2]);
    }
}

/// No frame has shown the other question when the button goes up. What is called has the number of the
/// one that the person saw, by which the program knows that the press is not for the current one.
#[gpui::test]
fn a_press_before_the_next_frame_is_one_for_what_was_shown(cx: &mut TestAppContext) {
    let mut view = open(cx);
    let (button, modifiers) = (MouseButton::Left, Modifiers::none());
    let position = view.bounds("card::yes").center();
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
    view.update(|_, window, cx| {
        let page = cx.entity();
        window.defer(cx, move |window, cx| {
            window.dispatch_event(down.to_platform_input(), cx);
            page.update(cx, |page, cx| {
                page.number = 2;
                cx.notify();
            });
            window.dispatch_event(up.to_platform_input(), cx);
        });
    });
    view.settle();
    assert_eq!(view.read(|page, _| page.number), 2);
    assert_eq!(answered(&view), [1]);
}

/// `key` goes down, or is still down and repeats.
fn goes_down(view: &mut ViewTest<Page>, key: &'static str, is_held: bool) {
    let keystroke = Keystroke::parse(key).expect("a key");
    let down = KeyDownEvent {
        keystroke,
        is_held,
        prefer_character_input: false,
    };
    let down = down.to_platform_input();
    view.cx()
        .update(|window, cx| window.dispatch_event(down, cx));
    view.settle();
}

#[gpui::test]
fn a_key_that_is_held_over_the_change_answers_nothing(cx: &mut TestAppContext) {
    let mut view = open(cx);
    view.click("card::yes");
    assert_eq!(answered(&view), [1]);
    goes_down(&mut view, "enter", false);
    assert_eq!(answered(&view), [1]);
    ask(&mut view, 2);
    goes_down(&mut view, "enter", true);
    view.advance(LONG);
    goes_down(&mut view, "enter", true);
    // Also where the focus came to the answer meanwhile.
    view.update(|_, window, cx| layers::focus_next(window, cx));
    assert_eq!(focused(&mut view).as_deref(), Some("card::yes::2"));
    goes_down(&mut view, "enter", true);
    assert!(answered(&view).is_empty());
    let keystroke = Keystroke::parse("enter").expect("a key");
    let up = KeyUpEvent { keystroke }.to_platform_input();
    view.cx().update(|window, cx| window.dispatch_event(up, cx));
    view.press("enter");
    assert_eq!(answered(&view), [2]);
}

#[gpui::test]
fn the_card_keeps_the_focus_over_more_than_one_question(cx: &mut TestAppContext) {
    let mut view = open(cx);
    view.click("card::yes");
    assert_eq!(answered(&view), [1]);
    for number in 2..5 {
        ask(&mut view, number);
        assert_eq!(focused(&mut view).as_deref(), Some("card:asks"));
        view.advance(LONG);
        view.press("enter space");
        assert!(answered(&view).is_empty());
    }
    view.press("tab enter");
    assert_eq!(answered(&view), [4]);
}

/// Of a focus that the program gives a button, a card that asks takes this alone.
#[gpui::test]
fn the_program_says_whether_tab_stops_at_an_answer(cx: &mut TestAppContext) {
    let mut view = open(cx);
    for (stops, next) in [(true, "card::yes::1"), (false, "outside")] {
        view.update(|page, window, cx| {
            let own = ControlFocus::from(cx.focus_handle()).tab_stop(stops);
            page.owned = Some(own);
            window.focus(&page.home.clone(), cx);
            cx.notify();
        });
        view.press("tab");
        assert_eq!(focused(&mut view).as_deref(), Some(next));
    }
}

/// One question after another leaves nothing behind.
#[gpui::test]
fn many_questions_take_no_more_than_a_few(cx: &mut TestAppContext) {
    let mut view = open(cx);
    let mut ids = Vec::new();
    for number in 2..300 {
        ask(&mut view, number);
        let own = view.update(|_, window, cx| focus::ids(window, cx));
        ids.push(own.len());
    }
    // The card, its answer and the button beside it, and what the last frame had.
    assert!(ids.iter().all(|own| *own == ids[0]), "{ids:?}");
    assert!(ids[0] <= 4);
}

#[gpui::test]
fn another_question_takes_no_answer_at_once(cx: &mut TestAppContext) {
    let mut view = open(cx);
    view.click("card::yes");
    assert_eq!(answered(&view), [1]);
    // Another one, and the first one again.
    for number in [2, 1] {
        ask(&mut view, number);
        view.click("card::yes");
        view.press("tab enter");
        view.advance(LONG - MOMENT);
        view.click("card::yes");
        view.press("enter");
        assert!(answered(&view).is_empty(), "{number}");
        view.advance(MOMENT);
        view.press("enter");
        view.click("card::yes");
        assert_eq!(answered(&view), [number, number]);
    }
}

#[gpui::test]
fn enter_does_not_answer_the_question_that_came(cx: &mut TestAppContext) {
    for owned in [false, true] {
        let mut view = open(cx);
        view.update(|page, _, cx| {
            page.owned = owned.then(|| cx.focus_handle().into());
            cx.notify();
        });
        view.click("card::yes");
        view.press("enter");
        assert_eq!(answered(&view), [1, 1]);
        ask(&mut view, 2);
        assert_eq!(focused(&mut view).as_deref(), Some("card:asks"));
        view.press("enter space");
        view.advance(LONG);
        view.press("enter space");
        assert!(answered(&view).is_empty(), "{owned}");
        // The same question again takes nothing from its answer.
        view.press("tab");
        ask(&mut view, 2);
        view.press("enter");
        assert_eq!(answered(&view), [2], "{owned}");
    }
}

#[gpui::test]
fn a_focus_elsewhere_stays_when_the_question_changes(cx: &mut TestAppContext) {
    let mut view = open(cx);
    set(&mut view, |page| page.inside = true);
    for (id, number) in [("inside", 2), ("outside", 3)] {
        view.click(id);
        ask(&mut view, number);
        assert_eq!(focused(&mut view).as_deref(), Some(id));
    }
    // Nor does the card take it by a press.
    view.click("content");
    assert_eq!(focused(&mut view), None);
}

/// A window gives the focus back to what left the screen with it ([`focus::keep`]).
#[gpui::test]
fn a_card_that_comes_back_with_another_question_has_no_focus(cx: &mut TestAppContext) {
    for owned in [false, true] {
        comes_back(&mut open(cx), owned);
    }
}

fn comes_back(view: &mut ViewTest<Page>, owned: bool) {
    view.update(|page, _, cx| {
        page.owned = owned.then(|| cx.focus_handle().into());
        cx.notify();
    });
    view.click("card::yes");
    assert_eq!(answered(view), [1]);
    for (number, answers) in [(1, vec![1]), (2, vec![])] {
        set(view, |page| page.is_there = false);
        assert_eq!(focused(view), None);
        set(view, |page| (page.is_there, page.number) = (true, number));
        view.advance(LONG);
        view.press("enter");
        assert_eq!(answered(view), answers);
    }
}

#[gpui::test]
fn the_card_has_a_ring_where_the_answer_had_one(cx: &mut TestAppContext) {
    /// A colour that nothing else has.
    const RING: Hsla = Hsla {
        h: 0.83,
        s: 1.0,
        l: 0.5,
        a: 1.0,
    };
    let mut view = open(cx);
    // Around what lets the ground through a ring is a line, which a test can see.
    view.update_appearance(|appearance| {
        let light = Theme::light();
        let surface = light.surface.opacity(0.5);
        let theme = Theme {
            ring: RING,
            surface,
            ..light
        };
        appearance.register_theme("ringed", theme);
        appearance.set_theme(ThemeName::custom("ringed"));
    });
    let rings = |view: &mut ViewTest<Page>| {
        view.update(|_, window, _| {
            let quads = window.painted_quads().into_iter();
            quads.filter(|own| own.border_color == RING).count()
        })
    };
    for (keys, has_ring) in [("", false), ("enter", true)] {
        view.click("card::yes");
        view.press(keys);
        let number = view.read(|page, _| page.number + 1);
        ask(&mut view, number);
        assert_eq!(focused(&mut view).as_deref(), Some("card:asks"));
        assert_eq!(rings(&mut view) > 0, has_ring, "after {keys:?}");
        view.advance(LONG);
    }
}

#[gpui::test]
fn what_is_in_it_stays_for_another_question(cx: &mut TestAppContext) {
    let mut view = open(cx);
    let shown = view.elements();
    ask(&mut view, 2);
    assert_eq!(view.elements(), shown);
    let kept = view.read(|page, _| page.kept.take());
    assert!(kept.len() > 1);
    assert!(kept.iter().all(|own| *own == kept[0]), "{kept:?}");
}
