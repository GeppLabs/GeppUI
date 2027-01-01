//! A tooltip for an element of the program's own.
use gpui::{
    App, InteractiveElement, IntoElement, RenderOnce, SharedString, StatefulInteractiveElement,
    Window,
};

use super::{drag_over_listener, hover_state, press_listener};
use crate::Ring;
use crate::pressable::tooltip;

/// A host element with a `title`-like tooltip: hidden after a press, or while a drag passes
/// over it, until the pointer leaves (see [`IconButton`]). The element must not set its own
/// hover listener.
#[derive(IntoElement)]
pub struct Titled {
    element: gpui::Stateful<gpui::Div>,
    key: SharedString,
    text: Option<SharedString>,
    still: bool,
    ring: Ring,
}

/// Wraps `element` with the tooltip `text` (none: the element is returned unchanged).
pub fn titled(
    element: gpui::Stateful<gpui::Div>,
    key: impl Into<SharedString>,
    text: Option<SharedString>,
) -> Titled {
    Titled {
        element,
        key: key.into(),
        text,
        still: false,
        ring: Ring::default(),
    }
}

impl Titled {
    /// The hover only shows the tooltip: no eased progress, so the element asks for no frame
    /// as the pointer comes and goes (a list's rows, which may change under a resting
    /// pointer as the list scrolls).
    pub fn still(mut self) -> Self {
        self.still = true;
        self
    }

    /// The focus ring of the element, which shows none by itself ([`Ring::of`]).
    pub fn ring(mut self, ring: Ring) -> Self {
        self.ring = ring;
        self
    }
}

impl RenderOnce for Titled {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Some(text) = self.text.filter(|t| !t.is_empty()) else {
            return self.ring.around(self.element);
        };
        let (state, _, _) = hover_state(&self.key, window, cx);
        let quiet = state.read(cx).pressed;
        let element = self
            .element
            .on_hover(crate::pressable::hover_listener_with(
                state.clone(),
                self.still,
            ))
            .on_any_mouse_down(press_listener(state.clone()))
            .on_mouse_move(drag_over_listener(state));
        let element = if quiet {
            element
        } else {
            element.tooltip(tooltip(text, None))
        };
        self.ring.around(element)
    }
}
