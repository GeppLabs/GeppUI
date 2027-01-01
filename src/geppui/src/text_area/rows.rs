//! Where the lines begin that a text is drawn in, and which of them an edit changes.
//!
//! A line depends on where it begins and on what follows ([`super::cut`]). So after an edit the text is cut
//! again from the line before it, which can take a word from it now, to the first line that begins where one
//! did: from there on all are what they were.
use std::ops::Range;

use crate::editor::buffer::TextBuffer;

/// Tells where the lines begin that come after the first one of a part of the text, which ends with a
/// paragraph, as long as it is told to go on.
type Cut<'a> = dyn FnMut(&str, Range<usize>, &mut dyn FnMut(usize) -> bool) + 'a;

/// The lines of a text, for one width.
pub(super) struct Rows {
    /// The first byte of each. The first line begins at 0.
    starts: Vec<usize>,
    /// The part of the text whose lines are not known, if any.
    stale: Option<Range<usize>>,
}

impl Default for Rows {
    fn default() -> Self {
        Self {
            starts: vec![0],
            stale: Some(0..usize::MAX),
        }
    }
}

impl Rows {
    /// `range` was replaced by `inserted` bytes.
    pub(super) fn edited(&mut self, range: &Range<usize>, inserted: usize) {
        let end = range.start + inserted;
        let moved = |at: usize| at.saturating_sub(range.end).saturating_add(end);
        self.starts
            .retain(|start| *start <= range.start || *start > range.end);
        let after = self.starts.partition_point(|start| *start <= range.start);
        for start in &mut self.starts[after..] {
            *start = moved(*start);
        }
        self.stale = Some(match self.stale.take() {
            Some(stale) => stale.start.min(range.start)..moved(stale.end.max(range.end)),
            None => range.start..end,
        });
    }

    /// Whether all lines are known.
    pub(super) fn is_cut(&self) -> bool {
        self.stale.is_none()
    }

    /// Finds the lines that are not known.
    pub(super) fn cut(&mut self, text: &TextBuffer, cut: &mut Cut) {
        let Some(stale) = self.stale.take() else {
            return;
        };
        let changed = self.of(stale.start);
        let first = if self.goes_on(changed, text) {
            changed - 1
        } else {
            changed
        };
        let old = &self.starts;
        let (mut from, mut same, mut new) = (old[first], first + 1, Vec::new());
        // Whether to go on after the line that begins at `at`.
        let mut next = |at: usize| {
            while old.get(same).is_some_and(|start| *start < at) {
                same += 1;
            }
            // One that begins where the edit ends has lost its beginning, or got another one.
            let is_same = at > stale.end && old.get(same) == Some(&at);
            if !is_same {
                new.push(at);
            }
            !is_same
        };
        let mut goes_on = true;
        for line in text.line_of(from)..text.line_count() {
            let begins = text.line_start(line);
            if begins > from {
                goes_on = next(begins);
                from = begins;
            }
            if goes_on {
                cut(text.text(), from..text.line_end(line), &mut |at| {
                    goes_on = next(at);
                    goes_on
                });
            }
            if !goes_on {
                break;
            }
        }
        if goes_on {
            same = old.len();
        }
        self.starts.splice(first + 1..same, new);
    }

    pub(super) fn count(&self) -> usize {
        self.starts.len()
    }

    /// The line that has the character at `at`; the last one at the end of the text.
    pub(super) fn of(&self, at: usize) -> usize {
        self.starts.partition_point(|start| *start <= at) - 1
    }

    /// The text of line `row`, without its line break.
    pub(super) fn range(&self, row: usize, text: &TextBuffer) -> Range<usize> {
        let start = self.starts[row.min(self.starts.len() - 1)];
        match self.starts.get(row + 1) {
            Some(next) if self.goes_on(row + 1, text) => start..*next,
            Some(next) => start..next - 1,
            None => start..text.len(),
        }
    }

    /// Whether line `row` goes on with the paragraph of the one before it.
    pub(super) fn goes_on(&self, row: usize, text: &TextBuffer) -> bool {
        let start = self.starts.get(row).copied().unwrap_or(0);
        start > 0 && text.text().as_bytes().get(start - 1) != Some(&b'\n')
    }
}
