//! Form controls:
//! - [`Switch`] is a 30×18 track with a 12px thumb and no transition;
//! - [`Checkbox`] is a native-style checkbox with an accent colour;
//! - [`Select`] is a dropdown ([`crate::select`](mod@crate::select)).
use std::rc::Rc;

use gpui::{
    App, Hsla, InteractiveElement, IntoElement, MouseButton, ParentElement, RenderOnce,
    SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};

use crate::focus::{self, ControlFocus};
pub use crate::select::{Select, select};
use crate::{Accessible, AutomationId, icon, metrics};

type Toggle = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// Focus ring of `button:focus-visible` (2px `--ring`, offset 3px), as a spread shadow.
pub(crate) fn ring(color: Hsla, m: crate::Metrics, radius_offset: f32) -> gpui::BoxShadow {
    gpui::BoxShadow::new(px(0.0), px(0.0), color).spread_radius(m.px(2.0 + radius_offset))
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
        div()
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
            .focus_visible(move |s| s.shadow(vec![ring(t.ring, m, 1.0)]))
            .flex_none()
            .relative()
            .w(m.px(30.0))
            .h(m.px(18.0))
            .rounded(m.px(20.0))
            .border(m.border(1.0))
            .border_color(if on { t.accent } else { t.input_border })
            .bg(if on { t.accent } else { t.input })
            // `.workspace-switch` has no `:disabled` rule: a disabled switch looks the same
            // (a paused plugin's card) and only stops taking input.
            .when(!self.disabled, |el| el.cursor_pointer())
            .when_some(handler, |el, h| el.on_click(move |_, w, cx| h(&!on, w, cx)))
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
            )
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
        let dark = t.brightness == crate::Brightness::Dark;
        let on = self.checked;
        // The unchecked box follows the colour scheme.
        let (box_bg, box_border) = if dark {
            (gpui::rgb(0x3b3b3b), gpui::rgb(0x858585))
        } else {
            (gpui::rgb(0xffffff), gpui::rgb(0x767676))
        };
        let handler = self.on_toggle.clone().filter(|_| !self.disabled);
        let own = focus::control(&self.id, self.focus.clone(), window, cx);
        div()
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
            .focus_visible(move |s| s.shadow(vec![ring(t.ring, m, 1.0)]))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .size(m.px(self.size))
            .rounded(m.px(2.0))
            .border(m.border(1.0))
            .border_color(if on { t.accent } else { box_border.into() })
            .bg(if on { t.accent } else { box_bg.into() })
            .when(!self.disabled, |el| el.cursor_pointer())
            .when_some(handler, |el, h| {
                el.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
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
            })
    }
}
