//! The window of a question's tests, and how the question looks: where it hangs, what it says, and
//! what scrolls when there is no room for all of it.
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, Context, FocusHandle, InputEvent, InteractiveElement, IntoElement,
    KeyDownEvent, KeyUpEvent, Keystroke, MouseButton, ParentElement, Pixels, Point, Render, Role,
    ScrollDelta, ScrollEvent, SharedString, Styled, TestAppContext, Window, actions, canvas, div,
    point, prelude::FluentBuilder, px,
};

use super::{Question, answer, question};
use crate::automation::Shown;
use crate::testing::{RenderProbe, ViewTest};
use crate::{AutomationId, Band, button, layers};

/// The wait of the answer that gives something, and a moment before its end.
pub(super) const WAIT: Duration = Duration::from_millis(1000);
pub(super) const NOT_YET: Duration = Duration::from_millis(999);

/// What the question says while the person has more of it to see.
pub(super) const FIRST: &str = "Scroll to see all of it first";

actions!(question_tests, [Behind]);

/// What happened, in order.
pub(super) type Log = Rc<RefCell<Vec<String>>>;

/// What a test draws in the page.
pub(super) type More = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// A window with a button and listeners of its own, and the questions that it asks.
pub(super) struct Page {
    pub(super) home: FocusHandle,
    /// The ids of the questions, in the order of the tree.
    pub(super) asks: Vec<&'static str>,
    /// A click on the button behind asks a question.
    pub(super) asks_on_click: bool,
    /// The answers leave the question where it is.
    pub(super) stays: bool,
    pub(super) facts: usize,
    /// The question is about nothing, and has no facts.
    pub(super) is_bare: bool,
    pub(super) name: SharedString,
    pub(super) place: SharedString,
    /// What the person chooses in the question, and the number of what they chose.
    pub(super) choice: Option<More>,
    pub(super) revision: u64,
    /// Drawn before the questions, and after them.
    pub(super) around: [Option<More>; 2],
    /// The page hears each key that goes down or up before what is in it does.
    pub(super) captures: bool,
    /// The root of the window stands in a ground.
    pub(super) is_grounded: bool,
    /// The page takes the focus in every frame, after the question.
    pub(super) steals: bool,
    /// The question is about another name in every frame.
    pub(super) is_restless: bool,
    frames: usize,
    pub(super) renders: RenderProbe,
    pub(super) log: Log,
}

/// Notes `what` in `log`.
pub(super) fn notes<E: ?Sized + 'static>(
    what: &'static str,
    log: &Log,
) -> impl Fn(&E, &mut Window, &mut App) + use<E> {
    let log = log.clone();
    move |_, _, _| log.borrow_mut().push(what.into())
}

/// What the program does with a key that nothing in the window took.
fn hears(log: &Log) -> impl Fn(&KeyDownEvent, &mut Window, &mut App) + use<> {
    let log = log.clone();
    move |event, window, cx| {
        log.borrow_mut().push("key down".into());
        if event.keystroke.key == "escape" {
            layers::escape(window, cx);
        }
    }
}

impl Page {
    /// The question `id`, whose answers are noted and take it away.
    fn question(&self, id: &'static str, cx: &Context<Self>) -> Question {
        let does = |what: &'static str| {
            let view = cx.weak_entity();
            move |_: &mut Window, cx: &mut App| {
                let _ = view.update(cx, |page, cx| {
                    page.log.borrow_mut().push(format!("{id} {what}"));
                    if !page.stays {
                        page.asks.retain(|asks| *asks != id);
                    }
                    cx.notify();
                });
            }
        };
        let (no, yes) = (answer("Not now", does("no")), answer("Share", does("yes")));
        let ask = question(id, "Share this folder?", no, yes)
            .asks(div().size(px(16.0)), "The program asks")
            .ready("It can be shared now")
            .see_first(FIRST)
            .revision(self.revision)
            .hangs_from(34.0);
        if self.is_bare {
            return ask;
        }
        let name = match self.is_restless {
            true => format!("notes {}", self.frames).into(),
            false => self.name.clone(),
        };
        let ask = ask.subject(name, self.place.clone());
        (0..self.facts).fold(ask, |ask, at| ask.fact(format!("The fact number {at}.")))
    }
}

impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.renders.bump();
        self.frames += 1;
        // Without it nothing hears the keys once the question that had the focus is gone.
        crate::focus::keep(&self.home, window, cx);
        let mut draws = |more: &Option<More>| more.as_ref().map(|more| more(window, cx));
        let [before, after] = [draws(&self.around[0]), draws(&self.around[1])];
        let choices: Vec<_> = self.asks.iter().map(|_| draws(&self.choice)).collect();
        let asks = self.asks.iter().zip(choices);
        let asks: Vec<_> = asks
            .map(|(id, choice)| self.question(id, cx).children(choice))
            .collect();
        let home = self.home.clone();
        let steals = move |_, window: &mut Window, cx: &mut App| window.focus(&home, cx);
        let steals = self.steals.then(|| canvas(steals, |_, (), _, _| {}));
        let behind = button("behind").label("Behind");
        let behind = behind.on_click(cx.listener(|page, _, _, cx| {
            page.log.borrow_mut().push("behind".into());
            if page.asks_on_click {
                page.asks.push("ask");
                cx.notify();
            }
        }));
        let log = &self.log;
        let root = div()
            .automation_id("page")
            .key_context("Page")
            .track_focus(&self.home)
            .size_full()
            .when(self.captures, |el| {
                el.capture_key_down(notes("captured", log))
                    .capture_key_up(notes("captured up", log))
            })
            .on_key_down(hears(log))
            .on_key_up(notes("key up", log))
            .on_action::<Behind>(notes("action", log))
            .on_mouse_down(MouseButton::Left, notes("press", log))
            .on_scroll(notes("wheel", log))
            .children(before)
            .child(behind)
            .children(asks)
            .children(after)
            .children(steals);
        match self.is_grounded {
            true => layers::ground(root).into_any_element(),
            false => root.into_any_element(),
        }
    }
}

/// The page in the window that the person has before them.
pub(super) fn page(cx: &mut TestAppContext) -> ViewTest<Page> {
    sized(cx, (800.0, 600.0))
}

fn sized(cx: &mut TestAppContext, size: (f32, f32)) -> ViewTest<Page> {
    let mut view = ViewTest::open(cx, size, |window, cx| {
        let home = cx.focus_handle();
        window.focus(&home, cx);
        Page {
            home,
            asks: Vec::new(),
            asks_on_click: false,
            stays: false,
            facts: 1,
            is_bare: false,
            name: "notes".into(),
            place: "/home/ana/notes".into(),
            choice: None,
            revision: 0,
            around: [None, None],
            captures: false,
            is_grounded: true,
            steals: false,
            is_restless: false,
            frames: 0,
            renders: RenderProbe::new(),
            log: Log::default(),
        }
    });
    view.activate();
    view
}

pub(super) fn set(view: &mut ViewTest<Page>, change: impl FnOnce(&mut Page)) {
    view.update(|page, _, cx| {
        change(page);
        cx.notify();
    });
}

/// The page with the question `ask`, which has just come.
pub(super) fn asked(cx: &mut TestAppContext) -> ViewTest<Page> {
    let mut view = page(cx);
    set(&mut view, |page| page.asks.push("ask"));
    view
}

/// What was noted since the last call.
pub(super) fn noted(view: &ViewTest<Page>) -> Vec<String> {
    view.read(|page, _| page.log.take())
}

/// What is noted of `answer` when a key gave it: the key goes up only once the question is gone.
pub(super) fn by_key(answer: &str) -> [String; 2] {
    [answer.to_owned(), "key up".to_owned()]
}

/// `key` goes down, or down again while it is held. Says whether it goes on to the system.
pub(super) fn key_down(view: &mut ViewTest<Page>, key: &'static str, is_held: bool) -> bool {
    let event = KeyDownEvent {
        keystroke: Keystroke::parse(key).expect("a key"),
        is_held,
        prefer_character_input: false,
    };
    let event = event.to_platform_input();
    let result = view
        .cx()
        .update(|window, cx| window.dispatch_event(event, cx));
    view.settle();
    result.propagate
}

pub(super) fn key_up(view: &mut ViewTest<Page>, key: &'static str) {
    let keystroke = Keystroke::parse(key).expect("a key");
    let event = KeyUpEvent { keystroke }.to_platform_input();
    view.cx()
        .update(|window, cx| window.dispatch_event(event, cx));
    view.settle();
}

pub(super) fn shown(view: &mut ViewTest<Page>, id: &str) -> Option<Shown> {
    view.elements().into_iter().find(|shown| shown.id == id)
}

/// Whether the answer that gives something looks as if it could be given.
pub(super) fn is_open(view: &mut ViewTest<Page>) -> bool {
    let button = shown(view, "ask-accept").expect("the button");
    !button.states.contains(&"disabled")
}

pub(super) fn centre(view: &mut ViewTest<Page>, id: &str) -> Point<Pixels> {
    view.bounds(id).center()
}

/// Turns the wheel over `id`.
pub(super) fn wheel(view: &mut ViewTest<Page>, id: &str, by: f32) {
    let position = centre(view, id);
    view.cx().simulate_event(ScrollEvent {
        position,
        delta: ScrollDelta::Pixels(point(px(0.0), px(by))),
        ..Default::default()
    });
    view.settle();
}

#[gpui::test]
fn it_hangs_from_the_bar_in_the_middle_of_the_window(cx: &mut TestAppContext) {
    let mut view = asked(cx);
    assert_eq!(view.layers(), [("ask".into(), Band::GUARD)]);
    let (page, ask) = (view.bounds("page"), view.bounds("ask"));
    assert_eq!(ask.size.width, px(420.0));
    assert_eq!(ask.center().x, page.center().x);
    assert_eq!(ask.top(), px(34.0 - 6.0), "a little over the bar");
    // The subject, its place, the facts and the buttons, one below the other.
    let below = ["ask-subject", "ask-place", "ask-fact-0", "ask-refuse"];
    let tops = below.map(|id| view.bounds(id).top());
    assert!(tops.is_sorted_by(|a, b| a < b), "{tops:?}");
    let (no, yes) = (view.bounds("ask-refuse"), view.bounds("ask-accept"));
    assert_eq!(no.top(), yes.top());
    assert!(no.right() < yes.left());
}

#[gpui::test]
fn assistive_technology_hears_all_of_it(cx: &mut TestAppContext) {
    let mut view = asked(cx);
    let shown = view.elements();
    let ask = shown.iter().find(|shown| shown.id == "ask");
    let ask = ask.expect("the question is an element");
    assert_eq!(ask.role, Some(Role::AlertDialog));
    assert_eq!(ask.name.as_deref(), Some("Share this folder?"));
    let said = "The program asks\nnotes\n/home/ana/notes\nThe fact number 0.";
    assert_eq!(ask.description.as_deref(), Some(said));
}

/// A name that would turn what follows it, a line break in one, and one written from the right.
#[gpui::test]
fn what_hides_in_the_subject_is_a_mark(cx: &mut TestAppContext) {
    let mut view = page(cx);
    set(&mut view, |page| {
        page.asks.push("ask");
        page.place = "/a\u{202e}b/\u{5d0}\u{5d1}/12/c\nd".into();
    });
    let shown = view.elements();
    let place = shown.iter().find(|shown| shown.id == "ask-place");
    let place = place.and_then(|place| place.value.clone());
    let marked = "/a\u{fffd}b/\u{5d0}\u{5d1}\u{200e}/12/c\u{fffd}d";
    assert_eq!(place.as_deref(), Some(marked));
}

/// Turns the wheel over what scrolls until nothing more comes.
fn to_the_end(view: &mut ViewTest<Page>) {
    for _ in 0..100 {
        let before = view.bounds("ask-place").top();
        wheel(view, "ask-facts", -5_000.0);
        if view.bounds("ask-place").top() == before {
            return;
        }
    }
    panic!("it has no end");
}

/// `ids` are in the panel, and the panel is in the window.
#[track_caller]
pub(super) fn all_in_view(view: &mut ViewTest<Page>, ids: &[&str]) {
    let (page, panel) = (view.bounds("page"), view.bounds("ask"));
    assert!(panel.is_contained_within(&page), "{panel:?} in {page:?}");
    for id in ids {
        let own = view.bounds(id);
        assert!(
            own.is_contained_within(&panel),
            "{id}: {own:?} in {panel:?}"
        );
    }
}

/// The question about a long path, in a window with everything at twice its size.
pub(super) fn at_twice_the_size(cx: &mut TestAppContext, size: (f32, f32)) -> ViewTest<Page> {
    let mut view = sized(cx, size);
    view.update_appearance(|own| own.zoom = 2.0);
    set(&mut view, |page| {
        page.asks.push("ask");
        page.place = format!("/home/{}/notes", "a-very-long-name".repeat(30)).into();
        page.facts = 4;
    });
    view
}

/// The title and the buttons stay in view, and what is between them scrolls.
#[gpui::test]
fn a_long_path_is_whole_in_a_small_window(cx: &mut TestAppContext) {
    let mut view = at_twice_the_size(cx, (500.0, 720.0));
    all_in_view(&mut view, &["ask-refuse", "ask-accept", "ask-facts"]);
    let (place, facts) = (view.bounds("ask-place"), view.bounds("ask-facts"));
    assert!(place.size.width <= facts.size.width, "it is not cut");
    // Of its 490 letters a line has no more than 40.
    assert!(place.size.height >= px(2.0 * 17.0 * 12.0), "{place:?}");
    let buttons = view.bounds("ask-refuse");
    assert!(facts.bottom() <= buttons.top());
    // All of it can be seen, down to the last fact.
    to_the_end(&mut view);
    let (last, facts) = (view.bounds("ask-fact-3"), view.bounds("ask-facts"));
    assert!(last.is_contained_within(&facts), "{last:?} in {facts:?}");
    assert_eq!(view.bounds("ask-refuse"), buttons);
    // With the keyboard too: Tab stops there.
    view.press("shift-tab");
    assert_eq!(view.focused_control().as_deref(), Some("ask-facts"));
    view.press("home");
    assert_eq!(view.bounds("ask-place"), place);
}

/// Who asks and the title scroll with the rest there.
#[gpui::test]
fn in_a_window_that_is_too_low_only_the_buttons_stay(cx: &mut TestAppContext) {
    let mut view = at_twice_the_size(cx, (500.0, 360.0));
    all_in_view(&mut view, &["ask-refuse", "ask-accept", "ask-facts"]);
    let facts = view.bounds("ask-facts");
    assert!(facts.size.height >= px(60.0), "some of it shows: {facts:?}");
    let top = view.bounds("ask-subject").top() - facts.top();
    assert!(top > px(2.0 * 40.0), "the title is in it: {top:?}");
    to_the_end(&mut view);
    let (last, facts) = (view.bounds("ask-fact-3"), view.bounds("ask-facts"));
    assert!(last.bottom() <= facts.bottom(), "{last:?} in {facts:?}");
}

#[gpui::test]
fn in_a_narrow_window_the_buttons_go_one_below_the_other(cx: &mut TestAppContext) {
    let mut view = sized(cx, (170.0, 600.0));
    set(&mut view, |page| page.asks.push("ask"));
    all_in_view(&mut view, &["ask-refuse", "ask-accept"]);
    let (no, yes) = (view.bounds("ask-refuse"), view.bounds("ask-accept"));
    assert!(no.bottom() < yes.top());
}

#[gpui::test]
fn tab_goes_round_the_buttons_alone(cx: &mut TestAppContext) {
    let mut view = asked(cx);
    let mut stops = vec![view.focused_control()];
    for key in ["tab", "tab", "shift-tab"] {
        view.press(key);
        stops.push(view.focused_control());
    }
    let stops: Vec<_> = stops.iter().flatten().collect();
    assert_eq!(
        stops,
        ["ask-refuse", "ask-accept", "ask-refuse", "ask-accept"]
    );
}
