//! A badge: a short text that stands out beside something, such as a state ("New", "3
//! waiting") or a count. It is a label and answers no press; one that the person can act on
//! is a [`crate::Button`].
//!
//! It is 18px high, with 10px text in a pill of a soft tone of its colour, and takes the room of
//! its text up to 160px. In a narrower row it shrinks: the text is one line, and one that does not
//! fit ends with "…". With an id ([`Badge::id`]) the text is its accessible name, whole.
use gpui::{
    App, Hsla, IntoElement, ParentElement, RenderOnce, Role, SharedString, Styled, Window, div,
};

use crate::{Accessible, AutomationId, css_weight, metrics};

/// How much of the badge's colour its background and its border have.
const FILL: f32 = 0.12;
const EDGE: f32 = 0.32;

/// A badge; build it with [`badge`].
#[derive(IntoElement)]
pub struct Badge {
    id: Option<SharedString>,
    text: SharedString,
    color: Option<Hsla>,
}

/// A badge that says `text`, in the colour of secondary text.
pub fn badge(text: impl Into<SharedString>) -> Badge {
    Badge {
        id: None,
        text: text.into(),
        color: None,
    }
}

impl Badge {
    /// Its automation id. With one it is a label that assistive technology reads; without one it
    /// is part of the text it stands in.
    pub fn id(mut self, id: impl Into<SharedString>) -> Self {
        self.id = Some(id.into());
        self
    }
    /// The colour of its text; the background and the border are soft tones of it.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

impl RenderOnce for Badge {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = crate::theme(cx);
        let m = metrics(window, cx);
        let color = self.color.unwrap_or(t.text_muted);
        let pill = div()
            .flex()
            .items_center()
            .min_w_0()
            .max_w(m.px(160.0))
            .h(m.px(18.0))
            .px(m.px(7.0))
            .rounded(m.px(9.0))
            .border(m.border(1.0))
            .border_color(color.opacity(EDGE))
            .bg(color.opacity(FILL))
            .text_color(color)
            .text_size(m.px(10.0))
            .line_height(m.px(14.0))
            .font_weight(css_weight(600.0))
            .child(div().min_w_0().truncate().child(self.text.clone()));
        match self.id {
            Some(id) => pill
                .automation_id(id)
                .accessible(Role::Label, self.text)
                .into_any_element(),
            None => pill.into_any_element(),
        }
    }
}

#[cfg(test)]
mod tests;
