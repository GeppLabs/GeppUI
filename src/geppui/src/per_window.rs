//! What the library keeps for each window, forgotten when the window closes.
use std::cell::RefCell;
use std::collections::HashMap;

use gpui::{App, Global, WindowId};

/// The `T` of each window. It lives on the UI thread, which draws every window; the cell lets
/// code that draws change its window's own without a mutable borrow of the application.
struct PerWindow<T>(RefCell<HashMap<WindowId, T>>);

impl<T: 'static> Global for PerWindow<T> {}

/// The `T` of every window, installed on first use together with the forgetting of closed windows.
pub(crate) fn per_window<T: 'static>(cx: &mut App) -> &RefCell<HashMap<WindowId, T>> {
    if !cx.has_global::<PerWindow<T>>() {
        cx.set_global(PerWindow::<T>(RefCell::default()));
        cx.on_window_closed(|cx, closed| {
            if let Some(windows) = installed::<T>(cx) {
                windows.borrow_mut().remove(&closed);
            }
        })
        .detach();
    }
    &cx.global::<PerWindow<T>>().0
}

/// The `T` of every window, if any was ever asked for.
pub(crate) fn installed<T: 'static>(cx: &App) -> Option<&RefCell<HashMap<WindowId, T>>> {
    cx.try_global::<PerWindow<T>>().map(|windows| &windows.0)
}
