//! When the buttons of a card take a press, and whose they are.
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, Context, Div, InteractiveElement, IntoElement, KeyDownEvent, Modifiers,
    MouseButton, ParentElement, Pixels, Point, Render, Styled, TestAppContext, Window, div, point,
    prelude::FluentBuilder, px,
};

use super::{Card, card};
use crate::scrollbar::ScrollTarget;
use crate::testing::ViewTest;
use crate::{AutomationId, FlowPart, FlowParts, FlowState, PartKey, button, flow, layers};

/// A moment before the buttons of a card take a press, and the rest of the time until they do.
const NOT_YET: Duration = Duration::from_millis(499);
const REST: Duration = Duration::from_millis(1);

/// The buttons that were pressed.
type Pressed = Rc<RefCell<Vec<&'static str>>>;

/// A card with one wide button that says so when it is pressed.
fn asks(id: &'static str, pressed: &Pressed) -> Card {
    let pressed = pressed.clone();
    let yes = button("yes").label("Yes").width(260.0).height(40.0, 8.0);
    card(id, "Go on?").button(yes.on_click(move |_, _, _| pressed.borrow_mut().push(id)))
}

/// These cards, one below the other, in a place this high.
struct Cards {
    shown: Vec<&'static str>,
    high: Pixels,
    pressed: Pressed,
}

impl Render for Cards {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let cards = self.shown.iter().map(|id| asks(id, &self.pressed));
        div()
            .on_key_down(|event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "tab" {
                    layers::focus_next(window, cx);
                }
            })
            .w(px(300.0))
            .child(div().h(self.high).overflow_hidden().children(cards))
    }
}

fn cards(cx: &mut TestAppContext, shown: &[&'static str]) -> (ViewTest<Cards>, Pressed) {
    let (shown, pressed) = (shown.to_vec(), Pressed::default());
    let own = pressed.clone();
    let mut view = ViewTest::open(cx, (400.0, 400.0), move |_, _| Cards {
        shown,
        high: px(400.0),
        pressed: own,
    });
    view.activate();
    (view, pressed)
}

/// Presses where the pointer is, whatever is there now.
fn press_at<V: Render>(view: &mut ViewTest<V>, at: Point<Pixels>) {
    view.cx().simulate_click(at, Modifiers::none());
    view.settle();
}

/// The question was answered elsewhere, and the next one stands in its place.
#[gpui::test]
fn a_card_that_comes_under_the_pointer_takes_no_press_at_once(cx: &mut TestAppContext) {
    let (mut view, pressed) = cards(cx, &["one"]);
    view.advance(NOT_YET + REST);
    view.hover("one::yes");
    let at = view.bounds("one::yes").center();
    view.update(|page, _, cx| {
        page.shown = vec!["two"];
        cx.notify();
    });
    assert!(view.bounds("two::yes").contains(&at));
    let looks = view.elements();
    press_at(&mut view, at);
    // Nor by a key.
    view.update(|_, window, cx| layers::focus_next(window, cx));
    assert_eq!(view.focused_control().as_deref(), Some("two::yes"));
    view.press("enter space");
    view.advance(NOT_YET);
    press_at(&mut view, at);
    view.press("enter");
    assert!(pressed.borrow().is_empty());
    // A press that began too early is none when it ends.
    let (left, none) = (MouseButton::Left, Modifiers::none());
    view.cx().simulate_mouse_down(at, left, none);
    view.advance(REST);
    view.cx().simulate_mouse_up(at, left, none);
    view.settle();
    assert!(pressed.borrow().is_empty());
    // It says the same all the while.
    assert_eq!(view.elements(), looks);
    press_at(&mut view, at);
    view.press("enter");
    assert_eq!(*pressed.borrow(), ["two", "two"]);
}

/// Something comes above it, or goes, and what a person was about to press is another button.
#[gpui::test]
fn a_card_that_moves_takes_no_press_at_once(cx: &mut TestAppContext) {
    let (mut view, pressed) = cards(cx, &["one", "two"]);
    view.advance(NOT_YET + REST);
    let at = view.bounds("one::yes").center();
    view.update(|page, _, cx| {
        page.shown = vec!["two"];
        cx.notify();
    });
    assert!(view.bounds("two::yes").contains(&at));
    press_at(&mut view, at);
    view.advance(NOT_YET);
    press_at(&mut view, at);
    assert!(pressed.borrow().is_empty());
    view.advance(REST);
    // Drawn again where it is, it takes one.
    view.update(|_, _, cx| cx.notify());
    press_at(&mut view, at);
    assert_eq!(*pressed.borrow(), ["two"]);
}

#[gpui::test]
fn buttons_that_were_cut_off_take_no_press_at_once(cx: &mut TestAppContext) {
    let (mut view, pressed) = cards(cx, &["one"]);
    let set = |view: &mut ViewTest<Cards>, high: Pixels| {
        view.update(|page, _, cx| {
            page.high = high;
            cx.notify();
        });
    };
    set(&mut view, px(20.0));
    let at = view.bounds("one::yes").center();
    view.advance(NOT_YET + REST);
    set(&mut view, px(400.0));
    assert_eq!(view.bounds("one::yes").center(), at);
    press_at(&mut view, at);
    assert!(pressed.borrow().is_empty());
    view.advance(NOT_YET + REST);
    press_at(&mut view, at);
    assert_eq!(*pressed.borrow(), ["one"]);
}

/// The buttons of the two have the same id for the program.
#[gpui::test]
fn the_buttons_of_two_cards_are_apart(cx: &mut TestAppContext) {
    let (mut view, pressed) = cards(cx, &["one", "two"]);
    view.advance(NOT_YET + REST);
    view.click("one::yes");
    assert_eq!(view.focused_control().as_deref(), Some("one::yes"));
    view.press("enter tab");
    assert_eq!(view.focused_control().as_deref(), Some("two::yes"));
    view.press("enter");
    assert_eq!(*pressed.borrow(), ["one", "one", "two"]);
}

/// Lines of 40px, and a card at the end.
struct Parts(Pressed);

impl FlowParts for Parts {
    fn count(&self) -> usize {
        50
    }
    fn key(&self, index: usize) -> PartKey {
        index as PartKey
    }
    fn height(&self, _: usize, _: f32) -> f32 {
        40.0
    }
    fn render(&self, part: &FlowPart, _: &mut Window, _: &mut App) -> Option<AnyElement> {
        let line = || div().h(px(40.0)).child("A line").into_any_element();
        let is_last = part.index + 1 == self.count();
        Some(if is_last {
            asks("card", &self.0).into_any_element()
        } else {
            line()
        })
    }
}

/// A flow that stays at its end, 300px wide and 200px high.
struct Talk {
    state: FlowState,
    parts: Rc<Parts>,
    /// The program has more after the last part, until the control is pressed.
    goes_on: bool,
}

impl Render for Talk {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let talk = flow("talk", &self.state, self.parts.clone()).follows_end(0);
        let own = cx.entity().downgrade();
        let talk = talk.when(self.goes_on, |talk| {
            talk.goes_on("To the latest", move |_, cx| {
                let _ = own.update(cx, |talk, cx| has_more(talk, false, cx));
            })
        });
        let place: Div = div().w(px(300.0)).h(px(200.0));
        place.automation_id("place").child(talk)
    }
}

fn has_more(talk: &mut Talk, goes_on: bool, cx: &mut Context<Talk>) {
    talk.goes_on = goes_on;
    cx.notify();
}

fn talk(cx: &mut TestAppContext) -> (ViewTest<Talk>, Pressed) {
    let pressed = Pressed::default();
    let parts = Rc::new(Parts(pressed.clone()));
    let state = FlowState::new();
    let mut view = ViewTest::open(cx, (400.0, 400.0), move |_, _| Talk {
        state,
        parts,
        goes_on: false,
    });
    view.activate();
    (view, pressed)
}

#[gpui::test]
fn the_second_press_on_the_control_that_goes_to_the_end_is_none_on_a_card(cx: &mut TestAppContext) {
    let (mut view, pressed) = talk(cx);
    view.advance(NOT_YET + REST);
    let at = view.bounds("talk-to-end").center();
    view.click("talk-to-end");
    assert!(view.bounds("card::yes").contains(&at));
    press_at(&mut view, at);
    assert!(pressed.borrow().is_empty());
    view.advance(NOT_YET + REST);
    press_at(&mut view, at);
    assert_eq!(*pressed.borrow(), ["card"]);
}

/// The control of a flow whose program has more stands over the last part also at the end, and goes when
/// the program has no more: at a press of it, or by itself. Nothing in the flow moves then.
#[gpui::test]
fn a_press_on_the_control_of_more_is_none_on_the_card_below_it(cx: &mut TestAppContext) {
    for by_itself in [false, true] {
        let (mut view, pressed) = talk(cx);
        view.update(|talk, _, cx| {
            talk.state.scroll_to_end();
            has_more(talk, true, cx);
        });
        view.settle();
        view.advance(NOT_YET + REST);
        let (yes, at) = (
            view.bounds("card::yes"),
            view.bounds("talk-to-end").center(),
        );
        assert!(yes.contains(&at));
        view.cx().simulate_mouse_move(at, None, Modifiers::none());
        if by_itself {
            view.update(|talk, _, cx| has_more(talk, false, cx));
        } else {
            press_at(&mut view, at);
        }
        view.settle();
        assert!(!view.exists("talk-to-end"));
        assert_eq!(view.bounds("card::yes"), yes);
        press_at(&mut view, at);
        view.advance(NOT_YET);
        press_at(&mut view, at);
        assert!(pressed.borrow().is_empty(), "{by_itself}");
        view.advance(REST);
        press_at(&mut view, at);
        assert_eq!(*pressed.borrow(), ["card"]);
    }
}

/// Beside the control the button is as any other.
#[gpui::test]
fn beside_the_control_of_more_the_card_takes_a_press(cx: &mut TestAppContext) {
    let (mut view, pressed) = talk(cx);
    view.update(|talk, _, cx| {
        talk.state.scroll_to_end();
        has_more(talk, true, cx);
    });
    view.settle();
    view.advance(NOT_YET + REST);
    let at = view.bounds("card::yes").origin + point(px(5.0), px(5.0));
    press_at(&mut view, at);
    assert_eq!(*pressed.borrow(), ["card"]);
}

/// A card is drawn as soon as its first line is in view, and its buttons are at its other end.
#[gpui::test]
fn the_time_begins_when_the_buttons_come_into_view(cx: &mut TestAppContext) {
    let (mut view, pressed) = talk(cx);
    let goes_to = |view: &mut ViewTest<Talk>, away: Pixels| {
        view.update(|talk, _, cx| {
            let end = talk.state.max_offset().y;
            talk.state.set_offset(point(px(0.0), away - end));
            cx.notify();
        });
    };
    // So far that the title alone is in view. What is out of it is measured on the way there.
    let high = px(60.0);
    goes_to(&mut view, px(0.0));
    goes_to(&mut view, high);
    let place = view.bounds("place");
    assert!(view.bounds("card").top() < place.bottom());
    assert!(view.bounds("card::yes").top() >= place.bottom());
    view.advance(NOT_YET + REST);
    goes_to(&mut view, px(0.0));
    let at = view.bounds("card::yes").center();
    press_at(&mut view, at);
    assert!(pressed.borrow().is_empty());
    view.advance(NOT_YET + REST);
    press_at(&mut view, at);
    assert_eq!(*pressed.borrow(), ["card"]);
}
