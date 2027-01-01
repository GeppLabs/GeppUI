//! What the platform's text input asks of the area and does to it. It counts in UTF-16 units.
use std::ops::Range;

use gpui::{
    Bounds, Context, EntityInputHandler, Pixels, Point, UTF16Selection, Window, point, size,
};

use super::TextArea;
use crate::editor::buffer::normalize;
use crate::text_field::units_within;

impl TextArea {
    /// The bytes of a range that the platform gives.
    fn held(&self, units: &Range<usize>) -> Range<usize> {
        let text = self.state.buffer();
        let (start, end) = (text.from_utf16(units.start), text.from_utf16(units.end));
        start.min(end)..end.max(start)
    }

    fn units(&self, held: &Range<usize>) -> Range<usize> {
        let text = self.state.buffer();
        text.to_utf16(held.start)..text.to_utf16(held.end)
    }

    /// What an input goes in the place of: the range that it says, the word that is being composed, or what
    /// is selected. Before an input somewhere else the word ends, as far as there is room for it.
    fn target(&mut self, units: Option<Range<usize>>, cx: &mut Context<Self>) -> Range<usize> {
        let said = units.map(|units| self.held(&units));
        let Some(word) = self.state.marked() else {
            return said.unwrap_or_else(|| self.state.selection().range());
        };
        let Some(said) = said else {
            return word;
        };
        if word.start <= said.start && said.end <= word.end {
            return said;
        }
        let before = self.text().len();
        self.end_composition(cx);
        // What comes after the word is nearer now by what the word lost at its end.
        let less = before - self.text().len();
        let place = |at: usize| at.min(word.end - less).max(at.saturating_sub(less));
        place(said.start)..place(said.end)
    }

    /// What an input of `text` writes, in the place of what, and where `text` begins in it. One within the word
    /// that is being composed writes all of the word again, so that it ends in its room as a whole.
    fn written(
        &mut self,
        units: Option<Range<usize>>,
        text: &str,
        cx: &mut Context<Self>,
    ) -> (Range<usize>, String, usize) {
        let (place, text) = (self.target(units, cx), normalize(text));
        let Some(word) = self.state.marked() else {
            return (place, text.into_owned(), 0);
        };
        let held = self.state.buffer();
        let before = held.slice(word.start..place.start);
        let whole = [before, &text, held.slice(place.end..word.end)].concat();
        let begins = before.len();
        (word, whole, begins)
    }
}

impl EntityInputHandler for TextArea {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.held(&range);
        adjusted.replace(self.units(&range));
        Some(self.state.buffer().slice(range).to_owned())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let selection = self.state.selection();
        Some(UTF16Selection {
            range: self.units(&selection.range()),
            reversed: selection.reversed(),
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.state.marked().map(|marked| self.units(&marked))
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.end_composition(cx);
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (range, text, _) = self.written(range, text, cx);
        self.write(range, &text, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (range, whole, begins) = self.written(range, text, cx);
        let own = &whole[begins..begins + normalize(text).len()];
        let place = |units: usize| begins + units_within(own, units);
        let selected = match selected {
            Some(units) => place(units.start)..place(units.end.max(units.start)),
            None => place(usize::MAX)..place(usize::MAX),
        };
        // What is being composed is cut to the room that there is when it ends.
        let change = self.state.compose(Some(range), &whole, Some(selected));
        self.edited(change, cx);
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        if !self.is_fit(window, cx) {
            return None;
        }
        let range = self.held(&range);
        let row = self.row_of(range.start);
        // Of a range of several lines, what the first one has.
        let end = range.end.min(self.row_end(row).0.max(range.start));
        let (from, to) = (
            self.x_in(row, range.start, window),
            self.x_in(row, end, window),
        );
        let height = self.row_height(window, cx);
        let place = point(from.min(to), height * row as f32);
        let size = size((to - from).abs(), height);
        Some(Bounds::new(bounds.origin + place, size))
    }

    fn character_index_for_point(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<usize> {
        let (at, _) = self.nearest(position, window, cx)?;
        Some(self.state.buffer().to_utf16(at))
    }
}
