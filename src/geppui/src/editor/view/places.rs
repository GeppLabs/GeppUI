//! Between the offsets of the text and the places of a frame: what a press points at, where a caret
//! stands and where a part of the text does. A line with right-to-left words can show one part of
//! its text at more than one place ([`PlacedLine`](crate::placed_line::PlacedLine)).
use std::ops::Range;

use gpui::{Bounds, Pixels, Point, point};

use super::{CodeEditor, Frame, from_display, to_display};
use crate::editor::state::Document;
use crate::editor::words;

impl CodeEditor {
    /// The offset under a window position (clamped to the text).
    pub(super) fn offset_at(
        &self,
        doc: &Document,
        frame: &Frame,
        position: Point<Pixels>,
    ) -> usize {
        let b = doc.buffer();
        if position.y < frame.origin.y {
            return 0;
        }
        let Some(line) = frame.line_at(position.y, b.line_count()) else {
            return b.len();
        };
        let x = position.x - frame.origin.x;
        let text = b.line(line);
        let start = b.line_start(line);
        let tab = doc.indent().size;
        if let Some(row) = frame.row(line) {
            let width = row.shaped.width();
            if x >= row.x0 && (x <= row.x0 + width || row.window.end == text.len()) {
                let shown = row.shaped.closest_index_for_x(x - row.x0);
                let column = row.window.start + from_display(&row.substitutes, shown);
                return b.clip(start + column.min(text.len()));
            }
        }
        let visible = (x / frame.advance).round().max(0.0) as usize;
        start + words::column_for_visible(text, visible, tab)
    }

    /// X of `offset` from the text origin.
    pub(super) fn x_for(doc: &Document, frame: &Frame, offset: usize) -> Pixels {
        let b = doc.buffer();
        let p = b.point(offset);
        if let Some(row) = frame.row(p.line)
            && p.column >= row.window.start
            && p.column <= row.window.end
        {
            let shown = to_display(&row.substitutes, p.column - row.window.start);
            return row.x0 + row.shaped.x_for_index(shown);
        }
        let tab = doc.indent().size;
        frame.advance * words::visible_column(b.line(p.line), p.column, tab) as f32
    }

    /// X of the left end of the character at `offset`, from the text origin.
    pub(super) fn left_of(doc: &Document, frame: &Frame, offset: usize) -> Pixels {
        let p = doc.buffer().point(offset);
        match frame.row(p.line) {
            Some(row) if (row.window.start..row.window.end).contains(&p.column) => {
                let shown = to_display(&row.substitutes, p.column - row.window.start);
                row.x0 + row.shaped.left_of(shown)
            }
            _ => Self::x_for(doc, frame, offset),
        }
    }

    /// X of the right end of `line` from the text origin, whatever way its last words go.
    pub(super) fn right_of(doc: &Document, frame: &Frame, line: usize) -> Pixels {
        let b = doc.buffer();
        match frame.row(line) {
            Some(row) if row.window.end == b.line(line).len() => row.x0 + row.shaped.width(),
            _ => Self::x_for(doc, frame, b.line_end(line)),
        }
    }

    /// Tells `found` the window boxes of `range`, a part of one line, from the left to the right:
    /// one, or more beside right-to-left words. With `line_break` the break after the line is part
    /// of it too, as one advance at the line's right end.
    pub(super) fn each_box(
        doc: &Document,
        frame: &Frame,
        range: Range<usize>,
        line_break: bool,
        mut found: impl FnMut(Bounds<Pixels>),
    ) {
        let b = doc.buffer();
        let (from, to) = (b.point(range.start), b.point(range.end));
        let top = frame.top(from.line);
        let mut tell = |place: Range<Pixels>| {
            found(Bounds::from_corners(
                point(frame.origin.x + place.start, top),
                point(frame.origin.x + place.end, top + frame.line_height),
            ));
        };
        let row = frame
            .row(from.line)
            .filter(|row| from.column >= row.window.start && to.column <= row.window.end);
        // What is found waits for the next: the line break may widen the last.
        let mut last: Option<Range<Pixels>> = None;
        match row {
            Some(row) => {
                let shown = |column| to_display(&row.substitutes, column - row.window.start);
                let part = shown(from.column)..shown(to.column);
                row.shaped.each_place(part, |place| {
                    let place = row.x0 + place.start..row.x0 + place.end;
                    if let Some(earlier) = last.replace(place) {
                        tell(earlier);
                    }
                });
            }
            None => {
                let x = |offset| Self::x_for(doc, frame, offset);
                last = Some(x(range.start)..x(range.end));
            }
        }
        if line_break {
            let right = Self::right_of(doc, frame, from.line);
            match &mut last {
                Some(place) if place.end >= right => place.end = right + frame.advance,
                _ => {
                    if let Some(earlier) = last.replace(right..right + frame.advance) {
                        tell(earlier);
                    }
                }
            }
        }
        if let Some(place) = last {
            tell(place);
        }
    }
}

#[cfg(test)]
mod tests;
