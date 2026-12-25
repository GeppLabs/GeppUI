//! The layers of the library's own components: their order, and what Escape does to each.
use gpui::{
    App, Canvas, Context, IntoElement, ParentElement, Render, Styled, TestAppContext, Window,
    canvas, div, prelude::FluentBuilder,
};

use super::tests::Log;
use super::{Band, escape};
use crate::testing::ViewTest;
use crate::{
    AnchorHandle, anchor_probe, button, dialog, popover, select, toast, validation_bubble,
};

/// A window with a select, and each of the others when the test shows it.
#[derive(Default)]
struct Page {
    toast: bool,
    popover: bool,
    dialog: bool,
    bubble: bool,
    /// What the popover does on Escape, when it is not what a press outside does.
    own_escape: bool,
    chosen: &'static str,
    log: Vec<&'static str>,
    painted: Log,
    anchor: AnchorHandle,
}

impl Page {
    /// Notes `what` when it is painted.
    fn paints(&self, what: &'static str) -> Canvas<()> {
        let painted = self.painted.clone();
        canvas(
            |_, _, _| {},
            move |_, (), _, _| painted.borrow_mut().push(what),
        )
    }

    /// Notes `what` in the log.
    fn notes(
        &self,
        what: &'static str,
        cx: &Context<Self>,
    ) -> impl Fn(&mut Window, &mut App) + use<> {
        let view = cx.weak_entity();
        move |_, cx| {
            let _ = view.update(cx, |page, _| page.log.push(what));
        }
    }
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.painted.borrow_mut().clear();
        let view = cx.weak_entity();
        let options = vec![("a".into(), "First".into()), ("b".into(), "Second".into())];
        let choice = select("choice", options, self.chosen).on_change(move |value, _, cx| {
            let value = if value == "b" { "b" } else { "a" };
            let _ = view.update(cx, |page, cx| {
                page.chosen = value;
                cx.notify();
            });
        });
        let field = div().relative().w_full().child(choice);
        let field = field.when(self.bubble, |el| el.child(validation_bubble("Choose one")));
        let menu = popover("menu", &self.anchor)
            .on_dismiss(self.notes("menu left", cx))
            .when(self.own_escape, |menu| {
                menu.on_escape(self.notes("menu escaped", cx))
            })
            .child(self.paints("menu"))
            .child({
                let pressed = self.notes("item", cx);
                let item = button("menu-item").label("Item");
                item.on_click(move |_, window, cx| pressed(window, cx))
            });
        let ask = dialog("ask", "Ask").on_dismiss(self.notes("dialog left", cx));
        let ask = ask.child(self.paints("ask"));
        let ask = ask.child(button("ask-yes").label("Yes"));
        div()
            .size_full()
            .child(anchor_probe(&self.anchor))
            .child(field)
            .when(self.dialog, |el| el.child(ask))
            .when(self.popover, |el| el.child(menu))
            .when(self.toast, |el| el.child(toast("note", "Saved", 20.0)))
    }
}

fn open(cx: &mut TestAppContext) -> ViewTest<Page> {
    ViewTest::open(cx, (800.0, 600.0), |_, _| Page {
        chosen: "a",
        ..Page::default()
    })
}

fn set(view: &mut ViewTest<Page>, change: impl FnOnce(&mut Page)) {
    view.update(|page, _, cx| {
        change(page);
        cx.notify();
    });
}

#[gpui::test]
fn the_components_keep_their_order(cx: &mut TestAppContext) {
    let mut view = open(cx);
    // Each opens after the one that is to be above it.
    view.click("choice");
    set(&mut view, |page| page.dialog = true);
    set(&mut view, |page| page.popover = true);
    set(&mut view, |page| page.toast = true);
    let expected = [
        ("note".into(), Band::NOTICE),
        ("menu".into(), Band::MENU),
        ("ask".into(), Band::DIALOG),
        ("choice::list".into(), Band::LIST),
    ];
    assert_eq!(view.layers(), expected);
    let painted = view.read(|page, _| page.painted.borrow().clone());
    assert_eq!(painted, ["menu", "ask"]);
    // The list is above the dialog for the pointer too, and the popover below it.
    view.click("choice-option-b");
    assert_eq!(view.read(|page, _| page.chosen), "b");
    assert!(!view.exists("choice-option-b"));
    set(&mut view, |page| page.log.clear());
    view.click("menu-item");
    assert_eq!(view.read(|page, _| page.log.clone()), ["dialog left"]);
    set(&mut view, |page| (page.dialog, page.log) = (false, vec![]));
    view.click("menu-item");
    assert_eq!(view.read(|page, _| page.log.clone()), ["item"]);
}

#[gpui::test]
fn the_message_under_a_field_is_above_a_menu(cx: &mut TestAppContext) {
    let mut view = open(cx);
    set(&mut view, |page| page.bubble = true);
    set(&mut view, |page| page.popover = true);
    let expected = [
        ("menu".into(), Band::MENU),
        ("validation-bubble".into(), Band::DIALOG),
    ];
    assert_eq!(view.layers(), expected);
}

/// What a press outside does, unless the popover says what Escape does.
#[gpui::test]
fn escape_closes_the_innermost_component(cx: &mut TestAppContext) {
    let mut view = open(cx);
    let escapes = |view: &mut ViewTest<Page>| {
        let some = view.cx().update(escape);
        view.settle();
        let log = view.update(|page, _, _| std::mem::take(&mut page.log));
        (some, log)
    };
    set(&mut view, |page| page.toast = true);
    assert_eq!(escapes(&mut view), (false, vec![]));
    view.click("choice");
    set(&mut view, |page| (page.popover, page.dialog) = (true, true));
    assert!(view.exists("choice-option-b"));
    assert_eq!(escapes(&mut view), (true, vec![]));
    assert!(!view.exists("choice-option-b"), "the list is closed");
    assert_eq!(escapes(&mut view), (true, vec!["dialog left"]));
    set(&mut view, |page| page.dialog = false);
    assert_eq!(escapes(&mut view), (true, vec!["menu left"]));
    set(&mut view, |page| page.own_escape = true);
    assert_eq!(escapes(&mut view), (true, vec!["menu escaped"]));
}
