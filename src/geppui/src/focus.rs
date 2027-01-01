//! Focus handles of controls by id, one registry per window.
//!
//! A primitive's element state follows its place in the element tree, but focus has to
//! reach a control by its id from anywhere: a menu moves focus between its items from its
//! own key handler, a host returns focus to the control that opened a dialog. So each
//! window keeps one handle per control id, and every primitive that takes an id tracks
//! that handle ([`handle`]). Ids are unique within a window; the same id in two windows
//! names two controls. Code that draws without the window at hand (a host's render
//! helpers) keeps the window's [`Registry`] instead.
//!
//! The registry forgets what is gone. It holds an entry's handle while its control is
//! drawn, holds the focus or was asked for since the last sweep; after each frame in which
//! any control was asked for, a sweep lets go of the others (a closed menu's items, a
//! removed row). An entry whose handle a host still keeps (to return the focus to it later)
//! names the same handle until the host drops it too; then the entry goes. The entries of a
//! closed window go with it.
//!
//! [`keep()`] keeps the keyboard in a window whose focused element leaves the screen.
use std::collections::HashMap;

use gpui::{
    AnyWindowHandle, App, Bounds, Context, Entity, FocusHandle, InteractiveElement, IntoElement,
    MouseButton, ParentElement, Pixels, SharedString, Styled, Subscription, WeakFocusHandle,
    Window, WindowId, canvas,
};

use crate::metrics;
use crate::per_window::{installed, per_window};

mod keep;

pub use keep::keep;

struct Entry {
    /// Held while the control is drawn, focused or asked for.
    held: Option<FocusHandle>,
    /// The same handle, while anyone holds it.
    weak: WeakFocusHandle,
    /// Asked for since the last sweep.
    asked: bool,
}

impl Entry {
    /// The entry's handle while anyone holds it.
    fn live(&self) -> Option<FocusHandle> {
        self.held.clone().or_else(|| self.weak.upgrade())
    }
}

/// The registry of one window.
#[derive(Default)]
struct WindowFocus {
    entries: HashMap<SharedString, Entry>,
    /// A sweep waits for the next frame.
    sweep_due: bool,
    /// What keeps the window's keyboard ([`keep()`]).
    keeper: Option<Entity<keep::Keeper>>,
    /// What had the focus when a frame last looked ([`look`]).
    seen: Option<WeakFocusHandle>,
    /// The keyboard put the focus there, and nothing brought it into view yet ([`arrived`]).
    arrived: bool,
}

/// The focus handle that a program gives to a control: `&handle`, or, when the control is not a
/// stop of Tab, `ControlFocus::from(&handle).tab_stop(false)`.
#[derive(Clone, Debug)]
pub struct ControlFocus {
    handle: FocusHandle,
    tab_stop: bool,
}

impl ControlFocus {
    /// Whether Tab stops at the control, as it does by default. A control where it does not is
    /// passed over from where it stands on screen; a press, or the program, still puts the focus
    /// there. The control sets this on the handle at each frame, so it is said here and not with
    /// [`FocusHandle::tab_stop`].
    pub fn tab_stop(mut self, stop: bool) -> Self {
        self.tab_stop = stop;
        self
    }

    /// The handle that the program gave.
    pub(crate) fn handle(&self) -> &FocusHandle {
        &self.handle
    }

    /// Whether Tab stops at the control.
    pub(crate) fn is_tab_stop(&self) -> bool {
        self.tab_stop
    }

    /// The handle, as the control tracks it.
    pub(crate) fn tracked(self) -> FocusHandle {
        self.handle.tab_stop(self.tab_stop)
    }
}

impl From<FocusHandle> for ControlFocus {
    fn from(handle: FocusHandle) -> Self {
        Self {
            handle,
            tab_stop: true,
        }
    }
}

impl From<&FocusHandle> for ControlFocus {
    fn from(handle: &FocusHandle) -> Self {
        handle.clone().into()
    }
}

/// One window's registry, held by value (it is `Copy`): for code that draws or handles
/// input without the window at hand, such as a host's render helpers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Registry {
    window: AnyWindowHandle,
}

impl Registry {
    /// The registry of `window`.
    pub fn of(window: &Window) -> Self {
        Self {
            window: window.window_handle(),
        }
    }

    /// The focus handle of the control `id` in this registry's window, a tab stop; the same
    /// as [`handle`].
    pub fn handle(&self, id: impl Into<SharedString>, cx: &mut App) -> FocusHandle {
        let (handle, schedule) = lookup(self.window.window_id(), id.into(), cx);
        if schedule {
            // The window is drawn later, when it is free again.
            let window = self.window;
            cx.defer(move |cx| {
                let _ = window.update(cx, |_, window, _| window.on_next_frame(sweep));
            });
        }
        handle
    }
}

/// The focus handle of the control `id` in `window`, a tab stop. The same id gives the
/// same handle for as long as the control is drawn, focused or asked for, or the host keeps
/// the handle.
pub fn handle(id: impl Into<SharedString>, window: &Window, cx: &mut App) -> FocusHandle {
    let (handle, schedule) = lookup(window.window_handle().window_id(), id.into(), cx);
    if schedule {
        window.on_next_frame(sweep);
    }
    handle
}

/// The handle a control tracks: the host's `own` when it passes one, else the window's registered
/// handle for `id` ([`handle`]).
pub fn control(
    id: impl Into<SharedString>,
    own: Option<impl Into<ControlFocus>>,
    window: &Window,
    cx: &mut App,
) -> FocusHandle {
    match own {
        Some(own) => own.into().tracked(),
        None => handle(id, window, cx),
    }
}

/// Sees whether the focus went elsewhere since a frame last looked, and whether the keyboard took it
/// there. What scrolls calls it at each frame, so that the focus is seen on what never asks too.
pub(crate) fn look(window: &Window, cx: &mut App) {
    let now = window.focused(cx).map(|focus| focus.downgrade());
    let mut windows = per_window::<WindowFocus>(cx).borrow_mut();
    let focus = windows
        .entry(window.window_handle().window_id())
        .or_default();
    if focus.seen != now {
        focus.arrived = now.is_some() && window.last_input_was_keyboard();
        focus.seen = now;
    }
}

/// What has the focus of `window` goes elsewhere on screen and keeps it: the next frame sees the
/// focus come there, as if it came from something else ([`look`]).
pub(crate) fn moves(window: &Window, cx: &mut App) {
    let mut windows = per_window::<WindowFocus>(cx).borrow_mut();
    if let Some(focus) = windows.get_mut(&window.window_handle().window_id()) {
        focus.seen = None;
    }
}

/// Whether the keyboard has just put the focus on what tracks `own`: once for each time.
pub(crate) fn arrived(own: &FocusHandle, window: &Window, cx: &mut App) -> bool {
    look(window, cx);
    let mut windows = per_window::<WindowFocus>(cx).borrow_mut();
    let focus = windows.get_mut(&window.window_handle().window_id());
    own.is_focused(window) && focus.is_some_and(|focus| std::mem::take(&mut focus.arrived))
}

/// `element` as one that has the focus of `own`: when the keyboard puts it there, what scrolls around
/// the element brings it into view ([`crate::scroll`]).
pub(crate) fn track<E>(element: E, own: &FocusHandle, window: &Window) -> E
where
    E: InteractiveElement + ParentElement,
{
    element
        .track_focus(own)
        .children(brings_into_view(own, window))
}

/// `element` as a control that is turned off: a press on it is its own, and nothing around it takes
/// the focus by it or acts on it.
pub(crate) fn takes_press<E: InteractiveElement>(element: E) -> E {
    element.on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
}

/// Room for the ring around a control, CSS pixels from the inside of its border.
const RING: f32 = 4.0;

/// Asks what scrolls around an element to show `place`, somewhere in it, with the room of a ring
/// around that. All of it in view, nothing is asked. The element does so while it is prepainted.
pub(crate) fn ask_to_be_seen(place: Bounds<Pixels>, window: &mut Window, cx: &App) {
    let view = window.content_mask().bounds;
    let is_seen = (view.top() <= place.top() && place.bottom() <= view.bottom())
        && (view.left() <= place.left() && place.right() <= view.right());
    if !is_seen {
        window.request_autoscroll(place.dilate(metrics(window, cx).px(RING)));
    }
}

/// A child of a control that tracks `own`, which shows nothing, for what [`track`] says.
pub(crate) fn brings_into_view(
    own: &FocusHandle,
    window: &Window,
) -> Option<impl IntoElement + use<>> {
    let own = own.is_focused(window).then(|| own.clone())?;
    let ask = move |bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
        if arrived(&own, window, cx) {
            window.request_autoscroll(bounds.dilate(metrics(window, cx).px(RING)));
        }
    };
    Some(canvas(ask, |_, (), _, _| ()).absolute().inset_0())
}

/// The id of the registered control that holds `window`'s focus.
pub fn focused(window: &Window, cx: &App) -> Option<SharedString> {
    let windows = installed::<WindowFocus>(cx)?.borrow();
    windows
        .get(&window.window_handle().window_id())?
        .entries
        .iter()
        .find(|(_, entry)| entry.live().is_some_and(|handle| handle.is_focused(window)))
        .map(|(id, _)| id.clone())
}

/// Has `left` called when the element that tracks `own` had the focus in the last frame and has it
/// no more in the new one: something else has it, or the element is not on screen. When the person
/// goes to another window or comes back it is called too if the element has no focus on screen,
/// also when it had none before: a focus that moves in between is not told.
pub(crate) fn on_left<T: 'static>(
    own: &FocusHandle,
    left: fn(&mut T, &mut Context<T>),
    window: &mut Window,
    cx: &mut Context<T>,
) -> Subscription {
    let focus = own.clone();
    let look = move |this: &mut T, window: &mut Window, cx: &mut Context<T>| {
        // The framework says so too when the person goes to another window, and the focus stays.
        if !(focus.is_focused(window) && focus.is_rendered(window)) {
            left(this, cx);
        }
    };
    // Of a focus that moves in a window that is not active it says nothing.
    let comes_back = cx.observe_window_activation(window, look.clone());
    Subscription::join(cx.on_blur(own, window, look), comes_back)
}

/// Moves the focus of `window` to the first control in the element that tracks `around`. With none
/// in it, or without that element on screen, the focus stays where it is.
pub(crate) fn enter(around: &FocusHandle, window: &mut Window, cx: &mut App) {
    let before = window.focused(cx);
    window.focus(around, cx);
    window.focus_next(cx);
    if around.contains_focused(window, cx) && !around.is_focused(window) {
        return;
    }
    match before {
        Some(before) => window.focus(&before, cx),
        None => window.blur(cx),
    }
}

/// The handle of `id` in the window `key` (made on first use) and whether a sweep must be
/// scheduled for that window.
fn lookup(key: WindowId, id: SharedString, cx: &mut App) -> (FocusHandle, bool) {
    let (found, schedule) = {
        let mut windows = per_window::<WindowFocus>(cx).borrow_mut();
        let focus = windows.entry(key).or_default();
        let found = focus.entries.get_mut(&id).and_then(|entry| {
            let handle = entry.live()?;
            entry.held = Some(handle.clone());
            entry.asked = true;
            Some(handle)
        });
        (found, !std::mem::replace(&mut focus.sweep_due, true))
    };
    let handle = found.unwrap_or_else(|| {
        let handle = cx.focus_handle();
        let entry = Entry {
            held: Some(handle.clone()),
            weak: handle.downgrade(),
            asked: true,
        };
        if let Some(focus) = per_window::<WindowFocus>(cx).borrow_mut().get_mut(&key) {
            focus.entries.insert(id, entry);
        }
        handle
    });
    (handle.tab_stop(true), schedule)
}

/// Lets go of the handles of `window` whose control the last frame did not draw, that do
/// not hold the focus and that nobody asked for since the previous sweep; an entry whose
/// handle nobody else holds then goes.
fn sweep(window: &mut Window, cx: &mut App) {
    let Some(windows) = installed::<WindowFocus>(cx) else {
        return;
    };
    let mut windows = windows.borrow_mut();
    let Some(focus) = windows.get_mut(&window.window_handle().window_id()) else {
        return;
    };
    focus.sweep_due = false;
    focus.entries.retain(|_, entry| {
        let Some(handle) = entry.held.take().or_else(|| entry.weak.upgrade()) else {
            return false;
        };
        let asked = std::mem::replace(&mut entry.asked, false);
        if asked || handle.is_rendered(window) || handle.is_focused(window) {
            entry.held = Some(handle);
            return true;
        }
        drop(handle);
        entry.weak.upgrade().is_some()
    });
}

/// The ids registered in `window`, sorted (tests).
#[cfg(test)]
pub(crate) fn ids(window: &Window, cx: &App) -> Vec<SharedString> {
    let Some(windows) = installed::<WindowFocus>(cx) else {
        return Vec::new();
    };
    let windows = windows.borrow();
    let mut ids: Vec<SharedString> = windows
        .get(&window.window_handle().window_id())
        .map(|focus| focus.entries.keys().cloned().collect())
        .unwrap_or_default();
    ids.sort();
    ids
}

#[cfg(test)]
mod tests;
