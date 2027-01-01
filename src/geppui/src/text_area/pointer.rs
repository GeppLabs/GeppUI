//! What the pointer selects, from a press to the release: letters, words or paragraphs. Where it goes past
//! the lines in view, the text scrolls.
use std::ops::Range;

use gpui::{Context, MouseDownEvent, MouseMoveEvent, Pixels, Point, Window, point, px};

use super::TextArea;
use crate::appearance;

/// What the pointer is selecting.
pub(super) struct Selecting {
    by: By,
    /// What the press took.
    origin: Range<usize>,
    pointer: Point<Pixels>,
    /// When the text was scrolled last, with the pointer past the lines in view: ms of the motion clock.
    last: Option<f64>,
}

#[derive(Clone, Copy, PartialEq)]
enum By {
    Letter,
    Word,
    Paragraph,
}

/// With the pointer a line or more away, the text goes by a line in so many ms; nearer, slower.
const ROW_MS: f32 = 40.0;

/// The longest time that one step of it is for: the first one after a stop is no jump.
const STEP_MS: f64 = 50.0;

impl TextArea {
    pub(super) fn on_mouse_down(
        &mut self,
        e: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus, cx);
        self.end_composition(cx);
        let Some(place) = self.nearest(e.position, window, cx) else {
            return;
        };
        let by = match e.click_count {
            0 | 1 => By::Letter,
            2 => By::Word,
            _ => By::Paragraph,
        };
        let origin = match by {
            By::Letter if e.modifiers.shift => {
                let anchor = self.state.selection().anchor;
                anchor..anchor
            }
            _ => self.unit(by, place.0),
        };
        self.selecting = Some(Selecting {
            by,
            origin,
            pointer: e.position,
            last: None,
        });
        self.select_to(place, cx);
        // Also when the caret stays, it is shown now.
        self.blink.restart(cx);
        cx.notify();
    }

    /// The word or the paragraph at `at`, or no letter.
    fn unit(&self, by: By, at: usize) -> Range<usize> {
        let text = &self.state.doc;
        match by {
            By::Letter => at..at,
            By::Word => text.word_at(at).unwrap_or_else(|| text.word_range(at)),
            By::Paragraph => text.line_range(text.buffer().line_of(at)),
        }
    }

    /// The selection goes from what the press took to the place `at`, and is drawn there at the end of its
    /// line when `upstream`.
    fn select_to(&mut self, (at, upstream): (usize, bool), cx: &mut Context<Self>) {
        let Some(Selecting { by, origin, .. }) = &self.selecting else {
            return;
        };
        let unit = self.unit(*by, at);
        let (anchor, head) = if unit.start < origin.start {
            (origin.end, unit.start)
        } else {
            (origin.start, unit.end)
        };
        let is_new = self.state.set_selection(anchor, head);
        if is_new || self.upstream != upstream {
            self.moved(cx);
            self.upstream = upstream && head == at;
        }
    }

    /// The pointer moved, anywhere, while it selects.
    pub(super) fn dragged(
        &mut self,
        e: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(selecting) = &mut self.selecting else {
            return;
        };
        if !e.dragging() {
            // The button went up where nobody heard it.
            self.selecting = None;
            return;
        }
        selecting.pointer = e.position;
        self.follow(window, cx);
        if self.scrolls_on() {
            cx.notify();
        } else if let Some(selecting) = &mut self.selecting {
            selecting.last = None;
        }
    }

    /// Selects to where the pointer is.
    fn follow(&mut self, window: &Window, cx: &mut Context<Self>) {
        let pointer = self.selecting.as_ref().map(|selecting| selecting.pointer);
        if let Some(place) = pointer.and_then(|pointer| self.nearest(pointer, window, cx)) {
            self.select_to(place, cx);
        }
    }

    /// How far below the lines in view the pointer is while it selects, or above them (less than zero).
    fn past(&self) -> Pixels {
        let Some(Selecting { pointer, .. }) = &self.selecting else {
            return px(0.0);
        };
        let view = self.scroll.bounds();
        (pointer.y - view.bottom()).max(px(0.0)) + (pointer.y - view.top()).min(px(0.0))
    }

    /// Whether there is more text where the pointer is, past the lines in view.
    pub(super) fn scrolls_on(&self) -> bool {
        let (past, y) = (self.past(), self.scroll.offset().y);
        (past < px(0.0) && y < px(0.0)) || (past > px(0.0) && y > -self.scroll.max_offset().y)
    }

    /// Scrolls by what the time since the last frame gives, and selects to where the pointer is then.
    pub(super) fn scroll_on(&mut self, window: &Window, cx: &mut Context<Self>) {
        if !self.scrolls_on() {
            return;
        }
        let (now, row) = (appearance(cx).clock.now(), self.row_height(window, cx));
        let past = self.past().min(row).max(-row);
        let Some(selecting) = &mut self.selecting else {
            return;
        };
        let last = selecting.last.replace(now).unwrap_or(now);
        let passed = (now - last).clamp(0.0, STEP_MS) as f32;
        let (offset, most) = (self.scroll.offset(), self.scroll.max_offset().y);
        let y = offset.y - past * (passed / ROW_MS);
        self.scroll
            .set_offset(point(offset.x, y.max(-most).min(px(0.0))));
        self.follow(window, cx);
        cx.notify();
    }
}
