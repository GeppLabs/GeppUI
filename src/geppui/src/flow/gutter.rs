//! The room of a flow's bar, when the flow gives it some only as it needs it.
//!
//! The room takes from the width of the parts, and at another width they have other heights: parts
//! that are too high for the view without the bar may fit in it beside one. So a flow that took the
//! room does not give it back because the parts fit, but only when something changed by which they
//! may fit without it too: they are lower than they were beside the bar, or their place is another.
use gpui::{Pixels, Size};

/// Whether a flow has the room.
#[derive(Default)]
pub(super) struct Gutter {
    /// The frame that took it, and why.
    taken: Option<(Frame, Need)>,
    /// The parts' revision when it was given back last.
    given_back: Option<u64>,
}

/// What a frame has, for the room of the bar.
#[derive(Clone, Copy, Debug)]
pub(super) struct Frame {
    /// The place of the parts and the bar.
    pub place: Size<Pixels>,
    /// The place is as high as the parts, so its height says only that there is so much room.
    pub is_by_its_parts: bool,
    /// Window pixels per CSS pixel.
    pub scale: f32,
    /// The parts' revision.
    pub revision: u64,
    /// How high they are, CSS pixels.
    pub total: f64,
    /// Some of those in view were left for later: they are as high as they are taken to be.
    pub waits: bool,
}

/// Why a flow has the room.
#[derive(Clone, Copy, Debug)]
enum Need {
    /// The parts do not fit, by what some of them are taken to be.
    Taken,
    /// They do not fit without the bar. How high they are beside it, the next frame has.
    Seen,
    /// The same, and beside it they are this high, CSS pixels.
    Beside(f64),
}

impl Gutter {
    /// The next frame has the room.
    pub fn is_taken(&self) -> bool {
        self.taken.is_some()
    }

    /// Takes the room when the parts of the frame have to scroll, or gives it back; whether the next
    /// frame is to be another one for that.
    pub fn settle(&mut self, next: Frame, scrolls: bool) -> bool {
        let had_it = self.is_taken();
        let there = self.taken.filter(|(had, _)| had.has_the_room_of(&next));
        let stays = there.and_then(|(had, need)| Some((had, need.after(&next)?)));
        // What is left for later may have another height at each width, so that the room comes by an
        // estimate and goes by a height. It comes back by a height, which it then stays with.
        let was_wrong = next.waits && !had_it && self.given_back == Some(next.revision);
        self.taken = stays.or_else(|| {
            let need = match next.waits {
                true => Need::Taken,
                false if had_it => Need::Beside(next.total),
                false => Need::Seen,
            };
            (scrolls && !was_wrong).then_some((next, need))
        });
        if had_it && !self.is_taken() {
            self.given_back = Some(next.revision);
        }
        had_it != self.is_taken()
    }
}

impl Need {
    /// What says that the parts need the bar still, in the same room as before; none when they may
    /// fit without it.
    fn after(self, next: &Frame) -> Option<Self> {
        let pixel = 1.0 / f64::from(next.scale.max(f32::EPSILON));
        match self {
            _ if next.waits => Some(self),
            Self::Taken => None,
            Self::Seen => Some(Self::Beside(next.total)),
            Self::Beside(total) => (next.total + pixel > total).then_some(self),
        }
    }
}

impl Frame {
    /// The next frame has no more room than this one, and no less, as far as its place tells.
    fn has_the_room_of(&self, next: &Self) -> bool {
        let is_same = |a: Pixels, b: Pixels| (f32::from(a) - f32::from(b)).abs() < 1.0;
        let (had, has) = (self.place, next.place);
        self.scale == next.scale
            && is_same(had.width, has.width)
            && (is_same(had.height, has.height) || next.is_by_its_parts && has.height < had.height)
    }
}
