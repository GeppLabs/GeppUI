//! Which parts fill a view, and where they stand: one part stays where it is, and the others are
//! put below and above it by their real heights until the view is full.
//!
//! A height is known only once its part is built, and to build one costs. So each is built when its
//! place is reached, and none past the edges of the view. One that is known to have no height is
//! passed over, with all the others beside it that have none.
use std::ops::Range;

/// What rounding may leave between two edges that are one, CSS pixels.
pub(super) const SLACK: f64 = 0.01;

/// The parts that a view is filled with. Lengths are CSS pixels.
pub(super) trait Column {
    /// Builds a part to fill the view with, and gives its height.
    fn build(&mut self, index: usize) -> f64;
    /// Builds a part past an edge of the view, and gives its height; none when it is left for later.
    fn build_past(&mut self, index: usize) -> Option<f64>;
    /// The first part from `from` on that has a height, as far as is known.
    fn below(&self, from: usize) -> Option<usize>;
    /// The last part before `end` that has one.
    fn above(&self, end: usize) -> Option<usize>;
}

/// The most parts that a frame builds for this much room. Parts of a pixel or more never come to it:
/// two may be cut at the edges, and one may turn out to be wholly above.
fn most_for(room: f64) -> usize {
    // There is no end to the room of who wants all the parts.
    (room.max(0.0).ceil() as usize).saturating_add(2)
}

/// The part from which a view is filled, by its index, and its place. Lengths are CSS pixels from
/// the top of the view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Start {
    /// Its top is here. When it is not as high as was taken, and all above the view by that, its bottom
    /// is at the top of the view.
    Top(usize, f64),
    /// This share of it is above the view.
    Cut(usize, f64),
    /// Its top is here, or as near as shows all of it. One that is higher than the view shows its
    /// beginning.
    Whole(usize, f64),
    /// It is in the middle of the view.
    Middle(usize),
    /// Its bottom is that of the view.
    Bottom(usize),
}

impl Start {
    /// The part, and where its top is in a view this high when it is `height` high.
    fn place(self, view: f64, height: impl FnOnce(usize) -> f64) -> (usize, f64, f64) {
        match self {
            Self::Top(at, top) => {
                let height = height(at);
                (at, top.max(-height), height)
            }
            Self::Cut(at, share) => {
                let height = height(at);
                (at, -share * height, height)
            }
            Self::Whole(at, top) => {
                let height = height(at);
                (at, top.min(view - height).max(0.0), height)
            }
            Self::Middle(at) => {
                let height = height(at);
                (at, ((view - height) / 2.0).max(0.0), height)
            }
            Self::Bottom(at) => {
                let height = height(at);
                (at, view - height, height)
            }
        }
    }
}

/// The parts that fill a view, one below the other.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Filled {
    /// From the first one to the last one. Those among them that have no height may not be built.
    pub parts: Range<usize>,
    /// Where the first one's top is and the last one's bottom, CSS pixels from the top of the view.
    pub top: f64,
    pub bottom: f64,
    /// There is no room left that parts could fill. Otherwise the frame had built as many as it may.
    pub whole: bool,
}

/// Fills a `view` this high from `start`, down first and then up. At an end of the parts what is in
/// view moves along, so that no room is left while there are parts to fill it. Each part is built
/// once.
pub(super) fn fill(column: &mut dyn Column, view: f64, start: Start) -> Filled {
    let (at, top, own) = start.place(view, |index| column.build(index));
    let mut filled = Filled {
        parts: at..at + 1,
        top,
        bottom: top + own,
        whole: true,
    };
    let mut left = most_for(view);
    loop {
        let (above, below) = (
            column.above(filled.parts.start),
            column.below(filled.parts.end),
        );
        let has_room = filled.bottom < view - SLACK;
        let down = below.filter(|_| has_room);
        let up = above.filter(|_| down.is_none() && filled.top > SLACK);
        if left == 0 && down.or(up).is_some() {
            filled.whole = false;
            return filled;
        }
        if let Some(next) = down {
            left -= 1;
            filled.bottom += column.build(next);
            filled.parts.end = next + 1;
        } else if let Some(next) = up {
            left -= 1;
            filled.top -= column.build(next);
            filled.parts.start = next;
        } else if above.is_none() && filled.top > 0.0 {
            // Nothing is above: what is there moves up to the start.
            filled.bottom -= filled.top;
            filled.top = 0.0;
        } else if below.is_none() && has_room && (above.is_some() || filled.top < 0.0) {
            // Nothing is below: it moves down to the end, but never below the start.
            let room = view - filled.bottom;
            let by = match above {
                Some(_) => room,
                None => room.min(-filled.top),
            };
            (filled.top, filled.bottom) = (filled.top + by, filled.bottom + by);
        } else {
            return filled;
        }
    }
}

/// Builds on from what fills a `view` this high until so much `past` each of its edges is there, or a
/// part is left for later.
pub(super) fn go_past(column: &mut dyn Column, filled: &mut Filled, view: f64, past: f64) {
    for _ in 0..most_for(past) {
        let next = column.below(filled.parts.end);
        let next = next.filter(|_| filled.bottom < view + past - SLACK);
        let Some((next, height)) = next.and_then(|next| Some((next, column.build_past(next)?)))
        else {
            break;
        };
        filled.bottom += height;
        filled.parts.end = next + 1;
    }
    for _ in 0..most_for(past) {
        let next = column.above(filled.parts.start);
        let next = next.filter(|_| filled.top > SLACK - past);
        let Some((next, height)) = next.and_then(|next| Some((next, column.build_past(next)?)))
        else {
            break;
        };
        filled.top -= height;
        filled.parts.start = next;
    }
}
