//! The state a host keeps for one list: its rows' heights, the scroll position, the cursor
//! and the selection by key, and what the last frame showed.
use std::cell::RefCell;
use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;

use gpui::{Bounds, Pixels, Point, point, px};

use super::heights::Heights;
use super::{ListRows, RowHeights, RowKey, SelectionMode};
use crate::scrollbar::ScrollTarget;

/// Where [`ListState::scroll_to`] puts a row, and [`crate::FlowState::scroll_to`] a part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollTo {
    /// Only as far as needed to show all of it. Of a part that is higher than the view, a flow shows
    /// the beginning.
    Nearest,
    /// At the top of the view.
    Top,
    /// In the middle of the view.
    Center,
}

/// A list's state; keep one per list in the owning view (clones share it). See
/// [`crate::list`](mod@crate::list).
#[derive(Clone)]
pub struct ListState(pub(crate) Rc<RefCell<Inner>>);

pub(crate) struct Inner {
    pub mode: RowHeights,
    pub selection_mode: SelectionMode,
    pub heights: Heights,
    /// The provider's revision the heights and keys were read at; none before the first
    /// frame.
    pub revision: Option<u64>,
    /// CSS pixels scrolled from the top.
    pub scroll: f64,
    /// The viewport's height in CSS pixels and its bounds in the window, at the last frame.
    pub viewport: f64,
    pub bounds: Bounds<Pixels>,
    /// How much of the viewport nobody could see at the last frame, at its top and at its bottom,
    /// in CSS pixels: what is outside of something that scrolls around the list.
    pub hidden: (f64, f64),
    /// Window pixels per CSS pixel at the last frame.
    pub scale: f32,
    /// The scroll asked for, made at the next frame.
    pub pending: Option<Pending>,
    /// The top row's key and index at the last frame.
    pub anchor: Option<(RowKey, usize)>,
    /// The cursor's row: its key and index.
    pub cursor: Option<(RowKey, usize)>,
    /// The cursor's row went, and the cursor stayed at its place, on a row that nobody chose.
    pub left: bool,
    /// The row that the last first press was on, which a double click activates.
    pub pressed: Option<RowKey>,
    /// The other end of a range selection: its key and index.
    pub anchor_row: Option<(RowKey, usize)>,
    pub selected: HashSet<RowKey>,
    /// Rows on screen, and rows laid out with the overscan, at the last frame.
    pub visible: Range<usize>,
    pub rendered: Range<usize>,
    /// The keys of the rows laid out at the last frame, in the order of `rendered`.
    pub drawn: Vec<RowKey>,
    /// The rows measured at another height than the estimate ([`RowHeights::Measured`]), by
    /// key: their height and the index they had.
    pub measured: std::collections::HashMap<RowKey, (f32, usize)>,
    /// The type-ahead text and when its last character came (ms on GeppUI's clock).
    pub typed: (String, f64),
}

/// What rounding may leave of a row that sits exactly at an edge, CSS pixels.
const SLACK: f64 = 0.01;

/// A scroll to a row, asked for and not made yet.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pending {
    /// The row's key, by which it is found again when the rows change first; none for the row
    /// that has the index at the next frame.
    pub key: Option<RowKey>,
    pub index: usize,
    pub to: ScrollTo,
    /// A press asked for it: the list alone scrolls, and nothing around it moves under the pointer.
    pub by_press: bool,
    /// What scrolls around the list was asked for it before the row was built.
    pub again: bool,
}

impl Pending {
    /// To row `index` (key `key`), as short as can be.
    pub fn nearest(index: usize, key: RowKey) -> Self {
        Self {
            key: Some(key),
            index,
            to: ScrollTo::Nearest,
            by_press: false,
            again: false,
        }
    }
}

impl ListState {
    /// A list whose rows are `heights` tall, with `selection` of one row or several.
    pub fn new(heights: RowHeights, selection: SelectionMode) -> Self {
        Self(Rc::new(RefCell::new(Inner {
            mode: heights,
            selection_mode: selection,
            heights: Heights::uniform(0, 1.0),
            revision: None,
            scroll: 0.0,
            viewport: 0.0,
            bounds: Bounds::default(),
            hidden: (0.0, 0.0),
            scale: 1.0,
            pending: None,
            anchor: None,
            cursor: None,
            left: false,
            pressed: None,
            anchor_row: None,
            selected: HashSet::new(),
            visible: 0..0,
            rendered: 0..0,
            drawn: Vec::new(),
            measured: std::collections::HashMap::new(),
            typed: (String::new(), f64::NEG_INFINITY),
        })))
    }

    /// The number of rows at the last frame.
    pub fn total(&self) -> usize {
        self.0.borrow().heights.count()
    }

    /// The rows the last frame showed, at least in part (indices).
    pub fn visible_range(&self) -> Range<usize> {
        self.0.borrow().visible.clone()
    }

    /// The rows the last frame laid out: the visible ones and a few more on each side.
    pub fn rendered_range(&self) -> Range<usize> {
        self.0.borrow().rendered.clone()
    }

    /// The cursor's row (the keyboard's position): its key and index.
    pub fn cursor(&self) -> Option<(RowKey, usize)> {
        self.0.borrow().cursor
    }

    /// Whether the row of `key` is selected.
    pub fn is_selected(&self, key: RowKey) -> bool {
        self.0.borrow().selected.contains(&key)
    }

    /// The selected rows' keys, in no particular order.
    pub fn selected(&self) -> Vec<RowKey> {
        self.0.borrow().selected.iter().copied().collect()
    }

    /// CSS pixels scrolled from the top.
    pub fn scroll_top(&self) -> f64 {
        self.0.borrow().scroll
    }

    /// The most the list scrolls, in CSS pixels: its rows' height less the viewport's, as
    /// the last frame laid them out.
    pub fn max_scroll(&self) -> f64 {
        self.0.borrow().max_scroll()
    }

    /// Scrolls row `index` into view at the next frame: the row that has this index then.
    /// ([`ListState::select`] knows its row by key, and follows it when the rows change first.)
    /// What scrolls around the list brings the row into view too ([`crate::ScrollArea`]).
    pub fn scroll_to(&self, index: usize, to: ScrollTo) {
        self.0.borrow_mut().pending = Some(Pending {
            key: None,
            index,
            to,
            by_press: false,
            again: false,
        });
    }

    /// Makes row `index` (key `key`) the cursor and the only selected row, and shows it.
    pub fn select(&self, index: usize, key: RowKey) {
        let mut s = self.0.borrow_mut();
        s.place_cursor(index, key);
        s.select_only(key);
        s.show(index, key);
    }

    /// Makes row `index` (key `key`) the cursor, without a scroll and without telling the
    /// host: for rows that change without the person asking. A list of one selected row
    /// selects it; in a list of several ([`SelectionMode::Multiple`]) a range starts from it
    /// and the selected rows stay as they are.
    ///
    /// The cursor then follows its row by key, and a scroll asked for before still happens.
    /// When a node goes with the cursor on it, a tree moves the cursor to the nearest node above
    /// it that is still shown, and scrolls that one into view
    /// ([`crate::TreeState::replace_children`]). To keep the view, call this before that change,
    /// with a row that stays.
    pub fn set_cursor(&self, index: usize, key: RowKey) {
        let mut s = self.0.borrow_mut();
        s.place_cursor(index, key);
        if s.selection_mode == SelectionMode::Single {
            s.select_only(key);
        }
    }

    /// The cursor's row went from the rows of a tree, which gives its place to row `index` (key
    /// `key`). What was the old row's goes with it, the selection when there is one and a scroll
    /// not made yet, as for the rows of a list ([`Inner::follow_rows`]), which know no better
    /// place than the one it had.
    pub(crate) fn hand_cursor_to(&self, index: usize, key: RowKey) {
        let mut s = self.0.borrow_mut();
        let Some((gone, _)) = s.cursor else {
            return;
        };
        s.place_cursor(index, key);
        if !s.selected.is_empty() {
            s.select_only(key);
        }
        if s.pending.is_some_and(|scroll| scroll.key == Some(gone)) {
            s.show(index, key);
        }
    }

    /// The cursor is on a row that nobody chose, which took the place of the one it was on: a list
    /// of one selected row selects none, and the next Enter chooses that row.
    pub(crate) fn leave_cursor(&self) {
        let mut s = self.0.borrow_mut();
        s.left = true;
        if s.selection_mode == SelectionMode::Single {
            s.selected.clear();
        }
    }

    /// Clears the selection; the cursor stays.
    pub fn clear_selection(&self) {
        self.0.borrow_mut().selected.clear();
    }
}

impl Inner {
    /// Row `index` (key `key`) becomes the cursor and the range's anchor.
    fn place_cursor(&mut self, index: usize, key: RowKey) {
        self.cursor = Some((key, index));
        self.anchor_row = Some((key, index));
        self.left = false;
    }

    /// The row of `key` becomes the only selected one.
    fn select_only(&mut self, key: RowKey) {
        self.selected.clear();
        self.selected.insert(key);
    }

    /// Asks for a scroll that shows row `index` (key `key`), as short as can be.
    pub fn show(&mut self, index: usize, key: RowKey) {
        self.pending = Some(Pending::nearest(index, key));
    }

    /// Reads the provider's heights and moves the cursor, the selection and the scroll
    /// position to the rows' new places when its revision changed since the last frame. One
    /// pass over the rows for rows of known heights; for measured rows, one
    /// [`ListRows::indices_of`] with those measured at another height than the estimate;
    /// nothing per row otherwise, but one `indices_of` when the top row went. Returns the index
    /// of the row that holds the view ([`Inner::holder`]) when the rows changed.
    pub fn sync(&mut self, rows: &dyn ListRows) -> Option<usize> {
        let revision = rows.revision();
        let count = rows.count();
        if self.revision == Some(revision) && self.heights.count() == count {
            return None;
        }
        let first = self.revision.is_none();
        self.revision = Some(revision);
        let heights = self.read_heights(rows, count);
        let before = std::mem::replace(&mut self.heights, heights);
        self.follow_rows(rows, count);
        if first {
            return None;
        }
        let (was, index) = self.holder(rows)?;
        // It stays where it was on screen, a scroll since the last frame included, as far as
        // the list scrolls: `keep_cursor` reads this position.
        let moved = self.heights.top(index) - before.top(was);
        self.scroll = (self.scroll + moved).clamp(0.0, self.max_scroll());
        Some(index)
    }

    /// The heights of the provider's `count` rows.
    fn read_heights(&mut self, rows: &dyn ListRows, count: usize) -> Heights {
        match self.mode {
            RowHeights::Uniform(height) => Heights::uniform(count, height),
            RowHeights::Known => Heights::varied((0..count).map(|i| rows.height(i)).collect()),
            RowHeights::Measured(estimate) => {
                // Each row measured at another height is found again by its key; a row that
                // went is forgotten.
                let measured: Vec<_> = self.measured.drain().collect();
                let had: Vec<_> = measured
                    .iter()
                    .map(|(key, (_, was))| (*key, *was))
                    .collect();
                let mut own = Vec::with_capacity(measured.len());
                for ((key, (height, _)), index) in measured.into_iter().zip(rows.indices_of(&had)) {
                    if let Some(index) = index {
                        self.measured.insert(key, (height, index));
                        own.push((index, height));
                    }
                }
                Heights::sparse(count, estimate, own)
            }
        }
    }

    /// Moves the cursor, the range's anchor, the selection and a scroll not made yet to their
    /// rows' new places among `count`.
    fn follow_rows(&mut self, rows: &dyn ListRows, count: usize) {
        // The row of `key`, or the one now at its place when it went; none without rows.
        let now = |(key, old): (RowKey, usize)| {
            let last = count.checked_sub(1)?;
            let index = rows.index_of(key, old).unwrap_or(old.min(last));
            Some((rows.key(index), index))
        };
        let from = self.cursor;
        self.cursor = from.and_then(now);
        self.left |= from.map(|(key, _)| key) != self.cursor.map(|(key, _)| key);
        self.anchor_row = if self.anchor_row == from {
            self.cursor
        } else {
            self.anchor_row.and_then(now)
        };
        // A scroll to the cursor's row goes where the cursor went; one to another row follows
        // that row, and is forgotten with it.
        self.pending = self.pending.and_then(|scroll| {
            let index = match scroll.key {
                Some(key) if from.is_some_and(|(cursor, _)| cursor == key) => self.cursor?.1,
                Some(key) => rows.index_of(key, scroll.index)?,
                None => scroll.index,
            };
            Some(Pending { index, ..scroll })
        });
        if !self.selected.is_empty() {
            match self.selection_mode {
                // One row: the cursor's, wherever it is now, and none when it went.
                SelectionMode::Single => {
                    let chosen = self.cursor.filter(|_| !self.left);
                    self.selected.clear();
                    self.selected.extend(chosen.map(|(key, _)| key));
                }
                // Several rows: the ones still present, in one pass over the keys.
                SelectionMode::Multiple => {
                    let present: HashSet<RowKey> = (0..count).map(|i| rows.key(i)).collect();
                    self.selected.retain(|key| present.contains(key));
                }
            }
        }
    }

    /// The row that holds the view when the rows change: the top one of the last frame, or the
    /// next in view that is still there. The index it had, and its index now; none when every
    /// row in view went.
    fn holder(&self, rows: &dyn ListRows) -> Option<(usize, usize)> {
        let (key, top) = self.anchor?;
        if let Some(index) = rows.index_of(key, top) {
            return Some((top, index));
        }
        let drawn = self.drawn.iter().copied().zip(self.rendered.start..);
        let below: Vec<(RowKey, usize)> = drawn
            .filter(|(_, index)| self.visible.contains(index) && *index > top)
            .collect();
        let now = rows.indices_of(&below);
        below
            .iter()
            .zip(now)
            .find_map(|((_, was), index)| Some((*was, index?)))
    }

    /// Row `index` (key `key`) measured `height` CSS pixels tall, where a row not built yet
    /// counts `estimate`: keeps its height, unless it is the estimate within half a device
    /// pixel (so a fractional zoom's rounding counts as the estimate). Returns the change.
    pub fn measure(&mut self, index: usize, key: RowKey, height: f32, estimate: f32) -> f64 {
        let height = if (height - estimate).abs() * self.scale < 0.5 {
            self.measured.remove(&key);
            estimate
        } else {
            self.measured.insert(key, (height, index));
            height
        };
        self.heights.set(index, height)
    }

    /// The most the list scrolls, CSS pixels. Less than a pixel of the window is what rounding left
    /// of a list with room for all its rows, and no scroll.
    pub fn max_scroll(&self) -> f64 {
        let most = self.heights.total() - self.viewport;
        if most * f64::from(self.scale) < 1.0 {
            return 0.0;
        }
        most
    }

    /// After the viewport shrank from `before` CSS pixels, of which `hidden` were out of sight at
    /// its top and at its bottom: a cursor's row that was whole in view at that height (at the
    /// current position, the rows' changes since the last frame applied) asks to stay in view, as
    /// far as needed ([`ScrollTo::Nearest`]), unless another scroll is pending.
    pub fn keep_cursor(&mut self, before: f64, hidden: (f64, f64)) {
        if self.pending.is_some() {
            return;
        }
        let Some((key, index)) = self.cursor.filter(|(_, i)| *i < self.heights.count()) else {
            return;
        };
        let top = self.heights.top(index);
        let bottom = top + self.heights.height(index);
        let (above, below) = (self.scroll + hidden.0, self.scroll + before - hidden.1);
        if top >= above - SLACK && bottom <= below + SLACK {
            self.show(index, key);
        }
    }

    /// Applies a pending scroll to a row and keeps the position in range. Returns the row whose
    /// top must stay where this put it while the rows above it are measured: the row asked for,
    /// or the one after it when it is shown at the bottom; none when no scroll was asked for or
    /// the row was in view already.
    pub fn settle_scroll(&mut self) -> Option<usize> {
        let asked = self.pending.take();
        let asked = asked.filter(|scroll| scroll.index < self.heights.count());
        let placed = asked.and_then(|Pending { index, to, .. }| {
            let top = self.heights.top(index);
            let bottom = top + self.heights.height(index);
            match to {
                ScrollTo::Top => Some((top, index)),
                ScrollTo::Center => Some((top - (self.viewport - (bottom - top)) / 2.0, index)),
                ScrollTo::Nearest if top < self.scroll => Some((top, index)),
                ScrollTo::Nearest if bottom > self.scroll + self.viewport => {
                    Some((bottom - self.viewport, index + 1))
                }
                ScrollTo::Nearest => None,
            }
        });
        let position = placed.map_or(self.scroll, |(position, _)| position);
        self.scroll = position.clamp(0.0, self.max_scroll());
        placed.map(|(_, still)| still)
    }

    /// Rows per page: what is seen of the viewport in rows of the cursor's height, at least one.
    pub fn page_rows(&self) -> usize {
        let height = self
            .cursor
            .map_or(self.heights.height(0), |(_, i)| self.heights.height(i))
            .max(1.0);
        let seen = self.viewport - self.hidden.0 - self.hidden.1;
        (((seen + SLACK) / height).floor() as usize).max(1)
    }
}

/// The list as a scroll target: what its scrollbar reads and moves, unless the list is
/// locked (`true`), when the bar moves nothing.
pub(crate) struct Scroll(pub ListState, pub bool);

impl ScrollTarget for Scroll {
    fn offset(&self) -> Point<Pixels> {
        let s = self.0.0.borrow();
        point(px(0.0), px(-(s.scroll as f32) * s.scale))
    }
    fn max_offset(&self) -> Point<Pixels> {
        let s = self.0.0.borrow();
        point(px(0.0), px(s.max_scroll() as f32 * s.scale))
    }
    fn viewport(&self) -> Bounds<Pixels> {
        self.0.0.borrow().bounds
    }
    fn set_offset(&self, offset: Point<Pixels>) {
        if self.1 {
            return;
        }
        let mut s = self.0.0.borrow_mut();
        let scale = s.scale.max(f32::EPSILON);
        s.scroll = f64::from(-f32::from(offset.y) / scale);
        s.scroll = s.scroll.clamp(0.0, s.max_scroll());
    }
}
