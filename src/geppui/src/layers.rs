//! What a window draws above its content: toasts, popovers, dialogs, the open list of a control.
//!
//! One stack for each window decides which of them is above which, for the eye and for the pointer.
//! A layer has a [`Band`], a height by what the layer is for, and inside its band the layer that
//! opened later is above. Its place never changes while it is open. Nothing outside this module
//! sets a paint priority: what a program draws above its content goes in a [`layer`], as the
//! library's own components do.
//!
//! ```text
//! layer("rename", Band::MENU, panel(form).on_press_outside(close)).on_escape(close)
//! ```
//!
//! - **A layer belongs to the one it stands in.** The open list of a select in a dialog is above
//!   that dialog and below another dialog that opens later, and goes with its own.
//! - **An exclusive layer keeps the keyboard** ([`Layer::exclusive`]). A program calls
//!   [`focus_next`] and [`focus_previous`] where it hears Tab and Shift+Tab: with a dialog open
//!   they go round its controls, also when the focus was behind it.
//! - **A press in a layer is not outside the one it belongs to** ([`Panel::on_press_outside`]).
//!
//! A layer is open for as long as it is drawn, and the stack is the one of the last frame. An open
//! layer costs a lookup in a frame that draws it and nothing at rest.
//!
//! One layer is above all these whichever opened last, and nothing behind it takes a press or a key:
//! that of a [`crate::question`](mod@crate::question). A program that asks one puts the root of its
//! window in a [`ground`].
//!
//! What the framework shows over a window by itself is drawn after every layer: its own prompt, a
//! tooltip and the picture of what is dragged. The view of one of those can hold no layer. The
//! framework has prepared the layers when it comes to that view, and it panics when it paints one
//! that it did not prepare, as with its own `deferred` there.
use std::cell::RefCell;
use std::rc::Rc;

#[cfg(any(test, feature = "test-support"))]
use gpui::SharedString;
use gpui::{App, FocusHandle, Window};

use crate::per_window::{installed, per_window};

mod element;
mod guard;
mod stack;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_components;
#[cfg(test)]
mod tests_guard;
#[cfg(test)]
mod tests_nested;
#[cfg(test)]
mod tests_page;
#[cfg(test)]
mod tests_pairs;
#[cfg(test)]
mod tests_panel;
#[cfg(test)]
mod tests_tab;

pub use element::{Layer, Panel, layer, panel};
pub use guard::ground;
pub(crate) use guard::{claim, ends_key, repeats, set_passes, set_repeats};
pub use stack::Band;

type Handler = Rc<dyn Fn(&mut Window, &mut App)>;
type Says = stack::Says<Handler, FocusHandle>;
type Stack = stack::Stack<Handler, FocusHandle>;

/// The layers of `window`.
fn stack_of(window: &Window, cx: &mut App) -> Rc<RefCell<Stack>> {
    let mut windows = per_window::<Rc<RefCell<Stack>>>(cx).borrow_mut();
    windows
        .entry(window.window_handle().window_id())
        .or_default()
        .clone()
}

/// Looks at the layers of `window`: with none ever drawn there is nothing to look at.
fn look<R>(window: &Window, cx: &App, at: impl FnOnce(&Stack) -> R) -> Option<R> {
    let windows = installed::<Rc<RefCell<Stack>>>(cx)?.borrow();
    let stack = windows.get(&window.window_handle().window_id())?;
    Some(at(&stack.borrow()))
}

/// Runs the handler of the innermost open layer of `window` that has one ([`Layer::on_escape`]) and
/// says whether there was one. A program calls it where it hears Escape, before anything that
/// Escape does with no layer open; a component that hears Escape itself goes on doing so.
///
/// An exclusive layer without a handler hears it too: the answer is `true` although nothing closes,
/// and nothing behind it hears.
///
/// The handler runs once the caller is done, so a view may call this while it is updated and the
/// handler may change that view.
pub fn escape(window: &mut Window, cx: &mut App) -> bool {
    let hears = look(window, cx, |stack| stack.escape().map(|does| does.cloned()));
    let Some(does) = hears.flatten() else {
        return false;
    };
    if let Some(handler) = does {
        window.defer(cx, move |window, cx| handler(window, cx));
    }
    true
}

/// Moves the focus of `window` to its next control, as [`Window::focus_next`] does. With an
/// exclusive layer open it is the next one in the innermost of them or in the layers opened in it,
/// round and round. The layer's panel has the focus when none of them has a control, or when the way
/// through the window goes round before it comes to one.
pub fn focus_next(window: &mut Window, cx: &mut App) {
    step(Window::focus_next, window, cx);
}

/// Moves the focus of `window` to its previous control; the rest is as in [`focus_next`].
pub fn focus_previous(window: &mut Window, cx: &mut App) {
    step(Window::focus_prev, window, cx);
}

/// Whether the element that tracks `own` is behind the keyboard: an exclusive layer of `window` is
/// open ([`Layer::exclusive`]), and the element is neither in the innermost of them nor in a layer
/// opened in it. A program asks before it moves the focus there by itself, and leaves the focus where
/// it is when it is so.
///
/// The answer is that of the last frame. An element that was not in it counts as behind.
pub fn behind_exclusive(own: &FocusHandle, window: &Window, cx: &App) -> bool {
    let panel = look(window, cx, |stack| stack.exclusive().cloned()).flatten();
    panel.is_some_and(|panel| !panel.contains(own, window))
}

fn step(moves: fn(&mut Window, &mut App), window: &mut Window, cx: &mut App) {
    moves(window, cx);
    let panel = look(window, cx, |stack| stack.exclusive().cloned()).flatten();
    let Some(panel) = panel else {
        return;
    };
    let mut passed = Vec::new();
    while !panel.contains_focused(window, cx) {
        // One that comes back ends the walk. It need not be the first: a handle that two elements
        // track sends the walk on from the last of them, so it can go round a part of the window.
        let on = window.focused(cx).filter(|on| !passed.contains(on));
        let Some(on) = on else {
            // No control of the layer is on the way.
            window.focus(&panel, cx);
            return;
        };
        passed.push(on);
        moves(window, cx);
    }
}

/// Whether `panel` is the one of the innermost exclusive layer of `window`, which has the keyboard.
pub(crate) fn has_keyboard(panel: &FocusHandle, window: &Window, cx: &App) -> bool {
    look(window, cx, |stack| stack.exclusive() == Some(panel)).unwrap_or(false)
}

/// The panel of the exclusive layer `id` of `window` while no other exclusive one is above it.
pub(crate) fn panel_with_keyboard(id: &str, window: &Window, cx: &App) -> Option<FocusHandle> {
    let panel = look(window, cx, |stack| {
        let its = stack.keyboard().filter(|(name, _)| *name == id);
        its.map(|(_, panel)| panel.clone())
    });
    panel.flatten()
}

/// Whether the layer `id` of `window` was drawn in the last frame.
pub(crate) fn is_open(id: &str, window: &Window, cx: &App) -> bool {
    let its = |stack: &Stack| stack.layers().any(|(name, _)| name == id);
    look(window, cx, its).unwrap_or(false)
}

/// The id of the innermost open layer of `window`, the one above all the others.
#[cfg(test)]
fn top(window: &Window, cx: &App) -> Option<SharedString> {
    look(window, cx, |stack| {
        stack.layers().next_back().map(|(id, _)| id.clone())
    })
    .flatten()
}

/// The open layers of `window`, from back to front (tests).
#[cfg(any(test, feature = "test-support"))]
pub(crate) fn open(window: &Window, cx: &App) -> Vec<(SharedString, Band)> {
    look(window, cx, |stack| {
        stack
            .layers()
            .map(|(id, band)| (id.clone(), band))
            .collect()
    })
    .unwrap_or_default()
}
