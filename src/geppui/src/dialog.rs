//! Modal dialog (`.profile-dialog`): 420px, 14px radius, backdrop without animation,
//! the panel plays `profile-enter`. A press on the backdrop or the close button dismisses.
//! Like `showModal()`, focus moves inside when it opens (the first control, or the one the
//! host names) and Tab cycles through the dialog's controls only: its layer is exclusive.
use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, FocusHandle, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, SharedString, Styled, Window, div, prelude::FluentBuilder, px,
};

use crate::keymap::controls::dialog as dialog_keys;
use crate::layers::{focus_next, focus_previous, has_keyboard, panel as panel_of};
use crate::{
    Accessible, AutomationId, Band, css_weight, icon_button, layer, metrics,
    popover::enter_progress, scroll_area,
};

type Handler = Rc<dyn Fn(&mut Window, &mut App)>;

/// The modal dialog; build it with [`dialog`].
#[derive(IntoElement)]
pub struct Dialog {
    id: SharedString,
    title: SharedString,
    close_label: Option<SharedString>,
    width: f32,
    children: Vec<AnyElement>,
    on_dismiss: Option<Handler>,
    initial_focus: Option<FocusHandle>,
}

/// Focus state of one open dialog.
struct DialogFocus {
    panel: FocusHandle,
    placed: bool,
}

/// A modal dialog with the given id and title; its content goes in as children.
pub fn dialog(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Dialog {
    Dialog {
        id: id.into(),
        title: title.into(),
        close_label: None,
        width: 420.0,
        children: Vec::new(),
        on_dismiss: None,
        initial_focus: None,
    }
}

impl Dialog {
    /// Panel width in CSS pixels (420 by default), capped to the viewport less 22px.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
    /// The close button's accessible name and tooltip for this dialog; by default the
    /// installed [`crate::Labels::close`].
    pub fn close_label(mut self, label: impl Into<SharedString>) -> Self {
        self.close_label = Some(label.into());
        self
    }
    /// Called when a press lands outside the panel, when the close button is clicked, and by
    /// [`layers::escape`](crate::layers::escape) when the dialog is the innermost open layer that
    /// hears Escape.
    ///
    /// Two dialogs of the window's own each judge a press by themselves, so one outside both calls
    /// both. A press in a layer that was opened in the dialog is not outside it.
    pub fn on_dismiss(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(handler));
        self
    }
    /// The control that takes focus when the dialog opens (`autoFocus`); by default the
    /// first one.
    pub fn initial_focus(mut self, handle: &FocusHandle) -> Self {
        self.initial_focus = Some(handle.clone());
        self
    }
}

impl ParentElement for Dialog {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

impl RenderOnce for Dialog {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = crate::theme(cx);
        let m = metrics(window, cx);
        let progress = enter_progress(&self.id, window, cx);
        let viewport = window.viewport_size();
        let max_width = f32::from(viewport.width) - f32::from(m.px(22.0));
        let width = f32::from(m.px(self.width)).min(max_width);
        let lift = f32::from(m.px(-4.0)) * (1.0 - progress);
        let dismiss_outside = self.on_dismiss.clone();
        let dismiss_close = self.on_dismiss.clone();
        let state = window.use_keyed_state(
            ElementId::Name(SharedString::from(format!("{}::focus", self.id))),
            cx,
            |_, cx| DialogFocus {
                panel: cx.focus_handle(),
                placed: false,
            },
        );
        let panel = state.read(cx).panel.clone();
        let scroll = window
            .use_keyed_state(
                ElementId::Name(SharedString::from(format!("{}::scroll", self.id))),
                cx,
                |_, _| gpui::ScrollHandle::new(),
            )
            .read(cx)
            .clone();
        let max_h = f32::from(viewport.height) - f32::from(m.px(18.0));
        if !state.read(cx).placed {
            let (panel, initial) = (panel.clone(), self.initial_focus.clone());
            let state = state.clone();
            // After this frame is painted, its tab stops include the dialog's.
            // A host that already focused a control inside (a form's first field) keeps it.
            window.defer(cx, move |window, cx| {
                // Behind another exclusive layer the focus is not the dialog's to move: it takes
                // it when it is drawn with none above.
                if !has_keyboard(&panel, window, cx) {
                    return;
                }
                state.update(cx, |s, _| s.placed = true);
                if panel.contains_focused(window, cx) {
                    return;
                }
                match &initial {
                    Some(handle) => window.focus(handle, cx),
                    None => focus_next(window, cx),
                }
            });
        }
        let close = icon_button(SharedString::from(format!("{}-close", self.id)), "x-mark")
            .label(
                self.close_label
                    .clone()
                    .unwrap_or_else(|| crate::labels(cx).close.clone()),
            )
            .size(32.0, 18.0)
            .color(t.text_muted)
            .when_some(dismiss_close, |b, h| b.on_click(move |_, w, cx| h(w, cx)));
        let closes = self.on_dismiss.clone();
        layer(
            self.id.clone(),
            Band::DIALOG,
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .bg(t.dialog_backdrop)
                .flex()
                .items_center()
                .justify_center()
                .font_family(crate::fonts(cx).ui.name.clone())
                .child(
                    panel_of(
                        div()
                            .automation_id(self.id.clone())
                            .accessible_role(gpui::Role::Dialog)
                            .accessible_name(self.title.clone())
                            .track_focus(&panel)
                            .key_context(dialog_keys::CONTEXT)
                            .on_action(|_: &dialog_keys::FocusNext, window, cx| {
                                focus_next(window, cx)
                            })
                            .on_action(|_: &dialog_keys::FocusPrevious, window, cx| {
                                focus_previous(window, cx)
                            })
                            .occlude()
                            .relative()
                            .top(px(lift))
                            .w(px(width))
                            .max_h(px(max_h))
                            .overflow_hidden()
                            .rounded(m.px(14.0))
                            .border(m.border(1.0))
                            .border_color(t.border)
                            .bg(t.elevated)
                            .shadow(vec![m.shadow(t.shadow_dialog)])
                            .text_size(m.px(13.0))
                            .line_height(m.px(17.0))
                            .text_color(t.text)
                            .opacity(progress)
                            // `.profile-dialog.ui-scrollbar { overflow: auto }`: a taller dialog
                            // scrolls as a whole, with the 11px custom bar inside the border only
                            // while it overflows.
                            .child(
                                scroll_area(format!("{}-scroller", self.id), &scroll)
                                    .gutter(11.0, 5.0)
                                    .arrows(true)
                                    .auto_gutter()
                                    .max_height(px(max_h - 2.0 * f32::from(m.border(1.0))))
                                    .child(
                                        div()
                                            .py(m.px(18.0))
                                            .px(m.px(22.0))
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .justify_between()
                                                    .gap(m.px(11.0))
                                                    .child(
                                                        div()
                                                            .text_size(m.px(18.0))
                                                            .line_height(m.px(28.0))
                                                            .font_weight(css_weight(600.0))
                                                            .child(self.title.clone()),
                                                    )
                                                    .child(close),
                                            )
                                            .children(self.children),
                                    ),
                            ),
                    )
                    .when_some(dismiss_outside, |panel, h| {
                        panel.on_press_outside(move |w, cx| h(w, cx))
                    }),
                ),
        )
        .exclusive(&panel)
        .when_some(closes, |layer, close| {
            layer.on_escape(move |window, cx| close(window, cx))
        })
    }
}
