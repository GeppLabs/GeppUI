//! The announcer: each message once, the same words again too, and nothing on screen.
use gpui::{
    Context, IntoElement, ParentElement, Render, Role, Styled, TestAppContext, Window,
    accesskit::Live, div, px,
};

use super::{Announcer, KEPT, WAITING};
use crate::testing::{ViewTest, counted};
use crate::{Announce, AutomationId};

/// The announcer, and how many messages had been said at each frame.
struct Page(Announcer, Vec<u64>);

impl Render for Page {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let content = div().automation_id("content").h(px(10.0));
        let messages = self.0.element(window);
        self.1.push(self.0.count);
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(3.0))
            .child(messages)
            .child(content)
    }
}

fn open(cx: &mut TestAppContext) -> ViewTest<Page> {
    ViewTest::open(cx, (200.0, 100.0), |_, _| {
        Page(Announcer::new("said"), Vec::new())
    })
}

fn say(view: &mut ViewTest<Page>, messages: &[(Announce, &'static str)]) {
    view.update(|page, _, cx| {
        for (how, words) in messages {
            page.0.say(*how, *words);
        }
        cx.notify();
    });
}

/// The elements that say something in the last frame: their id, how, and their words.
fn said(view: &mut ViewTest<Page>) -> Vec<(String, Announce, String)> {
    let shown = view.elements().into_iter().filter(|e| e.live.is_some());
    let way = |role, live| match (role, live) {
        (Some(Role::Status), Some(Live::Polite)) => Announce::Status,
        (Some(Role::Alert), Some(Live::Assertive)) => Announce::Alert,
        other => panic!("{other:?}"),
    };
    let words = |e: &crate::automation::Shown| e.name.clone().expect("words").to_string();
    shown
        .map(|e| (e.id.to_string(), way(e.role, e.live), words(&e)))
        .collect()
}

/// The same without the ids.
fn ways(view: &mut ViewTest<Page>) -> Vec<(Announce, String)> {
    let said = said(view).into_iter();
    said.map(|(_, how, words)| (how, words)).collect()
}

#[gpui::test]
fn each_message_is_an_element_of_its_own(cx: &mut TestAppContext) {
    let mut view = open(cx);
    assert_eq!(said(&mut view), []);
    let own = |number: u64, how, words: &str| (format!("said-{number}"), how, words.to_string());
    say(&mut view, &[(Announce::Alert, "Refused")]);
    let first = own(1, Announce::Alert, "Refused");
    assert_eq!(said(&mut view), std::slice::from_ref(&first));
    // Drawn again, it is the element it was, so nothing is said again.
    say(&mut view, &[]);
    assert_eq!(said(&mut view), std::slice::from_ref(&first));
    // The same words again are another message.
    say(&mut view, &[(Announce::Alert, "Refused")]);
    say(
        &mut view,
        &[(Announce::Status, "Saved"), (Announce::Quiet, "Reading")],
    );
    let all = [
        first,
        own(2, Announce::Alert, "Refused"),
        own(3, Announce::Status, "Saved"),
    ];
    assert_eq!(said(&mut view), all);
}

/// The order and the ways of those that come together, one new message in each frame.
#[gpui::test]
fn alerts_come_first_and_one_message_with_each_frame(cx: &mut TestAppContext) {
    use Announce::{Alert, Status};
    let mut view = open(cx);
    let together = [
        (Status, "Copied"),
        (Alert, "Refused"),
        (Status, "Listed"),
        (Alert, "Not saved"),
    ];
    say(&mut view, &together);
    let frames = view.read(|page, _| page.1.clone());
    assert_eq!(frames[frames.len() - 4..], [1, 2, 3, 4], "one with each");
    let order = [
        (Alert, "Refused"),
        // It would cut the first one.
        (Status, "Not saved"),
        (Status, "Copied"),
        (Status, "Listed"),
    ];
    let order = order.map(|(how, words)| (how, words.to_owned()));
    assert_eq!(ways(&mut view), order);
    view.assert_quiet();
}

#[gpui::test]
fn words_that_wait_already_are_said_once(cx: &mut TestAppContext) {
    use Announce::{Alert, Status};
    let mut view = open(cx);
    let again = [Status, Alert, Status].map(|how| [(how, "Refused"), (Status, "Read")]);
    say(&mut view, again.as_flattened());
    let once = [(Alert, "Refused"), (Status, "Read")];
    let once = once.map(|(how, words)| (how, words.to_owned()));
    assert_eq!(ways(&mut view), once);
}

/// Nothing is drawn for long: the newest messages wait, and an alert gives way to alerts alone.
#[test]
fn what_waits_for_a_frame_is_bounded() {
    let mut voice = Announcer::new("said");
    let waits = |voice: &mut Announcer| -> Vec<String> {
        let words = std::iter::from_fn(|| voice.next()).map(|(_, words)| words.to_string());
        words.collect()
    };
    voice.say(Announce::Alert, "Refused");
    for number in 0..WAITING + 3 {
        voice.say(Announce::Status, format!("Read {number}"));
    }
    let last = (4..WAITING + 3).map(|number| format!("Read {number}"));
    let newest: Vec<String> = std::iter::once("Refused".into()).chain(last).collect();
    assert_eq!(waits(&mut voice), newest);
    for number in 0..=WAITING {
        voice.say(Announce::Alert, format!("Refused {number}"));
        voice.say(Announce::Status, "Read");
    }
    let alerts = (1..=WAITING).map(|number| format!("Refused {number}"));
    assert_eq!(waits(&mut voice), alerts.collect::<Vec<_>>());
}

#[gpui::test]
fn the_last_messages_stay_and_the_older_ones_go(cx: &mut TestAppContext) {
    let mut view = open(cx);
    for _ in 0..KEPT + 2 {
        say(&mut view, &[(Announce::Status, "Saved")]);
    }
    let ids: Vec<String> = said(&mut view).into_iter().map(|(id, ..)| id).collect();
    let kept = (3..).take(KEPT).map(|number| format!("said-{number}"));
    assert_eq!(ids, kept.collect::<Vec<_>>());
}

#[gpui::test]
fn it_shows_nothing_and_takes_no_room(cx: &mut TestAppContext) {
    let mut view = open(&mut counted(cx));
    let place = |view: &mut ViewTest<Page>| view.bounds("content");
    let before = place(&mut view);
    assert_eq!(before.top(), px(0.0), "not even the gap of a sibling");
    say(&mut view, &[(Announce::Status, "Saved")]);
    assert_eq!(place(&mut view), before);
    assert_eq!(view.shaped_lines(), 0, "nor a word of it drawn");
}
