//! How far a code is scrolled to the side. All its parts have one place in common, and one bar.
use std::cell::Cell;

use gpui::{Bounds, Pixels, Point, point, px};

use crate::scrollbar::ScrollTarget;

/// How far a code is scrolled, and how far it can be.
#[derive(Default)]
pub(super) struct Sideways {
    /// The width that is out of view at the left.
    at: Cell<Pixels>,
    /// The width of its longest line, as far as is known.
    width: Cell<Pixels>,
    /// The size of its letters, which the width goes by; none when the next part that shows is to say
    /// the width again.
    size: Cell<Option<Pixels>>,
    /// Where its lines show.
    room: Cell<Bounds<Pixels>>,
}

impl Sideways {
    /// The width that is out of view at the left.
    pub(super) fn at(&self) -> Pixels {
        self.at.get()
    }

    /// The most that can be out of view at the left.
    fn most(&self) -> Pixels {
        (self.width.get() - self.room.get().size.width).max(px(0.0))
    }

    /// Whether a line of it is wider than its place, as far as is known.
    pub(super) fn overflows(&self) -> bool {
        self.most() > px(0.5)
    }

    /// Its lines are others: how wide it is goes by those that show next.
    pub(super) fn changes(&self) {
        self.size.set(None);
    }

    /// A part of it shows in `room`, in letters of `size`, with lines up to `width` wide.
    pub(super) fn shows(&self, room: Bounds<Pixels>, size: Pixels, width: Pixels) {
        let is_known = self.size.replace(Some(size)) == Some(size);
        let known = if is_known { self.width.get() } else { px(0.0) };
        self.width.set(known.max(width));
        self.room.set(room);
        self.at.set(self.at.get().min(self.most()));
    }

    /// Goes `by` to the right, and says whether it moved.
    pub(super) fn go(&self, by: Pixels) -> bool {
        let to = (self.at.get() + by).clamp(px(0.0), self.most());
        self.at.replace(to) != to
    }
}

impl ScrollTarget for Sideways {
    fn offset(&self) -> Point<Pixels> {
        point(-self.at.get(), px(0.0))
    }
    fn max_offset(&self) -> Point<Pixels> {
        point(self.most(), px(0.0))
    }
    fn viewport(&self) -> Bounds<Pixels> {
        self.room.get()
    }
    fn set_offset(&self, offset: Point<Pixels>) {
        self.go(-offset.x - self.at.get());
    }
}
