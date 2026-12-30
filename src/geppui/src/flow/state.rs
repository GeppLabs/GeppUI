//! The state a program keeps for one flow: how far it is scrolled, the heights of its parts and what
//! the last frame showed.
use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use gpui::{Bounds, Pixels, Point, Size, point, px};

use super::fill::{SLACK, Start};
use super::follow::Follow;
use super::gutter::{Frame, Gutter};
use super::marks::Marks;
use super::{FlowParts, PartKey};
use crate::list::ScrollTo;
use crate::list::heights::Heights;
use crate::list::row_keys::KeyMap;
use crate::scrollbar::ScrollTarget;

/// A flow's state; keep one per flow in the owning view (clones share it). See
/// [`crate::flow`](mod@crate::flow).
#[derive(Clone, Default)]
pub struct FlowState(pub(super) Rc<RefCell<Inner>>);

pub(super) struct Inner {
    /// The parts' revision that the heights were read at; none before the first frame.
    revision: Option<u64>,
    /// The width that the heights go by, CSS pixels.
    width: f32,
    /// The height of each part: the measured one, or an estimate.
    pub heights: Heights,
    /// The heights of the parts that were built, by key, also those built at another width.
    measured: KeyMap<f32>,
    /// What a layout read that asked for the height of all the parts, until a frame takes it.
    asked: Option<Read>,
    /// CSS pixels scrolled from the top.
    pub scroll: f64,
    /// The view's height in CSS pixels and its bounds in the window, at the last frame.
    pub view: f64,
    pub bounds: Bounds<Pixels>,
    /// Window pixels per CSS pixel at the last frame.
    pub scale: f32,
    /// Where the next frame goes.
    goes: Option<Goes>,
    /// The parts that had their places in the last frame one after the other, in view and past it.
    placed: Vec<(PartKey, usize)>,
    /// The parts in view at the last frame.
    visible: Range<usize>,
    /// A part that this frame built has another height than was taken.
    pub has_learned: bool,
    pub marks: Marks,
    pub follow: Follow,
    gutter: Gutter,
}

/// What one pass over the parts of `revision`, `count` of them, gave at a width.
struct Read {
    revision: u64,
    count: usize,
    width: f32,
    heights: Heights,
    /// The measured heights of the parts that there are, when they are not those of the last frame.
    measured: Option<KeyMap<f32>>,
}

/// A place that the next frame shows.
#[derive(Clone, Copy, Debug)]
enum Goes {
    /// The start of all the parts.
    Start,
    /// Their end.
    End,
    /// The part at the index.
    To(usize, ScrollTo),
    /// The part of the key.
    Key(PartKey, ScrollTo),
}

impl Default for Inner {
    fn default() -> Self {
        Self {
            revision: None,
            width: 0.0,
            heights: Heights::exact(Vec::new()),
            measured: KeyMap::default(),
            asked: None,
            scroll: 0.0,
            view: 0.0,
            bounds: Bounds::default(),
            scale: 1.0,
            goes: None,
            placed: Vec::new(),
            visible: 0..0,
            has_learned: false,
            marks: Marks::default(),
            follow: Follow::default(),
            gutter: Gutter::default(),
        }
    }
}

impl FlowState {
    /// The state of a flow that was not drawn yet: at its start.
    pub fn new() -> Self {
        Self::default()
    }

    /// The state of a flow that was not drawn yet and begins so many CSS pixels from its start, as
    /// far as the estimates say, to restore a place that a program kept.
    pub fn scrolled(pixels: f64) -> Self {
        let own = Self::default();
        own.0.borrow_mut().scroll = pixels.max(0.0);
        own
    }

    /// The number of parts at the last frame.
    pub fn total(&self) -> usize {
        self.0.borrow().heights.count()
    }

    /// The parts the last frame showed, at least in part (indices).
    pub fn visible_range(&self) -> Range<usize> {
        self.0.borrow().visible.clone()
    }

    /// CSS pixels scrolled from the top.
    pub fn scroll_top(&self) -> f64 {
        self.0.borrow().scroll
    }

    /// The most the flow scrolls, in CSS pixels, as far as the heights of its parts are known.
    pub fn max_scroll(&self) -> f64 {
        self.0.borrow().max_scroll()
    }

    /// Whether nothing is below what the last frame showed, but for less than a pixel of the window;
    /// or whether the next one goes to the end. A flow that was not drawn yet is not there. One that
    /// is to stay at the end while parts come is asked to by [`super::Flow::follows_end`].
    pub fn is_at_end(&self) -> bool {
        let own = self.0.borrow();
        let there = || own.revision.is_some() && own.shows_its_end();
        own.goes_to_the_end().unwrap_or_else(there)
    }

    /// Whether nothing is above what the last frame showed, or the next one goes to the start. Parts
    /// that come in above what is in view leave it where it is, at the start too, so they are out of
    /// sight there. A program that stays at the start instead, so that they are seen, asks this before
    /// it draws the flow, and then calls [`FlowState::scroll_to_start`]. A person who has begun to
    /// scroll away, by however little, is not there any more.
    ///
    /// A flow that is not higher than its view is at both ends. A program that stays at either asks
    /// for one first, and that one wins: whoever goes there is not at the other. Before the first
    /// frame a flow is at the start, unless it has a place to come back to
    /// ([`FlowState::scrolled`]) or was sent to one, and at the end only when it was sent there.
    pub fn is_at_start(&self) -> bool {
        let own = self.0.borrow();
        match own.goes {
            Some(Goes::Start) => true,
            Some(_) => false,
            None => own.scroll < SLACK,
        }
    }

    /// Brings the part that has this index at the next frame into view.
    pub fn scroll_to(&self, index: usize, to: ScrollTo) {
        self.0.borrow_mut().goes = Some(Goes::To(index, to));
    }

    /// Brings the part of this key into view at the next frame. When there is none, everything stays
    /// where it is.
    pub fn scroll_to_key(&self, key: PartKey, to: ScrollTo) {
        self.0.borrow_mut().goes = Some(Goes::Key(key, to));
    }

    /// Goes to the start of the first part.
    pub fn scroll_to_start(&self) {
        self.0.borrow_mut().goes = Some(Goes::Start);
    }

    /// Goes to the end of the last part, also when it is higher than the view.
    pub fn scroll_to_end(&self) {
        self.0.borrow_mut().goes = Some(Goes::End);
    }

    /// Whether the next frame has room for the bar, in a flow that gives it some only as it needs it.
    pub(super) fn has_bar(&self) -> bool {
        self.0.borrow().gutter.is_taken()
    }

    /// The host says whether the next frame has room for the bar. What needed the room before says
    /// nothing of what the parts need after that.
    pub(super) fn forget_bar(&self) {
        self.0.borrow_mut().gutter = Gutter::default();
    }

    /// Scrolls so that `by` more window pixels are above the view, as far as is known; whether it
    /// moved. By none, as with a wheel that goes sideways, it still goes where it was to go.
    pub(super) fn scroll_by(&self, by: Pixels) -> bool {
        if by == px(0.0) {
            return false;
        }
        let mut own = self.0.borrow_mut();
        let to = own.scroll + own.css(by);
        own.go_to(to)
    }
}

impl ScrollTarget for FlowState {
    fn offset(&self) -> Point<Pixels> {
        let own = self.0.borrow();
        point(px(0.0), px(-(own.scroll as f32) * own.scale))
    }
    fn max_offset(&self) -> Point<Pixels> {
        let own = self.0.borrow();
        point(px(0.0), px(own.max_scroll() as f32 * own.scale))
    }
    fn viewport(&self) -> Bounds<Pixels> {
        self.0.borrow().bounds
    }
    fn set_offset(&self, offset: Point<Pixels>) {
        let mut own = self.0.borrow_mut();
        let to = own.css(-offset.y);
        own.go_to(to);
    }
    fn scroll_to_start(&self, _: Point<Pixels>) {
        Self::scroll_to_start(self);
    }
    fn scroll_to_end(&self, _: Point<Pixels>) {
        Self::scroll_to_end(self);
    }
}

impl Inner {
    /// A length of the window in CSS pixels.
    pub fn css(&self, length: Pixels) -> f64 {
        f64::from(f32::from(length)) / f64::from(self.scale.max(f32::EPSILON))
    }

    /// A pixel of the window, in CSS pixels.
    fn pixel(&self) -> f64 {
        1.0 / f64::from(self.scale.max(f32::EPSILON))
    }

    /// Scrolls to so much from the top, now: a place that the next frame was to go to is an older wish.
    fn go_to(&mut self, scroll: f64) -> bool {
        self.goes = None;
        let to = scroll.clamp(0.0, self.max_scroll());
        let was = std::mem::replace(&mut self.scroll, to);
        // Where the end is not built yet, the next frame says whether this is it.
        let last = self.placed.last();
        let has_end = last.is_some_and(|(_, last)| self.heights.next_high(last + 1).is_none());
        self.follow.comes = to >= was;
        self.follow.stays = to >= was && has_end && self.shows_its_end();
        to != was
    }

    /// Whether the next frame was sent to the end; none when it was sent nowhere.
    pub fn goes_to_the_end(&self) -> Option<bool> {
        self.goes.map(|goes| matches!(goes, Goes::End))
    }

    /// Whether less than a pixel of the window is below the view.
    pub fn shows_its_end(&self) -> bool {
        self.scroll + self.pixel() > self.max_scroll()
    }

    /// A button of the pointer went down, so far below the top of the view.
    pub fn press(&mut self, at: Pixels) {
        self.follow.leave();
        let at = self.heights.at(self.scroll + self.css(at));
        let pressed = self.placed.iter().find(|(_, index)| Some(*index) == at);
        self.follow.held = pressed.map(|(key, _)| *key);
    }

    /// Less than a pixel of the window is what rounding left of parts that all have room.
    pub fn max_scroll(&self) -> f64 {
        let most = self.heights.total() - self.view;
        if most < self.pixel() { 0.0 } else { most }
    }

    /// Reads all the parts, in one pass: the height of each at this width, as far as is known.
    fn read(&self, parts: &dyn FlowParts, revision: u64, count: usize, width: f32) -> Read {
        let mut measured = (!self.has(revision, count)).then(KeyMap::default);
        let heights = (0..count).map(|index| {
            let key = parts.key(index);
            // A part without a height is not built, so only a new estimate can show it again.
            let known = self.measured.get(&key).filter(|height| **height > 0.0);
            if let (Some(measured), Some(height)) = (&mut measured, known) {
                measured.insert(key, *height);
            }
            known.copied().unwrap_or_else(|| {
                let taken = parts.height(index, width);
                // One that is no height is not to hide the part: it is built, and then has its own.
                if taken.is_finite() && taken >= 0.0 {
                    taken
                } else {
                    1.0
                }
            })
        });
        Read {
            revision,
            count,
            width,
            heights: Heights::exact(heights.collect()),
            measured,
        }
    }

    /// How high all the parts are at this width, for a layout that asks before the flow has its
    /// place.
    pub fn height_at(&mut self, parts: &dyn FlowParts, width: f32) -> f64 {
        let (revision, count) = (parts.revision(), parts.count());
        if self.has(revision, count) && self.is_as_wide(self.width, width) {
            return self.heights.total();
        }
        let asked = self.asked.take();
        let asked = asked.filter(|asked| self.answers(asked, revision, count, width));
        let asked = asked.unwrap_or_else(|| self.read(parts, revision, count, width));
        self.asked.insert(asked).heights.total()
    }

    /// The heights are those of these parts.
    fn has(&self, revision: u64, count: usize) -> bool {
        self.revision == Some(revision) && self.heights.count() == count
    }

    /// A layout asks with a width that is not whole pixels of the window yet, as that of a frame is.
    fn is_as_wide(&self, one: f32, other: f32) -> bool {
        f64::from((one - other).abs()) < self.pixel()
    }

    fn answers(&self, asked: &Read, revision: u64, count: usize, width: f32) -> bool {
        (asked.revision, asked.count) == (revision, count) && self.is_as_wide(asked.width, width)
    }

    /// Takes the parts as they are now, at this width, in a view this high, and gives the part from
    /// which the view is filled; none without parts.
    pub fn begin(&mut self, parts: &dyn FlowParts, width: f32, view: f64) -> Option<Start> {
        self.view = view;
        self.has_learned = false;
        let cut = self.sync(parts, width);
        let last = self.heights.count().checked_sub(1)?;
        let from_the_view = |index| self.heights.top(index) - self.scroll;
        let to = |index: usize, to| match to {
            ScrollTo::Nearest => Start::Whole(index, from_the_view(index)),
            ScrollTo::Top => Start::Top(index, 0.0),
            ScrollTo::Center => Start::Middle(index),
        };
        let goes = self.goes.take();
        let goes = goes.or(self.follow.stays.then_some(Goes::End));
        let start = goes.and_then(|goes| match goes {
            Goes::Start => Some(Start::Top(0, 0.0)),
            Goes::End => Some(Start::Bottom(last)),
            Goes::To(index, how) => Some(to(index.min(last), how)),
            Goes::Key(key, how) => {
                let index = parts.indices_of(&[(key, 0)]).first().copied().flatten();
                index.map(|index| to(index.min(last), how))
            }
        });
        if let Some(start) = start {
            self.follow.leave();
            self.follow.stays = matches!(start, Start::Bottom(_));
            return Some(start);
        }
        // What the person sees stays, and what comes in above it goes up from there.
        let in_view = |index: &usize| {
            let top = from_the_view(*index);
            top < view - SLACK && top + self.heights.height(*index) > SLACK
        };
        let stays = self.held().filter(in_view);
        let stays = stays.or_else(|| self.placed.iter().map(|(_, index)| *index).find(in_view));
        if let Some((index, share)) = cut.filter(|(index, _)| Some(*index) == stays) {
            return Some(Start::Cut(index, share));
        }
        let first = stays.or_else(|| self.heights.at(self.scroll))?;
        Some(Start::Top(first, from_the_view(first)))
    }

    /// The part that a button is down in, while it has its place in the last frame.
    fn held(&self) -> Option<usize> {
        let held = self.follow.held?;
        let mut placed = self.placed.iter();
        placed
            .find(|(key, _)| *key == held)
            .map(|(_, index)| *index)
    }

    /// Reads the parts again when they changed or the width did, and keeps the first part in view that
    /// is still there where it was, or the one that a button is down in. At another width that one is
    /// given, with the share of it above the view, when it is cut there: its height changes, and what a
    /// person reads of it is to stay.
    fn sync(&mut self, parts: &dyn FlowParts, width: f32) -> Option<(usize, f64)> {
        let (revision, count) = (parts.revision(), parts.count());
        let same = self.has(revision, count);
        let wider = !self.is_as_wide(self.width, width);
        if same && !wider {
            return None;
        }
        self.width = width;
        let held = self.held().filter(|held| self.visible.contains(held));
        let first = held.or_else(|| self.visible.clone().next());
        let mut stays = first.map(|own| (own, own));
        if !same {
            let had = std::mem::take(&mut self.placed);
            let now = parts.indices_of(&had);
            let there = std::iter::zip(had, now).filter_map(|((key, was), now)| {
                now.filter(|now| *now < count).map(|now| (key, was, now))
            });
            let there: Vec<_> = there.collect();
            let seen = || {
                there
                    .iter()
                    .filter(|(_, was, _)| self.visible.contains(was))
            };
            let mut pressed = seen().filter(|(_, was, _)| Some(*was) == held);
            let own = pressed.next().or_else(|| seen().next());
            stays = own.map(|(_, was, now)| (*was, *now));
            self.placed = there.iter().map(|(key, _, now)| (*key, *now)).collect();
            self.placed.sort_unstable_by_key(|(_, index)| *index);
        }
        // What the layout of this frame read, when it asked.
        let asked = self.asked.take();
        let read = match asked.filter(|asked| self.answers(asked, revision, count, width)) {
            Some(asked) => asked,
            None => self.read(parts, revision, count, width),
        };
        let before = std::mem::replace(&mut self.heights, read.heights);
        if let Some(measured) = read.measured {
            self.measured = measured;
        }
        let first_time = self.revision.replace(revision).is_none();
        let (was, now) = stays.filter(|_| !first_time)?;
        let top = before.top(was) - self.scroll;
        self.scroll = self.heights.top(now) - top;
        let height = before.height(was);
        (wider && top < 0.0 && height > 0.0).then(|| (now, (-top / height).min(1.0)))
    }

    /// Part `index` was laid out this high, CSS pixels.
    pub fn measure(&mut self, index: usize, key: PartKey, height: f32) {
        self.measured.insert(key, height);
        if self.heights.set_exact(index, height) != 0.0 {
            self.has_learned = true;
            self.asked = None;
        }
    }

    /// Whether the bar is to have room after a frame in this place, which the bar's own room is a part
    /// of, and whether that takes another frame ([`Gutter::settle`]). The place may be as high as the
    /// parts, and a part in view may have been left for later (`waits`).
    pub fn settle_bar(&mut self, place: Size<Pixels>, is_by_its_parts: bool, waits: bool) -> bool {
        let frame = Frame {
            place,
            is_by_its_parts,
            scale: self.scale,
            revision: self.revision.unwrap_or_default(),
            total: self.heights.total(),
            waits,
        };
        let scrolls = self.max_scroll() > 0.0;
        self.gutter.settle(frame, scrolls)
    }

    /// The frame has these parts in their places, one after the other, the first of them with its top
    /// at `top` in the view.
    pub fn end(&mut self, placed: Vec<(PartKey, usize)>, top: f64) {
        let first = placed.first().map_or(0, |(_, index)| *index);
        self.scroll = self.heights.top(first) - top;
        let seen = placed.iter().map(|(_, index)| *index).filter(|index| {
            let top = self.heights.top(*index) - self.scroll;
            top < self.view - SLACK && top + self.heights.height(*index) > SLACK
        });
        let (mut from, mut end) = (first, first);
        for index in seen {
            if from == end {
                from = index;
            }
            end = index + 1;
        }
        self.visible = from..end;
        self.placed = placed;
        let shows_it = self.shows_its_end();
        self.follow.stays |= std::mem::take(&mut self.follow.comes) && shows_it;
    }

    /// Whether this frame shows the end, of which the program says `news`.
    pub fn sees_the_end(&mut self, news: u64) -> bool {
        let shows_it = self.shows_its_end();
        if shows_it || self.follow.seen.is_none() {
            self.follow.seen = Some(news);
        }
        shows_it
    }
}
