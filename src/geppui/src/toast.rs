//! Transient status toast: centred at the bottom of the window,
//! `bottom_offset` CSS pixels above it, surface colours, 10px radius. A press on it goes to nothing
//! that is under it, and a press beside it goes to what is there. The wheel scrolls what is under it.
//! Assistive technology says its message, after what is being said, when the toast comes and
//! when the message changes, unless the program asks otherwise ([`Toast::announce`]). The host
//! decides the lifetime (3.2s is typical).
use gpui::{
    App, FontWeight, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString,
    Styled, TextRun, Window, div, rgba,
};

use crate::{Announce, AutomationId, Band, Shadow, layer, metrics};

#[cfg(test)]
mod tests;

/// The status toast; build it with [`toast`].
#[derive(IntoElement)]
pub struct Toast {
    id: SharedString,
    message: SharedString,
    bottom_offset: f32,
    announce: Announce,
}

/// A toast whose automation id is `id`.
pub fn toast(
    id: impl Into<SharedString>,
    message: impl Into<SharedString>,
    bottom_offset: f32,
) -> Toast {
    Toast {
        id: id.into(),
        message: message.into(),
        bottom_offset,
        announce: Announce::Status,
    }
}

impl Toast {
    /// How assistive technology says the message ([`Announce::Status`] by default).
    pub fn announce(mut self, how: Announce) -> Self {
        self.announce = how;
        self
    }
}

impl RenderOnce for Toast {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = crate::theme(cx);
        let m = metrics(window, cx);
        let shadow = Shadow {
            x: 0.0,
            y: 6.0,
            blur: 20.0,
            spread: 0.0,
            color: rgba(0x00000026).into(),
        };
        // `position: fixed; left: 50%` shrink-to-fit: the box wraps at half the viewport
        // before `max-width: calc(100vw - 32px)` applies.
        let viewport = f32::from(window.viewport_size().width);
        let max_width = (viewport - f32::from(m.px(32.0))).min(viewport / 2.0);
        // A definite width lets GPUI wrap the text and size the box for every line; the
        // natural single-line width keeps short messages shrink-wrapped.
        let run = TextRun {
            len: self.message.len(),
            font: crate::fonts(cx).ui.font(FontWeight::NORMAL),
            color: t.text,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let natural = f32::from(
            window
                .text_system()
                .shape_line(self.message.clone(), m.px(12.0), &[run], None)
                .width,
        ) + f32::from(m.px(32.0))
            + 2.0 * f32::from(m.border(1.0));
        let width = natural.ceil().min(max_width);
        layer(
            self.id.clone(),
            Band::NOTICE,
            div()
                .absolute()
                .left_0()
                .bottom(m.px(self.bottom_offset))
                .w_full()
                .flex()
                .justify_center()
                .child(
                    self.announce.show(
                        div()
                            .automation_id(self.id)
                            .block_mouse_except_scroll()
                            .w(gpui::px(width))
                            .px(m.px(16.0))
                            .py(m.px(10.0))
                            .rounded(m.px(10.0))
                            .border(m.border(1.0))
                            .border_color(t.border)
                            .bg(t.surface)
                            .shadow(vec![m.shadow(shadow)])
                            .text_size(m.px(12.0))
                            .line_height(m.px(16.0))
                            .text_color(t.text)
                            .font_family(crate::fonts(cx).ui.name.clone()),
                        self.message,
                    ),
                ),
        )
    }
}
