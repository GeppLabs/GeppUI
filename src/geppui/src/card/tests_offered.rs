//! What a person had before them when the buttons of a card take a press ([`super::Card::asks`]).
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    Context, InputEvent, InteractiveElement, IntoElement, KeyDownEvent, Modifiers, MouseButton,
    MouseDownEvent, MouseUpEvent, ParentElement, Render, Styled, TestAppContext, Window, div,
    prelude::FluentBuilder, px,
};

use super::card;
use crate::automation::said;
use crate::testing::ViewTest;
use crate::{AutomationId, button, focus, layers};

const LONG: Duration = Duration::from_millis(500);
const NOT_YET: Duration = Duration::from_millis(499);
const REST: Duration = Duration::from_millis(1);

/// How much of the card is above its place when its title begins at the top of it, and when its button
/// ends at the bottom.
const TITLE: f32 = 13.0;
const BUTTON: f32 = 186.0;

/// A card of 306px in a place that is lower. Its title is from 13 to 33px, and its button from 253 to 293px.
struct Page {
    /// None for a card that asks nothing.
    number: Option<u64>,
    /// Where its place begins, and how much of it is above that, and to the left.
    from: f32,
    above: f32,
    aside: f32,
    high: f32,
    /// So much from the left on is under something.
    under: f32,
    answered: Rc<RefCell<Vec<u64>>>,
}

impl Page {
    /// The place shows the whole card.
    fn shows_all(&mut self) {
        (self.from, self.above, self.high) = (0.0, 0.0, 306.0);
    }
    /// The place begins one pixel below the top of the title, and the buttons stay where they are then.
    fn cuts_the_title(&mut self) {
        (self.from, self.above, self.high) = (TITLE + 1.0, TITLE + 1.0, 290.0);
    }
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (number, answered) = (self.number, self.answered.clone());
        let yes = button("yes").label("Yes").width(260.0).height(40.0, 8.0);
        let yes = yes.on_click(move |_, _, _| answered.borrow_mut().push(number.unwrap_or(0)));
        let content = div().automation_id("content").h(px(200.0));
        let own = card("card", "Go on?").child(content).button(yes);
        let own = own.when_some(number, |own, number| own.asks(number));
        let own = div()
            .relative()
            .top(px(-self.above))
            .left(px(-self.aside))
            .child(own);
        let over = div().absolute().top_0().left_0().bottom_0();
        let over = over.w(px(self.under)).occlude();
        div()
            .on_key_down(|event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "tab" {
                    layers::focus_next(window, cx);
                    cx.stop_propagation();
                }
            })
            .relative()
            .w(px(300.0))
            .pt(px(self.from))
            .child(div().h(px(self.high)).overflow_hidden().child(own))
            .children((self.under > 0.0).then_some(over))
    }
}

/// The card with its first 120px in view.
fn open(cx: &mut TestAppContext, number: Option<u64>) -> ViewTest<Page> {
    let mut view = ViewTest::open(cx, (400.0, 400.0), move |_, _| Page {
        number,
        from: 0.0,
        above: 0.0,
        aside: 0.0,
        high: 120.0,
        under: 0.0,
        answered: Rc::default(),
    });
    view.activate();
    view.cx().simulate_accessibility_activation();
    view
}

fn set(view: &mut ViewTest<Page>, change: impl FnOnce(&mut Page)) {
    view.update(|page, _, cx| {
        change(page);
        cx.notify();
    });
    view.settle();
}

fn goes_to(view: &mut ViewTest<Page>, above: f32) {
    set(view, |page| page.above = above);
}

fn answered(view: &ViewTest<Page>) -> Vec<u64> {
    view.read(|page, _| page.answered.take())
}

/// A press and its end with no frame in between, as the framework makes one of a press of assistive
/// technology; `clicks` of a pointer.
fn at_once(view: &mut ViewTest<Page>, clicks: usize) {
    let (button, modifiers) = (MouseButton::Left, Modifiers::none());
    let position = view.bounds("card::yes").center();
    let down = MouseDownEvent {
        button,
        position,
        modifiers,
        click_count: clicks,
        first_mouse: false,
    };
    let up = MouseUpEvent {
        button,
        position,
        modifiers,
        click_count: clicks,
    };
    view.cx().update(|window, cx| {
        window.dispatch_event(down.to_platform_input(), cx);
        window.dispatch_event(up.to_platform_input(), cx);
    });
    view.settle();
}

/// Presses the button in each way.
fn press_it(view: &mut ViewTest<Page>) -> Vec<u64> {
    view.click("card::yes");
    at_once(view, 1);
    let own = view.update(|page, window, cx| {
        let number = page.number.map(|number| format!("::{number}"));
        focus::handle(
            format!("card::yes{}", number.unwrap_or_default()),
            window,
            cx,
        )
    });
    view.update(|_, window, cx| window.focus(&own, cx));
    view.press("enter space");
    answered(view)
}

/// Whether the button looks turned off, as the elements say and as assistive technology is told: in this
/// frame and in the next.
fn is_off(view: &mut ViewTest<Page>) -> bool {
    let looks_off = |view: &mut ViewTest<Page>| {
        let shown = view.elements();
        let own = shown.iter().find(|own| own.id == "card::yes");
        let states = &own.expect("the button is an element").states;
        states.contains(&"disabled")
    };
    let was = looks_off(view);
    said();
    view.update(|_, window, _| window.refresh());
    let is_told = said() > 0;
    assert_eq!(looks_off(view), is_told);
    assert_eq!(was, is_told, "another frame was to come");
    is_told
}

#[gpui::test]
fn no_question_is_answered_whose_title_nobody_saw(cx: &mut TestAppContext) {
    let mut view = open(cx, Some(1));
    view.advance(LONG);
    goes_to(&mut view, BUTTON);
    view.advance(LONG);
    assert_eq!(press_it(&mut view), [1; 4], "its title was there first");
    // Another one of the same size, while the button is in view and the title is not.
    set(&mut view, |page| page.number = Some(2));
    assert!(is_off(&mut view));
    for _ in 0..3 {
        view.advance(LONG);
        assert!(press_it(&mut view).is_empty());
    }
    view.advance(LONG);
    view.assert_quiet();
    // Nor when all but the first two pixels of the title are there.
    goes_to(&mut view, TITLE + 2.0);
    view.advance(LONG);
    goes_to(&mut view, BUTTON);
    view.advance(LONG);
    assert!(is_off(&mut view));
    assert!(press_it(&mut view).is_empty());
    // The half second begins when the button comes into view after the title.
    goes_to(&mut view, TITLE);
    assert!(!is_off(&mut view));
    view.advance(LONG);
    goes_to(&mut view, BUTTON);
    assert!(!is_off(&mut view));
    assert!(press_it(&mut view).is_empty());
    view.advance(NOT_YET);
    assert!(press_it(&mut view).is_empty());
    view.advance(REST);
    assert_eq!(press_it(&mut view), [2; 4]);
    // What was seen is seen, for as long as the same question is asked.
    set(&mut view, |_| {});
    assert_eq!(press_it(&mut view), [2; 4]);
    set(&mut view, |page| page.number = Some(1));
    view.advance(LONG);
    assert!(press_it(&mut view).is_empty(), "the first one again");
}

/// The button is in view before the title: the time of the title is the last one.
#[gpui::test]
fn the_half_second_of_the_title_begins_with_all_of_it(cx: &mut TestAppContext) {
    let mut view = open(cx, Some(1));
    set(&mut view, Page::cuts_the_title);
    set(&mut view, |page| page.number = Some(2));
    let at = view.bounds("card::yes");
    view.advance(LONG);
    assert!(is_off(&mut view));
    set(&mut view, Page::shows_all);
    assert_eq!(view.bounds("card::yes"), at);
    assert!(!is_off(&mut view));
    view.advance(NOT_YET);
    assert!(press_it(&mut view).is_empty());
    view.advance(REST);
    assert_eq!(press_it(&mut view), [2; 4]);
}

/// A new question is there for less than the half second, as where a flow goes on to its end, and the
/// buttons are for longer.
#[gpui::test]
fn a_title_that_goes_before_its_time_was_not_seen(cx: &mut TestAppContext) {
    let mut view = open(cx, Some(1));
    for (number, in_view) in [(2, Duration::ZERO), (3, NOT_YET)] {
        set(&mut view, |page| {
            page.shows_all();
            page.number = Some(number);
        });
        view.advance(in_view);
        set(&mut view, Page::cuts_the_title);
        assert!(is_off(&mut view), "{number}");
        view.advance(LONG);
        assert!(press_it(&mut view).is_empty(), "{number}");
        // It comes again, and its time is a new one.
        set(&mut view, Page::shows_all);
        assert!(!is_off(&mut view), "{number}");
        view.advance(NOT_YET);
        assert!(press_it(&mut view).is_empty(), "{number}");
        view.advance(REST);
        set(&mut view, Page::cuts_the_title);
        assert!(!is_off(&mut view), "{number}");
        assert_eq!(press_it(&mut view), [number; 4]);
    }
}

/// Number 2 comes under something, and its title is out of view when that goes. The pointer is elsewhere.
#[gpui::test]
fn a_title_under_something_is_not_seen(cx: &mut TestAppContext) {
    // All of the card is, or only where the title begins.
    for under in [300.0, 40.0] {
        let mut view = open(cx, Some(1));
        view.hover("content");
        set(&mut view, |page| {
            page.shows_all();
            (page.number, page.under) = (Some(2), under);
        });
        view.advance(LONG);
        set(&mut view, |page| {
            page.cuts_the_title();
            page.under = 0.0;
        });
        assert!(is_off(&mut view), "{under}");
        view.advance(LONG);
        assert!(press_it(&mut view).is_empty(), "{under}");
        view.hover("content");
        // With the title in view the time begins when nothing is over it.
        set(&mut view, |page| {
            page.shows_all();
            page.under = under;
        });
        view.advance(LONG);
        // The buttons take no press, and look so.
        assert!(is_off(&mut view), "{under}");
        set(&mut view, |page| page.under = 0.0);
        assert!(!is_off(&mut view), "{under}");
        assert!(press_it(&mut view).is_empty(), "{under}");
        view.advance(NOT_YET);
        assert!(press_it(&mut view).is_empty(), "{under}");
        view.advance(REST);
        assert_eq!(press_it(&mut view), [2; 4], "{under}");
        // What was seen before stays seen.
        view.hover("content");
        set(&mut view, |page| page.under = under);
        set(&mut view, |page| {
            page.cuts_the_title();
            page.under = 0.0;
        });
        assert!(!is_off(&mut view), "{under}");
        assert_eq!(press_it(&mut view), [2; 4], "{under}");
    }
}

#[gpui::test]
fn a_question_that_is_all_in_view_looks_the_same_from_its_first_frame(cx: &mut TestAppContext) {
    let mut view = open(cx, Some(1));
    set(&mut view, |page| page.high = 306.0);
    let looks = view.elements();
    said();
    for number in 2..5 {
        set(&mut view, |page| page.number = Some(number));
        assert_eq!(view.elements(), looks);
    }
    assert_eq!(said(), 0, "no frame had the button turned off");
    // And waits no longer than a card that asks nothing.
    view.advance(NOT_YET);
    assert!(press_it(&mut view).is_empty());
    view.advance(REST);
    assert_eq!(press_it(&mut view), [4; 4]);
}

/// Over such a line a person scrolls, and nothing locks the card.
#[gpui::test]
fn in_a_place_lower_than_its_line_a_title_is_seen_part_by_part(cx: &mut TestAppContext) {
    let mut view = open(cx, Some(1));
    set(&mut view, |page| {
        (page.number, page.above, page.high) = (Some(2), TITLE, 12.0);
    });
    assert!(is_off(&mut view));
    goes_to(&mut view, TITLE + 8.0);
    assert!(!is_off(&mut view));
    set(&mut view, |page| (page.above, page.high) = (BUTTON, 120.0));
    view.advance(LONG);
    assert_eq!(press_it(&mut view), [2; 4]);
}

/// Where the place has room for the line a person can have it before them: half of it and then the other
/// half, as a fast scroll shows them, are not that.
#[gpui::test]
fn a_title_in_two_halves_was_not_seen(cx: &mut TestAppContext) {
    let mut view = open(cx, Some(1));
    set(&mut view, |page| {
        (page.number, page.high) = (Some(2), TITLE + 10.0);
    });
    view.advance(LONG);
    goes_to(&mut view, TITLE + 10.0);
    view.advance(LONG);
    set(&mut view, |page| (page.above, page.high) = (BUTTON, 120.0));
    view.advance(LONG);
    assert!(is_off(&mut view));
    assert!(press_it(&mut view).is_empty());
}

/// A title begins at its left: with that out of view nobody reads it.
#[gpui::test]
fn a_title_without_its_beginning_is_not_seen(cx: &mut TestAppContext) {
    let mut view = open(cx, Some(1));
    set(&mut view, |page| {
        (page.number, page.aside, page.high) = (Some(2), 40.0, 306.0);
    });
    view.advance(LONG);
    assert!(is_off(&mut view));
    assert!(press_it(&mut view).is_empty());
    set(&mut view, |page| page.aside = 0.0);
    view.advance(LONG);
    assert_eq!(press_it(&mut view), [2; 4]);
}

/// Without a number the title says what the card is about, and nobody has to have read it.
#[gpui::test]
fn a_card_that_asks_nothing_waits_for_no_title(cx: &mut TestAppContext) {
    let mut view = open(cx, None);
    set(&mut view, |page| (page.above, page.high) = (100.0, 206.0));
    assert!(!is_off(&mut view));
    view.advance(LONG);
    assert_eq!(press_it(&mut view), [0; 4]);
}

/// Something is over the card and goes, and the pointer was on that.
#[gpui::test]
fn what_was_over_the_buttons_is_not_what_a_person_presses_now(cx: &mut TestAppContext) {
    let mut view = open(cx, Some(1));
    set(&mut view, Page::shows_all);
    // The title was seen before that.
    view.advance(LONG);
    set(&mut view, |page| page.under = 300.0);
    view.advance(LONG);
    // While it is there nothing under it is pressed, and the pointer is over it from here on.
    at_once(&mut view, 1);
    assert!(answered(&view).is_empty());
    view.advance(LONG);
    set(&mut view, |page| page.under = 0.0);
    at_once(&mut view, 1);
    view.advance(NOT_YET);
    at_once(&mut view, 1);
    assert!(answered(&view).is_empty());
    view.advance(REST);
    at_once(&mut view, 1);
    assert_eq!(answered(&view), [1]);
    // With the pointer elsewhere no press is meant for it.
    view.hover("content");
    set(&mut view, |page| page.under = 300.0);
    set(&mut view, |page| page.under = 0.0);
    at_once(&mut view, 1);
    assert_eq!(answered(&view), [1]);
}

#[gpui::test]
fn the_second_press_of_a_double_click_is_no_answer(cx: &mut TestAppContext) {
    let mut view = open(cx, Some(1));
    set(&mut view, |page| page.high = 306.0);
    view.advance(LONG);
    for clicks in 1..4 {
        at_once(&mut view, clicks);
    }
    assert_eq!(answered(&view), [1]);
}

/// The person works in another program. What is in view then may be unseen, and a press on a second screen
/// still answers.
#[gpui::test]
fn in_another_window_a_title_counts_while_it_is_in_view(cx: &mut TestAppContext) {
    let mut view = open(cx, Some(1));
    set(&mut view, |page| {
        page.shows_all();
        page.number = Some(2);
    });
    view.deactivate();
    view.advance(LONG);
    assert!(!is_off(&mut view));
    assert_eq!(press_it(&mut view), [2; 4]);
    set(&mut view, Page::cuts_the_title);
    assert!(is_off(&mut view));
    view.advance(LONG);
    assert!(press_it(&mut view).is_empty());
    // The press that comes back to the window is one too, and the half second of the title begins there.
    set(&mut view, Page::shows_all);
    view.advance(LONG);
    view.activate();
    assert_eq!(press_it(&mut view), [2; 4]);
    view.advance(NOT_YET);
    set(&mut view, Page::cuts_the_title);
    assert!(is_off(&mut view));
    // What was seen before the person left stays seen.
    set(&mut view, Page::shows_all);
    view.advance(LONG);
    view.deactivate();
    set(&mut view, Page::cuts_the_title);
    assert!(!is_off(&mut view));
    assert_eq!(press_it(&mut view), [2; 4]);
}

#[gpui::test]
fn in_another_window_no_part_of_a_title_is_seen(cx: &mut TestAppContext) {
    let mut view = open(cx, Some(1));
    view.deactivate();
    set(&mut view, |page| {
        (page.number, page.above, page.high) = (Some(2), TITLE, 12.0);
    });
    goes_to(&mut view, TITLE + 8.0);
    assert!(is_off(&mut view));
    view.activate();
    assert!(
        is_off(&mut view),
        "only the last part of it was there since"
    );
    goes_to(&mut view, TITLE);
    assert!(!is_off(&mut view));
}

/// A card and another one whose button has the id that the first one has as a whole.
struct Two;

impl Render for Two {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let yes = || button("yes").label("Yes");
        div()
            .child(card("x::yes", "One").asks(1).button(yes()))
            .child(card("x", "Two").button(yes()))
    }
}

#[gpui::test]
fn no_card_has_the_focus_of_a_button(cx: &mut TestAppContext) {
    let mut view = ViewTest::open(cx, (400.0, 400.0), |_, _| Two);
    let own = view.update(|_, window, cx| focus::ids(window, cx));
    assert_eq!(own, ["x:.:.yes::yes::1", "x:.:.yes:asks", "x::yes"]);
}
