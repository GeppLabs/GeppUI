//! The message bar: how its message is said, its actions by pointer and keyboard, the focus it
//! leaves alone, and its layout above the content of a wide and a narrow panel.
use gpui::{
    Bounds, Context, Element, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, Pixels, Render, Role, Styled, TestAppContext, Window,
    accesskit::{Live, Node},
    div, px,
};

use super::{Announce, MessageBar, message_bar, said};
use crate::testing::ViewTest;
use crate::{AutomationId, button};

const MESSAGE: &str = "These notes changed.";

/// A panel that holds the focus and moves it with Tab, with a bar above its content.
struct Panel {
    focus: FocusHandle,
    open: bool,
    actions: bool,
    /// What the test asks of the bar.
    with: fn(MessageBar) -> MessageBar,
    answers: Vec<&'static str>,
}

impl Render for Panel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let answer = |id: &'static str, label: &'static str| {
            button(id)
                .label(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.answers.push(id);
                    cx.notify();
                }))
        };
        let bar = self.open.then(|| {
            let mut bar = message_bar("notes-bar", MESSAGE);
            if self.actions {
                bar = bar
                    .action(answer("notes-take", "Take"))
                    .action(answer("notes-keep", "Keep"));
            }
            (self.with)(bar)
        });
        // More than the panel holds: it gets what the bar leaves.
        let content = div().automation_id("notes-content").h(px(1000.0));
        div()
            .id("panel")
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .flex_col()
            .on_key_down(|e: &KeyDownEvent, window, cx| {
                if e.keystroke.key == "tab" {
                    window.focus_next(cx);
                }
            })
            .children(bar)
            .child(content)
    }
}

fn open(
    cx: &mut TestAppContext,
    width: f32,
    with: fn(MessageBar) -> MessageBar,
) -> ViewTest<Panel> {
    ViewTest::open(cx, (width, 200.0), move |window, cx| {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Panel {
            focus,
            open: true,
            actions: true,
            with,
            answers: Vec::new(),
        }
    })
}

#[gpui::test]
fn the_message_is_said_as_the_caller_asks(cx: &mut TestAppContext) {
    type With = fn(MessageBar) -> MessageBar;
    let cases: [(With, &str, Role, Live); 4] = [
        (|bar| bar, "notes-bar-message", Role::Status, Live::Polite),
        (
            |bar| bar.announce(Announce::Alert),
            "notes-bar-message",
            Role::Alert,
            Live::Assertive,
        ),
        // Read, not said.
        (
            |bar| bar.announce(Announce::Quiet),
            "notes-bar-message",
            Role::Label,
            Live::Off,
        ),
        (
            |bar| bar.message_id("notes-bar-second"),
            "notes-bar-second",
            Role::Status,
            Live::Polite,
        ),
    ];
    for (with, id, role, live) in cases {
        let mut view = open(cx, 480.0, with);
        let shown = view.elements();
        let find = |id: &str| shown.iter().find(|e| e.id == id);
        let message = find(id).expect("the message has its id");
        let how = (message.role, message.live);
        assert_eq!(how, (Some(role), Some(live)), "{id}");
        assert_eq!(message.name.as_deref(), Some(MESSAGE), "{id}");
        let bar = find("notes-bar").expect("the bar has its id");
        assert_eq!((bar.role, bar.name.as_ref()), (None, None), "said once");
    }
}

/// The test above reads the library's own record; this one the node the platform gets.
#[test]
fn the_message_s_node_has_its_words_and_how_to_say_them() {
    for (announce, role, value, live) in [
        (Announce::Status, Role::Status, None, Live::Polite),
        (Announce::Alert, Role::Alert, None, Live::Assertive),
        // A label's words are its value; `Off` keeps it quiet inside an element that is said.
        (Announce::Quiet, Role::Label, Some(MESSAGE), Live::Off),
    ] {
        let message = said("notes-bar-message".into(), MESSAGE.into(), announce);
        assert_eq!(message.a11y_role(), Some(role));
        let mut node = Node::new(role);
        message.write_a11y_info(&mut node);
        assert_eq!(node.label(), Some(MESSAGE), "{announce:?}");
        assert_eq!(node.value(), value, "{announce:?}");
        assert_eq!(node.live(), Some(live), "{announce:?}");
    }
}

#[gpui::test]
fn the_actions_answer_by_pointer_and_by_keyboard_in_their_order(cx: &mut TestAppContext) {
    let mut view = open(cx, 480.0, |bar| bar);
    view.click("notes-keep");
    view.update(|panel, window, cx| window.focus(&panel.focus, cx));
    view.press("tab");
    assert_eq!(view.focused_control().as_deref(), Some("notes-take"));
    view.press("enter tab");
    assert_eq!(view.focused_control().as_deref(), Some("notes-keep"));
    view.press("space");
    assert_eq!(
        view.read(|panel, _| panel.answers.clone()),
        ["notes-keep", "notes-take", "notes-keep"]
    );
}

#[gpui::test]
fn a_bar_that_comes_or_goes_leaves_the_focus_where_it_was(cx: &mut TestAppContext) {
    let mut view = open(cx, 480.0, |bar| bar);
    for open in [false, true] {
        view.update(|panel, _, cx| {
            panel.open = open;
            cx.notify();
        });
        view.settle();
        assert_eq!(view.exists("notes-bar"), open);
        assert!(view.update(|panel, window, _| panel.focus.is_focused(window)));
    }
}

fn holds(outer: Bounds<Pixels>, inner: Bounds<Pixels>) -> bool {
    outer.left() <= inner.left()
        && outer.top() <= inner.top()
        && inner.right() <= outer.right()
        && inner.bottom() <= outer.bottom()
}

#[gpui::test]
fn a_bar_is_as_tall_as_its_message_above_content_that_wants_all(cx: &mut TestAppContext) {
    let mut view = open(cx, 480.0, |bar| bar);
    view.update(|panel, _, cx| {
        panel.actions = false;
        cx.notify();
    });
    assert!(!view.exists("notes-take"));
    let bar = view.bounds("notes-bar");
    // A line of 16, 6 above and below it, and the border under them.
    assert_eq!(bar.size.height, px(29.0));
    assert!(holds(bar, view.bounds("notes-bar-message")));
    assert_eq!(view.bounds("notes-content").top(), bar.bottom());
}

#[gpui::test]
fn the_actions_go_under_the_message_where_the_panel_is_narrow(cx: &mut TestAppContext) {
    // Wide enough for all in a row; for the message or the actions; for one part at a time.
    for (width, under) in [(480.0, false), (200.0, true), (100.0, true)] {
        let mut view = open(cx, width, |bar| bar);
        let bar = view.bounds("notes-bar");
        let message = view.bounds("notes-bar-message");
        let (take, keep) = (view.bounds("notes-take"), view.bounds("notes-keep"));
        for part in [message, take, keep] {
            assert!(holds(bar, part), "{width}: {part:?} inside {bar:?}");
        }
        assert_eq!(take.top() >= message.bottom(), under, "{width}");
        assert_eq!(take.left() >= message.right(), !under, "{width}");
        assert_eq!(view.bounds("notes-content").top(), bar.bottom(), "{width}");
    }
}
