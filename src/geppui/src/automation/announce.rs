//! How assistive technology says a message that a program shows.
use gpui::{Element, ParentElement, Role, SharedString, accesskit::Live, prelude::FluentBuilder};

use super::Accessible;

/// How assistive technology says a message: one of a [`crate::MessageBar`] or a [`crate::Toast`],
/// one given to a [`crate::Announcer`], or one that a program draws by itself
/// ([`Announce::show`]).
///
/// It says a message when its element comes and when its words change. An element that was off
/// the screen and is drawn again comes again, and the same words again are no change: where that
/// matters, a [`crate::Announcer`] says the message and its element is [`Announce::Quiet`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Announce {
    /// When it comes or changes, after what is being said: a status.
    #[default]
    Status,
    /// When it comes or changes, at once, for one that cannot wait: an alert.
    Alert,
    /// Not by itself, only when the person reads it: another element says it, or it comes
    /// and goes too often to be said.
    Quiet,
}

impl Announce {
    /// `element` with the words of `message` after its children, said this way.
    #[must_use = "the element it returns is the one that says the message"]
    pub fn show<E>(self, element: E, message: impl Into<SharedString>) -> impl Element
    where
        E: Accessible + Element + ParentElement,
    {
        let message: SharedString = message.into();
        self.say(element.child(crate::wrapped_text(message.clone())), message)
    }

    /// `element`, which shows `message` in a way of its own, with the role, the name and the
    /// setting that have assistive technology say the message this way.
    ///
    /// It comes last, as [`Accessible::accessible_live`] does, and every named element inside is
    /// said too: a control that answers the message stands beside it and not in it. On macOS the
    /// system says a message's value and not its name, and here only a quiet one has a value: a
    /// status and an alert are not said there yet.
    #[must_use = "the element it returns is the one that says the message"]
    pub fn say<E>(self, element: E, message: impl Into<SharedString>) -> impl Element
    where
        E: Accessible + Element,
    {
        let message: SharedString = message.into();
        let (role, live) = match self {
            Self::Status => (Role::Status, Live::Polite),
            Self::Alert => (Role::Alert, Live::Assertive),
            Self::Quiet => (Role::Label, Live::Off),
        };
        element
            .accessible(role, message.clone())
            // A label is read by its value.
            .when(role == Role::Label, |el| el.accessible_value(message))
            .accessible_live(live)
    }
}
