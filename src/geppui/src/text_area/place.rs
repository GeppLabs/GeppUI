//! Where the characters of the text are drawn, and which one is at a place: a line and how far it is from
//! its left.
use std::ops::Range;

use gpui::{App, Pixels, Point, SharedString, TextRun, Window, black, px};

use super::shown::Shown;
use super::{Fit, TextArea};
use crate::placed_line::PlacedLine;
use crate::{field_look, metrics, signs};

/// A line as it is drawn.
pub(super) struct Row {
    /// Its part of the text.
    pub(super) range: Range<usize>,
    shown: Shown,
    pub(super) line: PlacedLine,
}

impl Row {
    #[cfg(test)]
    pub(super) fn of(range: Range<usize>, shown: Shown, line: PlacedLine) -> Self {
        Self { range, shown, line }
    }

    /// What is drawn of `part` of the text, where the line has some of it.
    fn shown(&self, part: &Range<usize>) -> Range<usize> {
        let place = |at: usize| {
            let at = at.clamp(self.range.start, self.range.end);
            self.shown.to_shown(at - self.range.start)
        };
        place(part.start)..place(part.end)
    }

    /// Where the caret before the character at `at` stands.
    pub(super) fn x(&self, at: usize) -> Pixels {
        self.line.x_for_index(self.shown(&(at..at)).start)
    }

    /// Tells `found` where what the line has of `part` stands.
    pub(super) fn each_place(&self, part: &Range<usize>, found: impl FnMut(Range<Pixels>)) {
        let part = self.shown(part);
        if !part.is_empty() {
            self.line.each_place(part, found);
        }
    }
}

/// The nearer side of the sign that `at` of `line` is in; `at` itself between two.
fn beside_sign(line: &str, at: usize) -> usize {
    let start = signs::before(line, at);
    if signs::after(line, start) > at {
        start
    } else {
        at
    }
}

impl TextArea {
    /// How high a line is.
    pub(super) fn row_height(&self, window: &Window, cx: &App) -> Pixels {
        metrics(window, cx).px(self.line_height).max(px(1.0))
    }

    /// Cuts again the lines that the last keys changed. False before the area was drawn: then none is
    /// known.
    pub(super) fn is_fit(&mut self, window: &Window, cx: &App) -> bool {
        let width = self.fit.as_ref().map(|fit| fit.width);
        if let Some(width) = width {
            self.fit(width, window, cx);
        }
        width.is_some()
    }

    /// Line `row` as it is drawn, in the looks that `looks` gives for its text, which is told where a part
    /// of the whole text is in it.
    pub(super) fn row(
        &self,
        row: usize,
        fit: &Fit,
        window: &Window,
        looks: impl FnOnce(usize, &dyn Fn(&Range<usize>) -> Range<usize>) -> Vec<TextRun>,
    ) -> Row {
        let range = self.rows.range(row, self.state.buffer());
        let mut row = Row {
            shown: Shown::of(self.text(), range.clone()),
            range,
            line: PlacedLine::default(),
        };
        let text = SharedString::from(std::mem::take(&mut row.shown.text));
        let runs = looks(text.len(), &|part| row.shown(part));
        let line = window.text_system().shape_line(text, fit.size, &runs, None);
        row.line = PlacedLine::new(line, &runs);
        row
    }

    /// Line `row` for the places in it alone.
    fn plain_row(&self, row: usize, window: &Window) -> Option<Row> {
        let fit = self.fit.as_ref()?;
        let colors = (black(), black());
        let row = self.row(row, fit, window, |len, _| {
            field_look::runs(len, &fit.font, colors, None, None)
        });
        Some(row)
    }

    /// The line that the caret before `at` is drawn in.
    pub(super) fn row_of(&self, at: usize) -> usize {
        let row = self.rows.of(at);
        let is_before = self.upstream
            && at == self.state.selection().head
            && self.rows.range(row, self.state.buffer()).start == at
            && self.rows.goes_on(row, self.state.buffer());
        if is_before { row - 1 } else { row }
    }

    /// How far from the left of line `row` the caret before `at` stands.
    pub(super) fn x_in(&self, row: usize, at: usize, window: &Window) -> Pixels {
        self.plain_row(row, window).map_or(px(0.0), |row| row.x(at))
    }

    /// The end of line `row`, and whether the next one begins there too. Before the blank that parts it
    /// from the next one, if there is one.
    pub(super) fn row_end(&self, row: usize) -> (usize, bool) {
        let text = self.state.buffer();
        let range = self.rows.range(row, text);
        let goes_on = row + 1 < self.rows.count() && self.rows.goes_on(row + 1, text);
        if goes_on && text.slice(range.clone()).ends_with(' ') {
            (range.end - 1, false)
        } else {
            (range.end, goes_on)
        }
    }

    /// The place in line `row` that is nearest to `x`, and whether it is its end where the next one begins
    /// too.
    pub(super) fn nearest_in(&self, row: usize, x: Pixels, window: &Window) -> (usize, bool) {
        let end = self.row_end(row);
        let Some(row) = self.plain_row(row, window) else {
            return end;
        };
        let held = self.state.buffer().slice(row.range.clone());
        let at = row.shown.to_held(row.line.closest_index_for_x(x));
        let at = row.range.start + beside_sign(held, at);
        if at >= end.0 { end } else { (at, false) }
    }

    /// The place in the text that is nearest to `position`, in the lines that are in view, as
    /// [`TextArea::nearest_in`] gives it.
    pub(super) fn nearest(
        &mut self,
        position: Point<Pixels>,
        window: &Window,
        cx: &App,
    ) -> Option<(usize, bool)> {
        if !self.is_fit(window, cx) {
            return None;
        }
        let view = self.scroll.bounds();
        let y = position.y.min(view.bottom() - px(1.0)).max(view.top());
        let y = y - view.top() - self.scroll.offset().y;
        let row = (y / self.row_height(window, cx)).max(0.0) as usize;
        let row = row.min(self.rows.count() - 1);
        Some(self.nearest_in(row, position.x - view.left(), window))
    }
}
