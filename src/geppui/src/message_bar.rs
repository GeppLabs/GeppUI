//! The message bar: a message about what a panel shows, with the actions that answer it, in a
//! band above the panel's content.
//!
//! It takes its own height, so it covers nothing, and it never takes the focus. The actions,
//! the caller's elements (a [`crate::Button`]) with their own ids, stand beside the message in
//! their order and go under it where the panel is narrow; one that is wider than the panel is
//! not shortened. When an action closes the bar, the focus goes with it: the caller moves it
//! to what the person goes on with.
//!
//! The message's automation id is `{id}-message`, or one of the caller's
//! ([`MessageBar::message_id`]), and [`MessageBar::announce`] says how it reaches a person who
//! does not see it.
use gpui::{
    AnyElement, App, Element, IntoElement, ParentElement, RenderOnce, Role, SharedString,
    StatefulInteractiveElement, Styled, Window, accesskit::Live, div, prelude::FluentBuilder,
};

use crate::{Accessible, AutomationId, metrics};

#[cfg(test)]
mod tests;

/// How assistive technology says a message ([`MessageBar::announce`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Announce {
    /// When it comes or changes, after what is being said: a status.
    #[default]
    Status,
    /// When it comes or changes, at once, for one that cannot wait: an alert.
    Alert,
    /// Not by itself, only when the person reads it: another element says it.
    Quiet,
}

/// A message bar; build it with [`message_bar`].
#[derive(IntoElement)]
pub struct MessageBar {
    id: SharedString,
    message: SharedString,
    message_id: Option<SharedString>,
    announce: Announce,
    actions: Vec<AnyElement>,
}

/// A bar whose automation id is `id`, with `message`, said as a status.
pub fn message_bar(id: impl Into<SharedString>, message: impl Into<SharedString>) -> MessageBar {
    MessageBar {
        id: id.into(),
        message: message.into(),
        message_id: None,
        announce: Announce::default(),
        actions: Vec::new(),
    }
}

impl MessageBar {
    /// The automation id of the message (`{id}-message` by default). A message with another
    /// id is another element to assistive technology, so the same words can be a new message.
    pub fn message_id(mut self, id: impl Into<SharedString>) -> Self {
        self.message_id = Some(id.into());
        self
    }
    /// How assistive technology says the message (as a status by default).
    pub fn announce(mut self, announce: Announce) -> Self {
        self.announce = announce;
        self
    }
    /// Adds an action after the ones already there.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }
}

/// The message's element: its words, and how assistive technology says them.
fn said(id: SharedString, message: SharedString, announce: Announce) -> impl Element {
    let (role, live) = match announce {
        Announce::Status => (Role::Status, Live::Polite),
        Announce::Alert => (Role::Alert, Live::Assertive),
        Announce::Quiet => (Role::Label, Live::Off),
    };
    div()
        .automation_id(id)
        .accessible(role, message.clone())
        // A label is read by its value.
        .when(role == Role::Label, |el| el.aria_value(message.clone()))
        .min_w_0()
        .child(message)
        .accessible_live(live)
}

impl RenderOnce for MessageBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = crate::theme(cx);
        let m = metrics(window, cx);
        let Self {
            id,
            message,
            message_id,
            announce,
            actions,
        } = self;
        let message_id = message_id.unwrap_or_else(|| format!("{id}-message").into());
        div()
            .automation_id(id)
            .flex()
            .flex_none()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(m.px(8.0))
            .py(m.px(6.0))
            .px(m.px(10.0))
            .border_b(m.border(1.0))
            .border_color(t.accent_border)
            .bg(t.accent_soft)
            .text_color(t.text)
            .text_size(m.px(12.0))
            .line_height(m.px(16.0))
            .child(said(message_id, message, announce))
            .when(!actions.is_empty(), |el| {
                el.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .max_w_full()
                        .gap(m.px(8.0))
                        .children(actions),
                )
            })
    }
}
