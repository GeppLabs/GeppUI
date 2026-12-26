//! The program of the tests of the views: a window with areas, a view of some notes in one of them
//! and another view that the first one can open.
use gpui::{
    App, AppContext, Context, Entity, FocusHandle, Focusable, InteractiveElement, IntoElement,
    KeyDownEvent, Modifiers, MouseButton, ParentElement, Render, Role, ScrollHandle, Styled,
    Subscription, TestAppContext, Window, div, point, prelude::FluentBuilder, px,
};

use super::{Place, View, in_place, modal};
use crate::layers::{escape, focus_next, focus_previous};
use crate::testing::{RenderProbe, ViewTest};
use crate::{
    Accessible, AnchorHandle, AutomationId, TextField, anchor_probe, button, dialog, menu_item,
    popover, scroll_area,
};

/// The content of the view `notes`: a control, a field, a list that scrolls and a menu.
pub(super) struct Notes {
    pub(super) field: Entity<TextField>,
    pub(super) scroll: ScrollHandle,
    pub(super) menu: bool,
    /// How often the menu's item was chosen.
    pub(super) chosen: usize,
    /// The list is as high as the place, and not 40px.
    pub(super) fills: bool,
    /// Its controls are on screen.
    pub(super) controls: bool,
    pub(super) renders: RenderProbe,
    /// How often the field lost the focus.
    pub(super) blurs: usize,
    anchor: AnchorHandle,
    /// What the control does.
    other: View,
    _blur: Subscription,
}

impl Notes {
    fn new(other: View, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let field = cx.new(|cx| TextField::new("notes-field", cx));
        let focus = field.focus_handle(cx);
        Self {
            field,
            scroll: ScrollHandle::new(),
            menu: false,
            chosen: 0,
            fills: false,
            controls: true,
            renders: RenderProbe::new(),
            blurs: 0,
            anchor: AnchorHandle::default(),
            other,
            _blur: cx.on_blur(&focus, window, |notes, _, _| notes.blurs += 1),
        }
    }
}

impl Render for Notes {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.renders.bump();
        let open = cx.listener(|notes, _, window, cx| {
            let other = notes.other.clone();
            other.open_modal(window, cx);
        });
        let closes = cx.weak_entity();
        let chooses = cx.listener(|notes, _, _, _| notes.chosen += 1);
        let menu = popover("notes-menu", &self.anchor)
            .on_dismiss(move |_, cx| {
                let _ = closes.update(cx, |notes, cx| {
                    notes.menu = false;
                    cx.notify();
                });
            })
            .child(menu_item("notes-item", "Item").on_click(chooses));
        let rows = (0..40).map(|at| {
            let row = div().automation_id(format!("notes-row-{at}"));
            row.h(px(10.0)).flex_none()
        });
        let list = div().automation_id("notes-list-box");
        let list = if self.fills {
            list.h_full()
        } else {
            list.h(px(40.0))
        };
        div()
            .automation_id("notes-content")
            .size_full()
            .child(
                div()
                    .relative()
                    .h(px(4.0))
                    .child(anchor_probe(&self.anchor)),
            )
            .when(self.controls, |el| {
                el.child(button("notes-first").label("Open").on_click(open))
                    .child(div().w(px(120.0)).child(self.field.clone()))
            })
            .child(list.child(scroll_area("notes-list", &self.scroll).children(rows)))
            .when(self.menu, |el| el.child(menu))
    }
}

/// What the view `other` shows.
struct Other;

impl Render for Other {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(button("other-control").label("Do"))
    }
}

/// The content of a view in the tests that have a window of their own.
pub(super) struct Leaf;

impl Render for Leaf {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full()
    }
}

/// When the window draws the modal of the notes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Draws {
    Always,
    /// While the notes are one.
    Open,
    Never,
}

/// The window: the control `opener`, which opens the notes as a modal, one place for the notes in
/// each of its areas, and the control `aside`.
pub(super) struct Desk {
    pub(super) home: FocusHandle,
    pub(super) notes: View,
    pub(super) content: Entity<Notes>,
    pub(super) other: View,
    /// The areas on screen, in their order. Those of one name stand in elements of one id.
    pub(super) areas: Vec<&'static str>,
    pub(super) opener: bool,
    pub(super) modal: Draws,
    /// Its own dialog, `ask`, is open.
    pub(super) asks: bool,
    /// Its own menu, `desk-menu`, is open. It is drawn after the modal of the notes.
    pub(super) offers: bool,
    /// What it focuses once the next frame is there.
    pub(super) after: Option<FocusHandle>,
    /// It opens the modal again as the person closes it.
    pub(super) refuses: bool,
    /// The size asked for the modal of the notes, if one is.
    pub(super) size: Option<(f32, f32)>,
    /// How often the person closed the modal of the notes.
    pub(super) closed: usize,
    pub(super) renders: RenderProbe,
}

impl Desk {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let other = cx.new(|_| Other);
        let other = View::new("other", "Other", other, "nowhere", cx);
        let content = cx.new(|cx| Notes::new(other.clone(), window, cx));
        let home = cx.focus_handle();
        window.focus(&home, cx);
        Self {
            home,
            notes: View::new("notes", "Notes", content.clone(), "left", cx),
            content,
            other,
            areas: vec!["left", "right"],
            opener: true,
            modal: Draws::Always,
            asks: false,
            offers: false,
            after: None,
            refuses: false,
            size: None,
            closed: 0,
            renders: RenderProbe::new(),
        }
    }
}

/// The keys of a program: Tab, Shift+Tab and Escape.
pub(super) fn hears(event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
    match (&*event.keystroke.key, event.keystroke.modifiers.shift) {
        ("tab", false) => focus_next(window, cx),
        ("tab", true) => focus_previous(window, cx),
        ("escape", _) => {
            escape(window, cx);
        }
        _ => {}
    }
}

impl Render for Desk {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.renders.bump();
        crate::focus::keep(&self.home, window, cx);
        if let Some(after) = self.after.take() {
            window.defer(cx, move |window, cx| window.focus(&after, cx));
        }
        let open = cx.listener(|desk, _, window, cx| desk.notes.clone().open_modal(window, cx));
        let areas = self.areas.iter().map(|area| {
            // The place tells where the view is by the name of its placeholder.
            let id = format!("{area}-elsewhere");
            let place = in_place(&self.notes, *area).elsewhere(move |place, _, _| {
                let stands_in = div().automation_id(id).size_full();
                stands_in.accessible(Role::Group, format!("{place:?}"))
            });
            let area = div().automation_id(*area);
            area.w(px(300.0)).h(px(160.0)).child(place)
        });
        let closed = cx.weak_entity();
        let notes = modal(&self.notes)
            .close_label("Leave")
            .on_close(move |window, cx| {
                let _ = closed.update(cx, |desk, cx| {
                    desk.closed += 1;
                    if desk.refuses {
                        desk.notes.clone().open_modal(window, cx);
                    }
                });
            });
        let notes = match self.size {
            Some((width, height)) => notes.width(width).height(height),
            None => notes,
        };
        let answers = cx.listener(|desk, _: &(), _, cx| {
            desk.asks = false;
            cx.notify();
        });
        let ask = dialog("ask", "Ask").width(200.0);
        let ask = ask.on_dismiss(move |window, cx| answers(&(), window, cx));
        let menu = popover("desk-menu", &AnchorHandle::default())
            .menu(vec!["desk-item".into()])
            .child(menu_item("desk-item", "Item"));
        let shown = match self.modal {
            Draws::Always => true,
            Draws::Open => self.notes.place(cx) == Place::Modal,
            Draws::Never => false,
        };
        div()
            .automation_id("desk")
            .track_focus(&self.home)
            .size_full()
            .on_key_down(hears)
            .when(self.opener, |el| {
                el.child(button("opener").label("Enlarge").on_click(open))
            })
            .children(areas)
            .child(button("aside").label("Aside"))
            .when(self.asks, |el| el.child(ask))
            .when(shown, |el| el.child(notes))
            .when(self.offers, |el| el.child(menu))
            .child(modal(&self.other).width(300.0).height(200.0))
    }
}

/// The program in the active window, which is 800 by 600, with nothing chosen. The last frame drew
/// all of it, and the pointer is over nothing.
pub(super) fn desk(cx: &mut TestAppContext) -> ViewTest<Desk> {
    let mut view = ViewTest::open(cx, (800.0, 600.0), Desk::new);
    view.activate();
    let corner = view.bounds("desk").bottom_right() - point(px(10.0), px(10.0));
    view.cx()
        .simulate_mouse_move(corner, None::<MouseButton>, Modifiers::none());
    set(&mut view, |_| {});
    view
}

/// Changes the program, and draws all of its window again.
pub(super) fn set(view: &mut ViewTest<Desk>, change: impl FnOnce(&mut Desk)) {
    view.update(|desk, window, _| {
        change(desk);
        window.refresh();
    });
}

/// Changes the content of the notes.
pub(super) fn change(view: &mut ViewTest<Desk>, change: impl FnOnce(&mut Notes)) {
    view.update(|desk, _, cx| {
        desk.content.update(cx, |notes, cx| {
            change(notes);
            cx.notify();
        });
    });
}

pub(super) fn move_to(view: &mut ViewTest<Desk>, area: &'static str) {
    view.update(|desk, window, cx| desk.notes.clone().move_to(area, window, cx));
}

pub(super) fn open(view: &mut ViewTest<Desk>) {
    view.update(|desk, window, cx| desk.notes.clone().open_modal(window, cx));
}

pub(super) fn close(view: &mut ViewTest<Desk>) {
    view.update(|desk, window, cx| desk.notes.clone().close_modal(window, cx));
}

pub(super) fn place(view: &ViewTest<Desk>) -> Place {
    view.read(|desk, cx| desk.notes.place(cx))
}

pub(super) fn area(name: &'static str) -> Place {
    Place::Area(name.into())
}

/// Gives the field of the notes the focus, as a program does.
pub(super) fn focus_field(desk: &Desk, window: &mut Window, cx: &mut App) {
    let field = desk.content.read(cx).field.focus_handle(cx);
    window.focus(&field, cx);
}

/// The counts of the drawings of the window and of the notes, from zero.
pub(super) fn probes(view: &mut ViewTest<Desk>) -> (RenderProbe, RenderProbe) {
    view.settle();
    let (window, content) = view.read(|desk, cx| {
        let content = desk.content.read(cx).renders.clone();
        (desk.renders.clone(), content)
    });
    window.take();
    content.take();
    (window, content)
}

/// What has the focus: a control by its id, `notes-field`, `home`, or nothing of these.
pub(super) fn focused(view: &mut ViewTest<Desk>) -> String {
    if let Some(control) = view.focused_control() {
        return control.to_string();
    }
    view.update(|desk, window, cx| {
        let field = desk.content.read(cx).field.read(cx);
        let name = if field.is_focused(window) {
            "notes-field"
        } else if desk.home.is_focused(window) {
            "home"
        } else {
            ""
        };
        name.to_owned()
    })
}

pub(super) fn text(view: &ViewTest<Desk>) -> String {
    view.read(|desk, cx| desk.content.read(cx).field.read(cx).text().to_owned())
}

/// The name that assistive technology gets for each element of the id `id` in the last frame,
/// which drew the whole window.
pub(super) fn names<V: 'static>(view: &mut ViewTest<V>, id: &str) -> Vec<String> {
    let shown = view.elements().into_iter().filter(|shown| shown.id == id);
    let names = shown.map(|shown| shown.name.map_or(String::new(), |name| name.to_string()));
    names.collect()
}
