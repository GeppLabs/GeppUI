//! The keyboard of a window whose focused element leaves the screen.
//!
//! A person presses a button and the box it is in closes; a list is read again and the row that
//! had the focus is gone. Nothing on screen has the focus then, and the framework gives the keys
//! to the window itself, where no element hears them: Escape and the shortcuts do nothing until
//! something is pressed with the pointer. With [`keep()`] a place that is still on screen has the
//! focus meanwhile.
use gpui::{App, AppContext, Context, FocusHandle, Subscription, Window};

use super::WindowFocus;
use crate::per_window::per_window;

#[cfg(test)]
mod tests;

/// What has the focus in the place of what left the screen with it.
struct Away {
    /// Takes the focus back when it is on screen again.
    left: Option<FocusHandle>,
    stands_in: FocusHandle,
}

/// What [`keep()`] holds for one window.
pub(super) struct Keeper {
    home: FocusHandle,
    away: Option<Away>,
    /// What was just given the focus back, until a frame was drawn with it.
    returned: Option<FocusHandle>,
    /// A look at the frame just drawn waits for the next one. One is enough, however often the
    /// window is drawn before it: a second one would forget what the first gave back.
    due: bool,
    _lost: Subscription,
}

impl Keeper {
    fn new(home: FocusHandle, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            home,
            away: None,
            returned: None,
            due: false,
            _lost: cx.on_focus_lost(window, Self::lost),
        }
    }

    /// Whether the frame that is being drawn may settle something and no look at it is due yet.
    fn waits(&self) -> bool {
        !self.due && (self.away.is_some() || self.returned.is_some())
    }

    /// What has the focus is not in the frame just drawn.
    fn lost(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let left = match self.away.take() {
            // What stood in left too: the focus is still of what it stood in for.
            Some(away) if away.stands_in.is_focused(window) => away.left,
            _ => window.focused(cx),
        };
        // An element that goes because it was given the focus back would come and go without end.
        let returned = self.returned.take();
        let left = left.filter(|left| returned.as_ref() != Some(left));
        let stands_in = window
            .focus_lost_restore_target(cx)
            .unwrap_or_else(|| self.home.clone());
        window.focus(&stands_in, cx);
        self.away = Some(Away { left, stands_in });
        // The framework draws no frame for a focus that moves here.
        window.on_next_frame(|window, _| window.refresh());
    }

    /// A frame was drawn: what left takes the focus back if it is in it. A focus that was moved
    /// meanwhile stays.
    fn drawn(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.due = false;
        self.returned = None;
        let Some(mut away) = self.away.take() else {
            return;
        };
        if !away.stands_in.is_focused(window) {
            return;
        }
        if let Some(left) = away.left.take_if(|left| left.is_rendered(window)) {
            window.focus(&left, cx);
            self.returned = Some(left);
            return;
        }
        // What stood in went before a frame had it with the focus, so no focus was lost.
        if away.stands_in != self.home && !away.stands_in.is_rendered(window) {
            window.focus(&self.home, cx);
            away.stands_in = self.home.clone();
        }
        self.away = Some(away).filter(|away| away.left.is_some());
    }
}

/// Keeps the keyboard in `window` when the element that has the focus leaves the screen: the
/// nearest element around it that is still there and can have the focus takes it, or `home`. When
/// the one that left is on screen again it takes the focus back, unless the focus was moved
/// meanwhile. An element that is given the focus before it is on screen has it when it comes.
///
/// - A control that is turned off while it has the focus counts as gone until it is on again.
/// - A press on the element that stands in is no move: what left still takes the focus back.
/// - Once an element has had the focus, one always has it: after [`Window::blur`] an element around
///   has it.
/// - An element that goes again as it is given the focus back is not given it another time.
///
/// Call it whenever the window's root view renders, with the handle that its outermost element
/// tracks. What left is looked for after each of these renders, so a root view that is not
/// rendered again gives nothing back.
pub fn keep(home: &FocusHandle, window: &mut Window, cx: &mut App) {
    let id = window.window_handle().window_id();
    let kept = per_window::<WindowFocus>(cx)
        .borrow()
        .get(&id)
        .and_then(|focus| focus.keeper.clone());
    let keeper = kept.unwrap_or_else(|| {
        let keeper = cx.new(|cx| Keeper::new(home.clone(), window, cx));
        let mut windows = per_window::<WindowFocus>(cx).borrow_mut();
        windows.entry(id).or_default().keeper = Some(keeper.clone());
        keeper
    });
    if keeper.read(cx).home != *home {
        keeper.update(cx, |keeper, _| keeper.home = home.clone());
    }
    if keeper.read(cx).waits() {
        keeper.update(cx, |keeper, _| keeper.due = true);
        window.on_next_frame(move |window, cx| {
            keeper.update(cx, |keeper, cx| keeper.drawn(window, cx));
        });
    }
}
