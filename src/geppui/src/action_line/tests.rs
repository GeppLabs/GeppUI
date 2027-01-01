use gpui::{
    Context, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Render,
    Role, Styled, TestAppContext, Window, div, prelude::FluentBuilder, px,
};

use super::action_line;
use crate::automation::Shown;
use crate::focus::ControlFocus;
use crate::testing::ViewTest;
use crate::{AutomationId, button, layers};

/// A line that opens, and says so to the page, or one that does not.
struct Page {
    is_open: bool,
    opens: bool,
    heard: Vec<bool>,
    text: &'static str,
    state: &'static str,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let heard = cx.listener(|page, open: &bool, _, cx| {
            page.heard.push(*open);
            page.is_open = *open;
            cx.notify();
        });
        div().w(px(240.0)).child(
            action_line("line", self.text, self.state)
                .open(self.is_open)
                .when(self.opens, |line| line.on_toggle(heard))
                .child(div().automation_id("inside").h(px(30.0))),
        )
    }
}

fn open(cx: &mut TestAppContext, opens: bool) -> ViewTest<Page> {
    ViewTest::open(cx, (300.0, 200.0), move |_, _| Page {
        is_open: false,
        opens,
        heard: Vec::new(),
        text: "Read a file whose path is longer than what this line has room for, by far",
        state: "Done",
    })
}

fn line(view: &mut ViewTest<Page>) -> Shown {
    let shown = view.elements();
    let line = shown.into_iter().find(|own| own.id == "line");
    line.expect("shown")
}

#[gpui::test]
fn it_opens_and_closes(cx: &mut TestAppContext) {
    let mut view = open(cx, true);
    let closed = line(&mut view);
    assert_eq!(closed.role, Some(Role::DisclosureTriangle));
    assert!(
        closed
            .name
            .is_some_and(|name| name.starts_with("Read a file"))
    );
    assert_eq!(closed.description.as_deref(), Some("Done"));
    assert_eq!(closed.states, ["collapsed"]);
    assert_eq!(closed.bounds.size, gpui::size(px(240.0), px(28.0)));
    assert!(!view.exists("inside"));
    view.click("line");
    assert_eq!(line(&mut view).states, ["expanded"]);
    assert!(view.bounds("inside").top() >= closed.bounds.bottom());
    // By the keyboard too.
    view.press("enter");
    assert!(!view.exists("inside"));
    assert_eq!(view.read(|page, _| page.heard.clone()), [true, false]);
}

#[gpui::test]
fn one_with_nothing_more_to_say_is_text(cx: &mut TestAppContext) {
    let mut view = open(cx, false);
    let own = line(&mut view);
    assert_eq!((own.role, own.states.len()), (Some(Role::Label), 0));
    assert_eq!(own.description.as_deref(), Some("Done"));
    view.click("line");
    assert!(view.read(|page, _| page.heard.is_empty()));
}

/// A name of a file from outside may have what turns the text after it, up to the state.
#[gpui::test]
fn its_texts_stand_in_their_own_order(cx: &mut TestAppContext) {
    for opens in [false, true] {
        let mut view = open(cx, opens);
        view.update(|page, _, cx| {
            (page.text, page.state) = ("Ran a\u{202e}txt.exe", "Failed\u{2066}");
            cx.notify();
        });
        let own = line(&mut view);
        assert_eq!(own.name.as_deref(), Some("Ran a\u{fffd}txt.exe"));
        assert_eq!(own.description.as_deref(), Some("Failed\u{fffd}"));
    }
}

/// A line between two buttons, with the focus of the page.
struct Owned {
    focus: FocusHandle,
    stops: bool,
    is_there: bool,
    heard: usize,
}

impl Render for Owned {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let heard = cx.listener(|page, _: &bool, _, _| page.heard += 1);
        let focus = ControlFocus::from(&self.focus).tab_stop(self.stops);
        let line = action_line("line", "Read a file", "Done").on_toggle(heard);
        div()
            .on_key_down(|event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "tab" {
                    layers::focus_next(window, cx);
                    cx.stop_propagation();
                }
            })
            .child(button("before").label("Before"))
            .children(self.is_there.then(|| line.focus(focus)))
            .child(button("after").label("After"))
    }
}

#[gpui::test]
fn who_owns_its_focus_says_when_it_has_it(cx: &mut TestAppContext) {
    let mut view = ViewTest::open(cx, (300.0, 200.0), |_, cx| Owned {
        focus: cx.focus_handle(),
        stops: false,
        is_there: true,
        heard: 0,
    });
    view.activate();
    let set = |view: &mut ViewTest<Owned>, change: fn(&mut Owned)| {
        view.update(|page, _, cx| {
            change(page);
            cx.notify();
        });
    };
    let has_it =
        |view: &mut ViewTest<Owned>| view.update(|page, window, _| page.focus.is_focused(window));
    view.click("before");
    view.press("tab");
    assert_eq!(view.focused_control().as_deref(), Some("after"));
    // Tab passes it over, and the page does not.
    view.update(|page, window, cx| window.focus(&page.focus, cx));
    assert!(has_it(&mut view));
    view.press("enter");
    assert_eq!(view.read(|page, _| page.heard), 1);
    // Such as scrolled out of what draws only what is in view.
    set(&mut view, |page| page.is_there = false);
    assert!(has_it(&mut view));
    set(&mut view, |page| page.is_there = true);
    view.press("enter");
    assert_eq!(view.read(|page, _| page.heard), 2);
    set(&mut view, |page| page.stops = true);
    view.click("before");
    assert!(!has_it(&mut view));
    view.press("tab");
    assert!(has_it(&mut view));
}
