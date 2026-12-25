//! The window of the tests of the keyboard and of two layers at once: the library's own components
//! in a program that hears Tab, Shift+Tab and Escape, and closes what is dismissed.
use gpui::{
    App, Context, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    Render, Styled, TestAppContext, Window, div, prelude::FluentBuilder, px, relative,
};

use super::{Band, Layer, escape, focus_next, focus_previous, layer};
use crate::testing::ViewTest;
use crate::{
    AnchorHandle, AutomationId, Dialog, Popover, Select, anchor_probe, button, dialog, menu_item,
    popover, select,
};

/// The controls of the dialog `ask`, in their order.
pub(super) const ASK: [&str; 3] = ["ask-close", "ask-yes", "choice"];
/// The items of a menu.
const MENU: [&str; 2] = ["menu-a", "menu-b"];
/// The open list of the select, which is in the dialog `ask` or in the popover `form`.
pub(super) const LIST: &str = "choice::list";

/// A window with two controls of its own, and the layers that the test opens.
pub(super) struct Page {
    focus: FocusHandle,
    /// What is open, by the id of its layer; it goes when it is dismissed. `ask` and `later` are
    /// dialogs, `form` is a popover, `menu` is a menu and `ask-menu` one in the dialog `ask`.
    pub(super) open: Vec<&'static str>,
    /// The dialog `ask` has no handler for a dismissal.
    pub(super) deaf: bool,
    /// The control that `ask` names for the focus when it opens.
    pub(super) first: Option<&'static str>,
    /// An exclusive layer above all of these: its panel's handle and its controls.
    pub(super) guard: Option<(FocusHandle, &'static [&'static str])>,
    /// A handle that two elements track, one on each side of the control `before`.
    pub(super) twice: Option<FocusHandle>,
    anchors: [AnchorHandle; 2],
}

impl Page {
    /// Closes the layer `id`.
    fn closes(
        &self,
        id: &'static str,
        cx: &Context<Self>,
    ) -> impl Fn(&mut Window, &mut App) + use<> {
        let view = cx.weak_entity();
        move |_, cx| {
            let _ = view.update(cx, |page, cx| {
                page.open.retain(|open| *open != id);
                cx.notify();
            });
        }
    }

    fn menu(&self, id: &'static str, cx: &Context<Self>) -> Option<Popover> {
        self.open.contains(&id).then(|| {
            popover(id, &self.anchors[0])
                .menu(MENU.map(Into::into).to_vec())
                .on_dismiss(self.closes(id, cx))
                .children(MENU.map(|id| menu_item(id, id)))
        })
    }

    fn form(&self, cx: &Context<Self>) -> Option<Popover> {
        self.open.contains(&"form").then(|| {
            popover("form", &self.anchors[1])
                .on_dismiss(self.closes("form", cx))
                .child(choice())
        })
    }

    fn ask(&self, window: &Window, cx: &mut Context<Self>) -> Option<Dialog> {
        if !self.open.contains(&"ask") {
            return None;
        }
        let first = self.first.map(|id| crate::focus::handle(id, window, cx));
        let ask = dialog("ask", "Ask")
            .child(button("ask-yes").label("Yes"))
            .child(choice())
            .children(self.menu("ask-menu", cx));
        Some(
            ask.when_some(first, |ask, first| ask.initial_focus(&first))
                .when(!self.deaf, |ask| ask.on_dismiss(self.closes("ask", cx))),
        )
    }

    fn later(&self, cx: &Context<Self>) -> Option<Dialog> {
        self.open.contains(&"later").then(|| {
            dialog("later", "Later")
                .on_dismiss(self.closes("later", cx))
                .child(button("later-yes").label("Yes"))
        })
    }

    fn guard(&self) -> Option<Layer> {
        let (panel, controls) = self.guard.as_ref()?;
        let inside = div().id("guard").track_focus(panel).size_full();
        let inside = inside.children(controls.iter().map(|id| button(*id).label(*id)));
        Some(layer("guard", Band::LIST, inside).exclusive(panel))
    }
}

fn choice() -> Select {
    let options = vec![("a".into(), "First".into()), ("b".into(), "Second".into())];
    select("choice", options, "a")
}

/// What the program does with a key that no component keeps for itself.
fn hears(event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
    match (&*event.keystroke.key, event.keystroke.modifiers.shift) {
        ("tab", false) => focus_next(window, cx),
        ("tab", true) => focus_previous(window, cx),
        ("escape", _) => {
            escape(window, cx);
        }
        _ => {}
    }
}

impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Without it nothing hears the keys once the control that has the focus is gone.
        crate::focus::keep(&self.focus, window, cx);
        // The menu opens under the left half of the window and the form under the right one.
        let half = |anchor: &AnchorHandle| {
            let half = div().relative().w(relative(0.5)).h(px(20.0));
            half.child(anchor_probe(anchor))
        };
        let twin = |id: &'static str| {
            let handle = self.twice.as_ref()?;
            Some(div().id(id).track_focus(handle))
        };
        div()
            .automation_id("page")
            .track_focus(&self.focus)
            .size_full()
            .on_key_down(hears)
            .child(div().flex().children(self.anchors.iter().map(half)))
            .children(twin("twin-above"))
            .child(button("before").label("Before"))
            .children(twin("twin-below"))
            .children(self.ask(window, cx))
            .children(self.later(cx))
            .children(self.form(cx))
            .children(self.menu("menu", cx))
            .children(self.guard())
            .child(button("after").label("After"))
    }
}

pub(super) fn page(cx: &mut TestAppContext) -> ViewTest<Page> {
    ViewTest::open(cx, (800.0, 600.0), |window, cx| {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Page {
            focus,
            open: Vec::new(),
            deaf: false,
            first: None,
            guard: None,
            twice: None,
            anchors: Default::default(),
        }
    })
}

pub(super) fn set(view: &mut ViewTest<Page>, change: impl FnOnce(&mut Page, &mut App)) {
    view.update(|page, _, cx| {
        change(page, cx);
        cx.notify();
    });
}

/// Opens the layer `id`.
pub(super) fn open(view: &mut ViewTest<Page>, id: &'static str) {
    if id == LIST {
        view.click("choice");
    } else {
        set(view, |page, _| page.open.push(id));
    }
}

/// Closes the layer `id`, without a word of the person.
pub(super) fn close(view: &mut ViewTest<Page>, id: &'static str) {
    set(view, |page, _| page.open.retain(|open| *open != id));
}

/// Puts the focus on the control `id`, whatever is open above it.
pub(super) fn put(view: &mut ViewTest<Page>, id: &'static str) {
    view.update(|_, window, cx| {
        let handle = crate::focus::handle(id, window, cx);
        window.focus(&handle, cx);
    });
    assert_eq!(at(view), id);
}

/// The control that has the focus; nothing when what has it is no control.
pub(super) fn at(view: &mut ViewTest<Page>) -> String {
    let control = view.focused_control();
    control.map(|id| id.to_string()).unwrap_or_default()
}

/// Where the focus is after each press of `key`.
pub(super) fn walk(view: &mut ViewTest<Page>, key: &str, presses: usize) -> Vec<String> {
    let step = |_| {
        view.press(key);
        at(view)
    };
    (0..presses).map(step).collect()
}
