//! The announcer: one place of a window that says its messages to a person who does not see them.
//!
//! A message that is said where it is drawn ([`Announce::show`]) is said when its element comes or
//! its words change. That is right for what a person opens and finds once: a menu, a form, a
//! notice that comes and goes. A message of a panel is another matter: the panel may be out of
//! sight when the thing happens, it comes back with an old message, it may be drawn twice, and
//! the same words a second time change nothing. With an announcer the program says a message when
//! the thing happens ([`Announcer::say`]), and the panels show it with [`Announce::Quiet`].
//!
//! Each frame has one new message at most: the system is told of the elements that come in one
//! frame in no order of theirs, and of what comes in two frames in the order of the frames.
use std::collections::VecDeque;

use gpui::{IntoElement, ParentElement, SharedString, Styled, Window, div, px};

use crate::{Announce, AutomationId};

#[cfg(test)]
mod tests;

/// How many messages keep their element: assistive technology reads one a moment after it came,
/// and others may come with the frames that follow.
const KEPT: usize = 8;

/// How many wait for a frame at most: a minimized window draws none, however long.
const WAITING: usize = 16;

/// The messages of one window; keep it in the window's root view, which draws
/// [`Announcer::element`] in every frame.
#[derive(Debug)]
pub struct Announcer {
    id: SharedString,
    /// What waits for a frame of its own: the alerts, and what is said after them.
    alerts: VecDeque<SharedString>,
    others: VecDeque<SharedString>,
    said: VecDeque<Said>,
    /// How many were said so far.
    count: u64,
}

#[derive(Debug)]
struct Said {
    /// Its own, with its place among all of them: the same words again are another element.
    id: SharedString,
    how: Announce,
    words: SharedString,
}

impl Announcer {
    /// An announcer whose messages have the automation ids `{id}-1`, `{id}-2` and so on.
    pub fn new(id: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            alerts: VecDeque::new(),
            others: VecDeque::new(),
            said: VecDeque::new(),
            count: 0,
        }
    }

    /// Says `message` in a frame of its own: the next one, which the caller asks for, or one
    /// after it when others wait. An alert goes before what is no alert. Of the alerts that wait
    /// together only the first is said at once, because each would cut the one before it: the
    /// others are said after it.
    ///
    /// Words that wait already are said once, and one that is [`Announce::Quiet`] is not said.
    /// While the window draws nothing, the last 16 wait, and what is no alert gives way first.
    pub fn say(&mut self, how: Announce, message: impl Into<SharedString>) {
        let message = message.into();
        if how == Announce::Quiet || self.alerts.contains(&message) {
            return;
        }
        if how == Announce::Alert {
            self.others.retain(|words| *words != message);
            self.alerts.push_back(message);
        } else if !self.others.contains(&message) {
            self.others.push_back(message);
        }
        if self.alerts.len() + self.others.len() > WAITING {
            let _ = (self.others.pop_front()).or_else(|| self.alerts.pop_front());
        }
    }

    /// The next message that waits: how to say it, and its words.
    fn next(&mut self) -> Option<(Announce, SharedString)> {
        let Some(first) = self.alerts.pop_front() else {
            let next = self.others.pop_front()?;
            return Some((Announce::Status, next));
        };
        for alert in self.alerts.drain(..).rev() {
            self.others.push_front(alert);
        }
        Some((Announce::Alert, first))
    }

    /// The last messages, with the next one of those that wait: each an element of its own that
    /// shows nothing and takes no room. Asks `window` for another frame while more wait.
    ///
    /// Draw it in every frame and in one place: an element that goes and comes back is said
    /// again.
    #[must_use = "the messages are said by the elements it returns"]
    pub fn element(&mut self, window: &Window) -> impl IntoElement + use<> {
        if let Some((how, words)) = self.next() {
            self.count += 1;
            let id = format!("{}-{}", self.id, self.count).into();
            self.said.push_back(Said { id, how, words });
            if self.said.len() > KEPT {
                self.said.pop_front();
            }
        }
        if !(self.alerts.is_empty() && self.others.is_empty()) {
            window.request_animation_frame();
        }
        let element = |said: &Said| {
            let place = div().automation_id(said.id.clone());
            let place = place.absolute().size(px(1.0));
            said.how.say(place, said.words.clone())
        };
        let said: Vec<_> = self.said.iter().map(element).collect();
        div().absolute().size(px(1.0)).children(said)
    }
}
