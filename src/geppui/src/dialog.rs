//! Modal dialog (`.profile-dialog`): 420px, 14px radius, backdrop without animation,
//! the panel plays `profile-enter`. A press on the backdrop or the close button dismisses.
//! Like `showModal()`, focus moves inside when it opens (the first control, or the one the
//! host names) and Tab cycles through the dialog's controls only: its layer is exclusive.
//!
//! The panel is as high as its content, which is padded, or it is filled by a content that scrolls
//! by itself ([`Dialog::filled`]).
//!
//! A title takes three lines at most, so the close button and the content stay in the window
//! however long a name in it is. A longer one ends with an ellipsis, and its tooltip has all of it.
use std::rc::Rc;

use gpui::{
    AnyElement, App, Div, ElementId, FocusHandle, InteractiveElement, IntoElement, ParentElement,
    Pixels, RenderOnce, SharedString, Styled, TruncateFrom, Window, div, prelude::FluentBuilder,
    px,
};

use crate::keymap::controls::dialog as dialog_keys;
use crate::layers::{focus_next, focus_previous, has_keyboard, panel as panel_of};
use crate::{
    Accessible, AutomationId, Band, Metrics, css_weight, icon_button, layer, metrics,
    popover::enter_progress, scroll_area, titled,
};

#[cfg(test)]
mod tests;

type Handler = Rc<dyn Fn(&mut Window, &mut App)>;

/// The modal dialog; build it with [`dialog`].
#[derive(IntoElement)]
pub struct Dialog {
    id: SharedString,
    title: SharedString,
    close_label: Option<SharedString>,
    width: f32,
    /// The height of a panel that its content fills.
    filled: Option<f32>,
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
        filled: None,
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
    /// The panel is `height` CSS pixels high, capped to the viewport less 18px, and the content
    /// fills it from edge to edge under the title: for a content that has a padding of its own and
    /// scrolls by itself. Without this the panel is as high as its content, which is padded, and
    /// scrolls as a whole when the viewport is lower.
    pub fn filled(mut self, height: f32) -> Self {
        self.filled = Some(height);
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
        let panel = focused_panel(&self.id, &self.initial_focus, window, cx);
        let max_h = f32::from(viewport.height) - f32::from(m.px(18.0));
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
        // What the title has beside the padding, the button and its gap, and the scroll bar.
        let room = px(width) - m.border(1.0) * 2.0 - m.px(2.0 * 22.0 + 11.0 + 32.0 + 11.0);
        let cut = is_cut(&self.title, room, m, window, cx);
        let title = shown_title(&self.id, self.title.clone(), cut, m);
        let heading = heading(title, m).child(close);
        let height = self.filled.map(|height| m.px(height));
        let content = if height.is_some() {
            filling(heading, self.children, m).into_any_element()
        } else {
            let max_h = px(max_h - 2.0 * f32::from(m.border(1.0)));
            scrolling(&self.id, max_h, heading, self.children, window, cx).into_any_element()
        };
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
                            .when_some(height, |panel, height| panel.h(height))
                            .child(content),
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

/// The handle of the panel of the dialog `id`, which has the focus go inside as it opens: to
/// `initial`, or to the first control.
fn focused_panel(
    id: &SharedString,
    initial: &Option<FocusHandle>,
    window: &mut Window,
    cx: &mut App,
) -> FocusHandle {
    let state = window.use_keyed_state(
        ElementId::Name(SharedString::from(format!("{id}::focus"))),
        cx,
        |_, cx| DialogFocus {
            panel: cx.focus_handle(),
            placed: false,
        },
    );
    let panel = state.read(cx).panel.clone();
    if !state.read(cx).placed {
        let (panel, initial) = (panel.clone(), initial.clone());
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
    panel
}

/// The row of the title, which takes the close button at its end.
fn heading(title: AnyElement, m: Metrics) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(m.px(11.0))
        .child(title)
}

/// `.profile-dialog.ui-scrollbar { overflow: auto }`: a taller dialog scrolls as a whole, with the
/// 11px custom bar inside the border only while it overflows.
fn scrolling(
    id: &SharedString,
    max_height: Pixels,
    heading: Div,
    children: Vec<AnyElement>,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let m = metrics(window, cx);
    let key = ElementId::Name(SharedString::from(format!("{id}::scroll")));
    let scroll = window.use_keyed_state(key, cx, |_, _| gpui::ScrollHandle::new());
    let scroll = scroll.read(cx).clone();
    let content = div().py(m.px(18.0)).px(m.px(22.0));
    scroll_area(format!("{id}-scroller"), &scroll)
        .gutter(11.0, 5.0)
        .arrows(true)
        .auto_gutter()
        .max_height(max_height)
        .child(content.child(heading).children(children))
}

/// The heading, and the content in all that is left of the panel.
fn filling(heading: Div, children: Vec<AnyElement>, m: Metrics) -> impl IntoElement + use<> {
    let heading = heading
        .flex_none()
        .pt(m.px(18.0))
        .pb(m.px(11.0))
        .px(m.px(22.0));
    let content = div().flex_1().min_h_0().children(children);
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(heading)
        .child(content)
}

/// The most lines of a title.
const TITLE_LINES: usize = 3;
/// The size of its letters, in CSS pixels, and their weight.
const TITLE_SIZE: f32 = 18.0;
const TITLE_WEIGHT: f32 = 600.0;

/// Whether `title` needs more lines than it may take in a place of `width`, as the framework finds
/// it out when it cuts one.
fn is_cut(title: &SharedString, width: Pixels, m: Metrics, window: &Window, cx: &App) -> bool {
    let font = crate::fonts(cx).ui.font(css_weight(TITLE_WEIGHT));
    let system = window.text_system();
    let mut wrapper = system.line_wrapper(font, m.px(TITLE_SIZE));
    let (lines, from) = (TITLE_LINES, TruncateFrom::End);
    let cut = wrapper.truncate_wrapped_line(title.clone(), width, lines, "\u{2026}", &[], from);
    cut.0 != *title
}

/// The title of the dialog `id`, in the row of the close button. One that is `cut` ends with an
/// ellipsis, and has a tooltip.
fn shown_title(id: &SharedString, title: SharedString, cut: bool, m: Metrics) -> AnyElement {
    let shown = div()
        .min_w_0()
        .text_size(m.px(TITLE_SIZE))
        .line_height(m.px(28.0))
        .font_weight(css_weight(TITLE_WEIGHT))
        .child(crate::wrapped_text(title.clone()));
    if !cut {
        return shown.into_any_element();
    }
    let id = SharedString::from(format!("{id}-title"));
    let shown = shown.line_clamp(TITLE_LINES).text_ellipsis();
    titled(shown.automation_id(id.clone()), id, Some(title)).into_any_element()
}
