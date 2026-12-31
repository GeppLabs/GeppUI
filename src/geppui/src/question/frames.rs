//! Which drawings of a question the person gets to see, and which of them offered the answer.
//!
//! The framework draws a window that has something new as soon as a key comes to it, and shows that
//! drawing to nobody: another one can take its place before the screen asks for one. When the screen
//! does ask, the framework first does what was asked for the next frame, then draws, and shows that.
//! So a drawing counts when it was asked for there, and no other does.
use gpui::{Context, Window};

use super::asked::Asked;

#[derive(Default)]
pub(super) struct Frames {
    /// The next frame is waited for, and is to be drawn.
    is_awaited: bool,
    draws: bool,
    /// The next drawing is shown, and the last one was.
    comes: bool,
    is_shown: bool,
    /// The last drawing that was shown had the answer as one that can be given.
    offers: bool,
    /// So had the one before a frame that came since. What the person did before they saw it may wait
    /// in the window until then: it is heard before the next frame.
    offered: bool,
}

impl Frames {
    /// The question is drawn. Says whether that is shown.
    pub(super) fn is_drawn(&mut self) -> bool {
        self.is_shown = std::mem::take(&mut self.comes);
        self.is_shown
    }

    /// The question is left out of a drawing, for another one that shows.
    pub(super) fn is_left_out(&mut self) {
        self.comes = false;
    }

    /// Whether the drawing that goes on, or was the last one, is shown.
    pub(super) fn is_shown(&self) -> bool {
        self.is_shown
    }

    /// Whether the person has the answer before them as one that can be given.
    pub(super) fn offered(&self) -> bool {
        self.offered
    }

    /// Whether the last drawing that was shown had it so.
    pub(super) fn offers(&self) -> bool {
        self.offers
    }

    /// The drawing that goes on is shown, and has the answer as one that can be given.
    pub(super) fn offer(&mut self, window: &Window, cx: &Context<Asked>) {
        if !std::mem::replace(&mut self.offers, true) {
            self.wait_for_the_next(window, cx);
        }
    }

    /// The answer cannot be given any more, whatever was shown.
    pub(super) fn take_back(&mut self) {
        (self.offers, self.offered) = (false, false);
    }

    /// Asks for a drawing that is shown, one for however many ask.
    pub(super) fn ask(&mut self, window: &Window, cx: &Context<Asked>) {
        self.draws = true;
        self.wait_for_the_next(window, cx);
    }

    fn wait_for_the_next(&mut self, window: &Window, cx: &Context<Asked>) {
        if std::mem::replace(&mut self.is_awaited, true) {
            return;
        }
        let own = cx.weak_entity();
        window.on_next_frame(move |_, cx| {
            let _ = own.update(cx, |asked, cx| {
                // The view with the question is drawn again, and what is behind it only if it is new.
                if asked.frames.begins() {
                    cx.notify();
                }
            });
        });
    }

    /// The screen asks for a frame. Says whether the question is to be drawn in it.
    fn begins(&mut self) -> bool {
        self.is_awaited = false;
        self.offered = self.offers;
        self.comes = std::mem::take(&mut self.draws);
        self.comes
    }
}

#[cfg(test)]
mod tests;
