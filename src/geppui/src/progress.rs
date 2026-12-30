//! How much of something is done: a thin bar, as wide as its place. What nobody can say the amount of
//! has a [`crate::working`](mod@crate::working) mark instead.
use gpui::{
    App, Hsla, IntoElement, ParentElement, RenderOnce, Role, SharedString, Styled, Window, div,
    relative,
};

use crate::{Accessible, AutomationId, metrics, theme};

#[cfg(test)]
mod tests;

/// The height of the bar, CSS pixels.
const HEIGHT: f32 = 4.0;

/// The bar; build it with [`progress_bar`].
#[derive(IntoElement)]
pub struct ProgressBar {
    id: SharedString,
    name: SharedString,
    done: f32,
    color: Option<Hsla>,
}

/// A bar whose automation id is `id`, for what `name` says, of which `done` is done: from 0 to 1.
/// Assistive technology reads the name and the amount in whole percents.
pub fn progress_bar(
    id: impl Into<SharedString>,
    name: impl Into<SharedString>,
    done: f32,
) -> ProgressBar {
    ProgressBar {
        id: id.into(),
        name: name.into(),
        // What is no number is nothing done.
        done: if done > 0.0 { done.min(1.0) } else { 0.0 },
        color: None,
    }
}

impl ProgressBar {
    /// The colour of what is done; the theme's accent without it.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

impl RenderOnce for ProgressBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (m, t) = (metrics(window, cx), theme(cx));
        // What is not done yet is not said to be.
        let percents = (self.done * 100.0).floor();
        let done = div()
            .h_full()
            .w(relative(self.done))
            .rounded(m.px(HEIGHT / 2.0))
            .bg(self.color.unwrap_or(t.accent));
        div()
            .automation_id(self.id)
            .accessible(Role::ProgressIndicator, self.name)
            .accessible_value(format!("{percents}%"))
            .w_full()
            .h(m.px(HEIGHT))
            .rounded(m.px(HEIGHT / 2.0))
            .overflow_hidden()
            .bg(t.text.opacity(0.14))
            .child(done)
    }
}
