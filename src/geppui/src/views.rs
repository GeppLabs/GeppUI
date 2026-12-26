//! A thing that a program shows, with a state of its own, in one place at a time: a page of
//! results in a side area of the window, then large over all of it, then back.
//!
//! The program makes a [`View`] once around an entity of its own, the content, and draws two kinds
//! of place for it: [`in_place()`] where one of its areas can show the view, and [`modal()`] where
//! the window draws its layers. [`View::move_to`], [`View::open_modal`] and [`View::close_modal`]
//! say which of them has the view.
//!
//! ```text
//! let results = View::new("results", "Results", list.clone(), "side", cx);
//! // Where the areas are drawn, in a room with a width and a height:
//! div().w(px(320.0)).h_full().child(in_place(&results, "side"))
//! // Last in the window's outermost element:
//! root.child(modal(&results).width(900.0))
//! ```
//!
//! - **One place has it.** Every other place draws what the program gives in its stead
//!   ([`InPlace::elsewhere`]), or nothing. While no place that has the view is drawn, it is not on
//!   screen, and nothing of it is lost. [`in_place()`] says when two places can show it.
//! - **A move keeps the state.** The content is the same entity in every place and is never made
//!   again, so what it holds stays: its fields with their text, caret and undo, its scroll handles.
//!   What the framework keeps for an element by the ids around it is new after a move between
//!   places in elements with different ids, and always as a modal opens or closes: what the pointer
//!   is over, a transition under way, a state asked for with `use_keyed_state`. So what the pointer
//!   is dragging ends there, a scrollbar's thumb or a selection in a field, and an open
//!   [`select`](crate::select()) closes. Between areas without ids of their own it all goes on.
//! - **A move into a larger place can lose a scroll.** The framework scrolls a box no further than
//!   it has something to show, so a list that is higher there is scrolled less, or not at all. It
//!   stays so when the view goes back.
//! - **A move keeps the focus** that is in the view. As a modal closes, what had the focus when it
//!   opened has it again ([`View::close_modal`]). When the person used the keyboard last, what
//!   scrolls around a control with the focus brings it into view there, as when Tab comes to it.
//! - **A place draws the content when it has to.** One that is drawn again only because something
//!   around it changed repeats what it drew, as long as it stands where it stood, in the same size,
//!   clip, text style and opacity. It draws the content in each frame of a scroll around it, of an
//!   entrance or of a panel that is dragged. So the content calls `cx.notify` when it changes, as
//!   any entity does, and a program that changes something else that it draws from refreshes the
//!   window. While assistive technology reads the window, a place repeats nothing: it draws the
//!   content each time that it is drawn itself. What is repeated is not in what the framework tells
//!   assistive technology, so what is around a place must not be repeated then either.
//!
//! The view's element has the view's id in each place and takes the focus when it is pressed where
//! it has no control. The view gives the handle of that focus ([`Focusable`]), so a program asks
//! whether the focus is in the view, or puts it there, without knowing what it shows. For assistive
//! technology it is a region with the view's title, or, in a modal, a group without a name in the
//! dialog that has the title.
//!
//! The view holds its content. A content that held its own [`View`] would keep both for good: it
//! asks the program to move it, with an event. A program that gives up a view whose modal is open
//! calls [`View::close_modal`] first, or the focus does not go back to what had it.
//!
//! All the places of a view are in one window. A panel that floats over it is an area like any
//! other: an [`in_place()`] in a [`layer`](crate::layer()) of the program. A window of the
//! operating system as a place is to come; [`Place`] has none for it yet.
use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyView, App, AppContext, Context, Entity, FocusHandle, Focusable, InteractiveElement,
    IntoElement, ParentElement, Render, Role, SharedString, Styled, Window, div,
    prelude::FluentBuilder,
};

use crate::{Accessible, AutomationId, focus, layers};

mod modal;
mod place;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_draws;
#[cfg(test)]
mod tests_focus;
#[cfg(test)]
mod tests_held;
#[cfg(test)]
mod tests_modal;
#[cfg(test)]
mod tests_program;
#[cfg(test)]
mod tests_scrolled;

pub use modal::{ModalView, modal};
pub use place::{InPlace, in_place};

/// Where a view is.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Place {
    /// In the area of this name, as the program calls it.
    Area(SharedString),
    /// Over the window, in a dialog.
    Modal,
}

/// Something that a program shows, with its own state, in one place at a time. This is a handle:
/// its clones are one view.
#[derive(Clone)]
pub struct View(Entity<State>);

struct State {
    id: SharedString,
    title: SharedString,
    content: AnyView,
    /// The view's area; while it is a modal, the one it goes back to.
    area: SharedString,
    modal: bool,
    /// The element around the content, in each place.
    region: FocusHandle,
    /// What had the focus when the view last became a modal.
    opener: Option<FocusHandle>,
    /// What the first frame without the modal is to settle.
    returning: Option<Returning>,
    /// A place has the view in the frame that is being drawn.
    taken: Rc<Cell<bool>>,
}

/// The focus of a modal that closed. Only the next frame shows what of it is on screen.
struct Returning {
    /// What had it when the modal opened has it again, if it is on screen.
    to_opener: bool,
    /// What had it in the modal. It has it otherwise, if it is on screen.
    within: Option<FocusHandle>,
    /// What has it until then. If something else has it, the program or the person moved it.
    meanwhile: Option<FocusHandle>,
}

impl State {
    fn place(&self) -> Place {
        if self.modal {
            Place::Modal
        } else {
            Place::Area(self.area.clone())
        }
    }
}

impl Render for State {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // In a modal the dialog has the name. The element keeps a role: the framework tells nothing
        // of a focus on one without.
        let role = if self.modal {
            Role::Group
        } else {
            Role::Region
        };
        div()
            .automation_id(self.id.clone())
            .accessible_role(role)
            .when(!self.modal, |el| el.accessible_name(self.title.clone()))
            .track_focus(&self.region)
            .size_full()
            .child(self.content.clone())
    }
}

/// The focus of the view's element. `contains_focused` of the handle says whether the focus is in
/// the view, in whatever place it is, and [`Window::focus`] with it puts the focus on the view,
/// from where Tab goes to its first control.
impl Focusable for View {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.0.read(cx).region.clone()
    }
}

impl View {
    /// A view of `content` in the area `area`. `id` is unique in the window: the view's element
    /// has it as its automation id, and `<id>-modal` is that of the dialog while it is a modal.
    /// `title` is the title of that dialog, and the name of the view for assistive technology.
    pub fn new(
        id: impl Into<SharedString>,
        title: impl Into<SharedString>,
        content: impl Into<AnyView>,
        area: impl Into<SharedString>,
        cx: &mut App,
    ) -> Self {
        let (id, title, content, area) = (id.into(), title.into(), content.into(), area.into());
        Self(cx.new(|cx| State {
            id,
            title,
            content,
            area,
            modal: false,
            region: cx.focus_handle(),
            opener: None,
            returning: None,
            taken: Rc::default(),
        }))
    }

    /// The id that the program gave it.
    pub fn id(&self, cx: &App) -> SharedString {
        self.0.read(cx).id.clone()
    }

    /// Its title.
    pub fn title(&self, cx: &App) -> SharedString {
        self.0.read(cx).title.clone()
    }

    /// Changes its title: what a modal shows, and what assistive technology calls the view.
    pub fn set_title(&self, title: impl Into<SharedString>, cx: &mut App) {
        let title = title.into();
        if self.0.read(cx).title == title {
            return;
        }
        self.0.update(cx, |state, _| state.title = title);
        // As in `moved`: said in a draw, it is heard after it.
        let state = self.0.clone();
        cx.defer(move |cx| state.update(cx, |_, cx| cx.notify()));
    }

    /// Where it is, whether that place is drawn or not.
    pub fn place(&self, cx: &App) -> Place {
        self.0.read(cx).place()
    }

    /// Draws all of `window` again with the view in its new place. The framework does not hear a
    /// refresh while it draws, and a program can move a view from a `render`: this comes after it.
    fn moved(&self, window: &Window, cx: &mut App) {
        if self.focus_handle(cx).contains_focused(window, cx) {
            focus::moves(window, cx);
        }
        window.defer(cx, |window, _| window.refresh());
    }

    /// Puts it in `area`, also when it is a modal, which then closes. A focus that is in the view
    /// goes with it, one on the dialog's own close button goes to the view's first control, and no
    /// other is touched. `window` is the window that has the area.
    pub fn move_to(&self, area: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
        let area = area.into();
        let state = self.0.read(cx);
        if state.modal {
            self.leave_modal(area, false, window, cx);
        } else if state.area != area {
            self.0.update(cx, |state, _| state.area = area);
            self.moved(window, cx);
        }
    }

    /// Puts it over the window ([`modal()`]). It does nothing when it is there already.
    ///
    /// A focus that is in the view stays where it is. Any other goes to the dialog's first control,
    /// which is its close button. A program that wants it on a control of the view focuses that
    /// control after this call. What has the focus as this is called has it again when the modal
    /// closes ([`View::close_modal`]).
    ///
    /// A modal that closed is still on screen until the next frame. Opened again before that, it
    /// goes on as it was, with the focus where it was in it: so a program can refuse a close, by
    /// calling this in [`ModalView::on_close`].
    pub fn open_modal(&self, window: &mut Window, cx: &mut App) {
        if self.0.read(cx).modal {
            return;
        }
        let focused = window.focused(cx);
        let closed = self.0.update(cx, |state, _| state.returning.take());
        let id = modal::id_of(&self.0.read(cx).id);
        // The modal is still on screen, and nobody else had the focus since it closed.
        let goes_on = if let Some(panel) = layers::panel_with_keyboard(&id, window, cx) {
            let same = closed.as_ref().is_some_and(|it| it.meanwhile == focused);
            if let Some(within) = closed.and_then(|it| it.within) {
                window.focus(&within, cx);
            }
            if !panel.contains_focused(window, cx) {
                // The dialog places it only as it opens.
                focus::enter(&panel, window, cx);
            }
            same
        } else {
            // Under another exclusive layer, which has the focus.
            layers::is_open(&id, window, cx)
        };
        self.0.update(cx, |state, _| {
            state.modal = true;
            if !goes_on {
                state.opener = focused;
            }
        });
        self.moved(window, cx);
    }

    /// Takes it back to the area it came from. It does nothing when it is no modal.
    ///
    /// The focus goes back to what had it when the modal opened. If that is not on screen in the
    /// next frame, it stays in the view, on what had it there, or on the view's first control when
    /// that is gone too. If the view is not on screen either, or the next frame draws neither a
    /// place of an area nor [`modal()`], [`focus::keep`](crate::focus::keep()) decides.
    ///
    /// It stays where it is in three cases: when it was in the view as the modal opened and is in
    /// the view now; when the program moved it out of the modal, before this call or after it; and
    /// when another modal, or any other exclusive layer, is above this one or opens as it closes.
    pub fn close_modal(&self, window: &mut Window, cx: &mut App) {
        let state = self.0.read(cx);
        if state.modal {
            self.leave_modal(state.area.clone(), true, window, cx);
        }
    }

    fn leave_modal(&self, area: SharedString, to_opener: bool, window: &mut Window, cx: &mut App) {
        let returning = self.returning(to_opener, window, cx);
        let meanwhile = returning.as_ref().and_then(|it| it.meanwhile.as_ref());
        if let Some(meanwhile) = meanwhile {
            window.focus(meanwhile, cx);
        }
        self.0.update(cx, |state, _| {
            state.area = area;
            state.modal = false;
            state.returning = returning;
        });
        self.moved(window, cx);
    }

    /// What is to happen to the focus as the modal closes; nothing when it is not in the modal.
    fn returning(&self, to_opener: bool, window: &Window, cx: &App) -> Option<Returning> {
        let state = self.0.read(cx);
        let panel = layers::panel_with_keyboard(&modal::id_of(&state.id), window, cx)?;
        let (opener, focused) = (state.opener.clone(), window.focused(cx));
        let within = |around: &FocusHandle, handle: &Option<FocusHandle>| {
            let handle = handle.as_ref();
            handle.is_some_and(|handle| around.contains(handle, window))
        };
        if focused.is_some() && !within(&panel, &focused) {
            return None;
        }
        let stays = within(&state.region, &focused) && within(&state.region, &opener);
        let to_opener = to_opener && !stays;
        // What is on screen behind the modal has it at once, so that no frame is without.
        let behind = opener.filter(|opener| to_opener && opener.is_rendered(window));
        Some(Returning {
            meanwhile: behind.or_else(|| focused.clone()),
            to_opener,
            within: focused,
        })
    }

    /// A frame without the modal is being painted: once it is there, the focus of a modal that just
    /// closed goes where it belongs. Every place asks for it, and the first one does it. By then
    /// all of the frame was laid out, and a menu that opens in it has taken the focus.
    fn settle(&self, window: &Window, cx: &mut App) {
        if self.0.read(cx).returning.is_none() {
            return;
        }
        let returning = self.0.update(cx, |state, _| state.returning.take());
        let returning = returning.filter(|it| it.meanwhile == window.focused(cx));
        let Some(returning) = returning else {
            return;
        };
        let state = self.0.read(cx);
        let (region, opener) = (state.region.clone(), state.opener.clone());
        window.defer(cx, move |window, cx| {
            // Something that asked for it after this frame has it and keeps it. When what had it
            // left the screen, or nothing had it, `focus::keep` holds it, and only meanwhile.
            let had = returning.meanwhile.as_ref();
            let there = had.is_some_and(|had| had.is_rendered(window));
            if there && window.focused(cx) != returning.meanwhile {
                return;
            }
            let opener = opener.filter(|_| returning.to_opener);
            let mut had_it = [opener, returning.within].into_iter().flatten();
            let to = had_it.find(|to| to.is_rendered(window));
            // Not from under a layer that opened as the modal closed.
            if layers::behind_exclusive(to.as_ref().unwrap_or(&region), window, cx) {
                return;
            }
            match to {
                Some(to) => window.focus(&to, cx),
                None => focus::enter(&region, window, cx),
            }
        });
    }
}
