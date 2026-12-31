//! Form controls:
//! - [`Switch`] is a 30×18 track with a 12px thumb and no transition;
//! - [`Checkbox`] is a native-style checkbox with an accent colour;
//! - [`Select`] is a dropdown ([`crate::select`](mod@crate::select)).
use std::rc::Rc;

use gpui::{
    App, FocusHandle, Hsla, InteractiveElement, IntoElement, MouseButton, ParentElement,
    RenderOnce, SharedString, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder,
};

use crate::focus::{self, ControlFocus};
use crate::keymap::controls::pressable::CONTEXT;
use crate::pressable::in_question;
pub use crate::select::{Select, select};
use crate::{Accessible, AutomationId, Ring, icon, metrics};

type Toggle = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// The width of the focus ring of a switch and a checkbox, in CSS pixels.
const RING: f32 = 3.0;

/// `element`, the control focused through `own` that shows `on`, with Enter and Space in a question.
/// Elsewhere they are clicks of the framework's own.
fn keys_in_question<E: InteractiveElement>(
    element: E,
    own: &FocusHandle,
    on: bool,
    toggle: &Toggle,
) -> E {
    let toggle = toggle.clone();
    let toggles = in_question(own.clone(), move |window, cx| toggle(&!on, window, cx));
    element.key_context(CONTEXT).on_action(toggles)
}

/// The background and the border of a mark that is not set, which follow the colour scheme.
pub(crate) fn unchecked(t: crate::Theme) -> (Hsla, Hsla) {
    let (back, border) = if t.brightness == crate::Brightness::Dark {
        (0x3b3b3b, 0x858585)
    } else {
        (0xffffff, 0x767676)
    };
    (gpui::rgb(back).into(), gpui::rgb(border).into())
}

/// The 30×18 switch; build it with [`switch`].
#[derive(IntoElement)]
pub struct Switch {
    id: SharedString,
    checked: bool,
    disabled: bool,
    label: Option<SharedString>,
    on_toggle: Option<Toggle>,
    focus: Option<ControlFocus>,
}

/// A `role=switch` checkbox.
pub fn switch(id: impl Into<SharedString>, checked: bool) -> Switch {
    Switch {
        id: id.into(),
        checked,
        disabled: false,
        label: None,
        on_toggle: None,
        focus: None,
    }
}

impl Switch {
    /// Whether the switch is disabled: it looks the same but is not focusable and ignores
    /// clicks.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    /// Accessible name (the visible label lives in the host row).
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
    /// Uses a host-owned focus handle (to move focus to this control programmatically).
    pub fn focus(mut self, handle: impl Into<ControlFocus>) -> Self {
        self.focus = Some(handle.into());
        self
    }
    /// The handler called on click with the new checked state.
    pub fn on_toggle(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Switch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = crate::theme(cx);
        let m = metrics(window, cx);
        let on = self.checked;
        let handler = self.on_toggle.clone().filter(|_| !self.disabled);
        let own = focus::control(&self.id, self.focus.clone(), window, cx);
        let ring = Ring::of(&own, m.px(RING), window, cx).enabled(!self.disabled);
        let element = div()
            .automation_id(self.id.clone())
            .accessible_role(gpui::Role::Switch)
            .when(self.disabled, |el| {
                focus::takes_press(el.accessible_disabled())
            })
            .when_some(self.label.clone(), |el, label| el.accessible_name(label))
            .accessible_toggled(if on {
                gpui::Toggled::True
            } else {
                gpui::Toggled::False
            })
            .when(!self.disabled, |el| focus::track(el, &own, window))
            .flex_none()
            .relative()
            .w(m.px(30.0))
            .h(m.px(18.0))
            .rounded(m.px(20.0))
            .border(m.border(1.0))
            .border_color(if on { t.accent } else { t.input_border })
            .bg(if on { t.accent } else { t.input })
            // A disabled switch looks the same and only stops taking input.
            .when(!self.disabled, |el| el.cursor_pointer())
            .when_some(handler, |el, h| {
                keys_in_question(el, &own, on, &h).on_click(move |_, w, cx| h(&!on, w, cx))
            })
            .child(
                div()
                    .absolute()
                    .top(m.px(2.0))
                    // The thumb sits inside the 1px border: CSS left 2px → 14px.
                    .left(m.px(if on { 14.0 } else { 2.0 } - 1.0))
                    .size(m.px(12.0))
                    .rounded_full()
                    .bg(if on {
                        t.primary_foreground
                    } else {
                        t.text_muted
                    }),
            );
        ring.around(element)
    }
}

/// A checkbox; build it with [`checkbox`].
#[derive(IntoElement)]
pub struct Checkbox {
    id: SharedString,
    checked: bool,
    label: Option<SharedString>,
    disabled: bool,
    size: f32,
    on_toggle: Option<Toggle>,
    focus: Option<ControlFocus>,
}

/// A native-style checkbox with the accent colour, 13px by default.
pub fn checkbox(id: impl Into<SharedString>, checked: bool) -> Checkbox {
    Checkbox {
        id: id.into(),
        checked,
        label: None,
        disabled: false,
        size: 13.0,
        on_toggle: None,
        focus: None,
    }
}

impl Checkbox {
    /// The accessible name (a wrapping label or `aria-label`).
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
    /// Whether the checkbox is disabled: not focusable and not toggled by clicks.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    /// Box size in CSS pixels (13 by default).
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }
    /// Uses a host-owned focus handle (to move focus to this control programmatically).
    pub fn focus(mut self, handle: impl Into<ControlFocus>) -> Self {
        self.focus = Some(handle.into());
        self
    }
    /// The handler called on click with the new checked state.
    pub fn on_toggle(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Checkbox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = crate::theme(cx);
        let m = metrics(window, cx);
        let on = self.checked;
        let (box_bg, box_border) = unchecked(t);
        let handler = self.on_toggle.clone().filter(|_| !self.disabled);
        let own = focus::control(&self.id, self.focus.clone(), window, cx);
        let ring = Ring::of(&own, m.px(RING), window, cx).enabled(!self.disabled);
        let element = div()
            .automation_id(self.id.clone())
            .accessible_role(gpui::Role::CheckBox)
            .when(self.disabled, |el| {
                focus::takes_press(el.accessible_disabled())
            })
            .when_some(self.label.clone(), |el, label| el.accessible_name(label))
            .accessible_toggled(if on {
                gpui::Toggled::True
            } else {
                gpui::Toggled::False
            })
            .when(!self.disabled, |el| focus::track(el, &own, window))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .size(m.px(self.size))
            .rounded(m.px(2.0))
            .border(m.border(1.0))
            .border_color(if on { t.accent } else { box_border })
            .bg(if on { t.accent } else { box_bg })
            .when(!self.disabled, |el| el.cursor_pointer())
            .when_some(handler, |el, h| {
                keys_in_question(el, &own, on, &h)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, w, cx| {
                        cx.stop_propagation();
                        h(&!on, w, cx)
                    })
            })
            .when(on, |el| {
                el.child(
                    icon("check", m)
                        .size(self.size - 2.0)
                        .color(t.primary_foreground),
                )
            });
        ring.around(element)
    }
}
