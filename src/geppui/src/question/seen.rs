//! How much of something has been in view, from frame to frame.
use gpui::{Bounds, Pixels, Size, px};

#[cfg(test)]
mod tests;

/// Less than this is no part of a line: what rounding leaves.
const SLACK: Pixels = px(0.5);

/// What of something that scrolls has been in view: each part of it once, in whatever order.
#[derive(Default)]
pub(super) struct Seen {
    is_all: bool,
    /// How large it was when it was last drawn, and how high the room that it was drawn in.
    size: Option<Size<Pixels>>,
    room: Pixels,
    /// The parts that were in view, each from its top to its bottom. No two of them touch.
    parts: Vec<(Pixels, Pixels)>,
}

impl Seen {
    /// Whether all of it was in view. It stays so, also when it is out of view again.
    pub(super) fn is_all(&self) -> bool {
        self.is_all
    }

    /// Nothing of it was.
    pub(super) fn forget(&mut self) {
        *self = Self::default();
    }

    /// It is drawn at `place`, and in view where `room` is. Says whether this frame showed the last
    /// of it. One that is laid out in another way before that, or in less room, is seen from the
    /// beginning.
    pub(super) fn sees(&mut self, place: Bounds<Pixels>, room: Bounds<Pixels>) -> bool {
        if self.is_all {
            return false;
        }
        let before = self.size.replace(place.size);
        let is_other = before.is_some_and(|before| before != place.size);
        if is_other || room.size.height < self.room {
            self.parts.clear();
        }
        self.room = room.size.height;
        let from = room.top().max(place.top()) - place.top();
        let to = room.bottom().min(place.bottom()) - place.top();
        if from < to {
            self.add(from, to);
        }
        let height = place.size.height;
        let is_whole = |&(from, to): &(Pixels, Pixels)| from <= SLACK && to >= height - SLACK;
        self.is_all = height <= SLACK || self.parts.iter().any(is_whole);
        self.is_all
    }

    /// The part between `from` and `to` was in view, and is one with those that it touches.
    fn add(&mut self, mut from: Pixels, mut to: Pixels) {
        self.parts.retain(|&(top, bottom)| {
            let touches = top <= to + SLACK && from <= bottom + SLACK;
            if touches {
                (from, to) = (from.min(top), to.max(bottom));
            }
            !touches
        });
        self.parts.push((from, to));
    }
}
