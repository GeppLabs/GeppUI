//! What a row shows for a tab and for a character that is not drawn as it is, and where a byte of its line is
//! then.
use std::ops::Range;

use crate::editor::words;

/// A displayed substitute: a tab as spaces, a character that is not drawn as its picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Substitute {
    /// Byte in the row's window of the line.
    at: usize,
    /// Byte length in the line and in the display text.
    source: usize,
    shown: usize,
    /// Its first byte in the display text.
    begins: usize,
}

/// The display text of a window of a line, and where its substitutes are.
pub(super) fn display_text(
    line: &str,
    window: Range<usize>,
    tab: usize,
    is_prose: bool,
) -> (String, Vec<Substitute>) {
    let mut out = String::with_capacity(window.len());
    let mut substitutes = Vec::new();
    let mut visible = words::visible_column(line, window.start, tab);
    let picture = words::document_pictures(line, is_prose);
    let from = window.start;
    for (at, c) in line[window].char_indices() {
        let next = words::next_visible(c, visible, tab);
        if c == '\t' {
            let width = next - visible;
            substitutes.push(Substitute {
                at,
                source: 1,
                shown: width,
                begins: out.len(),
            });
            out.extend(std::iter::repeat_n(' ', width));
        } else if let Some(picture) = picture(from + at, c) {
            substitutes.push(Substitute {
                at,
                source: c.len_utf8(),
                shown: picture.len_utf8(),
                begins: out.len(),
            });
            out.push(picture);
        } else {
            out.push(c);
        }
        visible = next;
    }
    (out, substitutes)
}

/// The display byte of window byte `at`.
pub(super) fn to_display(substitutes: &[Substitute], at: usize) -> usize {
    let before = substitutes.partition_point(|s| s.at < at);
    let last = before.checked_sub(1).map(|last| substitutes[last]);
    last.map_or(at, |s| s.begins + s.shown + at - (s.at + s.source))
}

/// The window byte of display byte `shown`; inside a substitute, its nearer side.
pub(super) fn from_display(substitutes: &[Substitute], shown: usize) -> usize {
    let before = substitutes.partition_point(|s| s.begins < shown);
    let Some(s) = before.checked_sub(1).map(|last| substitutes[last]) else {
        return shown;
    };
    let into = shown - s.begins;
    if into >= s.shown {
        s.at + s.source + into - s.shown
    } else if into * 2 <= s.shown {
        s.at
    } else {
        s.at + s.source
    }
}
