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
            });
            out.extend(std::iter::repeat_n(' ', width));
        } else if let Some(picture) = picture(from + at, c) {
            substitutes.push(Substitute {
                at,
                source: c.len_utf8(),
                shown: picture.len_utf8(),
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
    substitutes
        .iter()
        .take_while(|s| s.at < at)
        .fold(at, |d, s| d + s.shown - s.source)
}

/// The window byte of display byte `shown`; inside a substitute, its nearer side.
pub(super) fn from_display(substitutes: &[Substitute], shown: usize) -> usize {
    // How much longer the text and the substitutes before are; a mark can be the shorter one.
    let (mut longer, mut before) = (0, 0);
    for s in substitutes {
        let start = s.at + longer - before;
        if shown <= start {
            break;
        }
        if shown < start + s.shown {
            return if (shown - start) * 2 <= s.shown {
                s.at
            } else {
                s.at + s.source
            };
        }
        (longer, before) = (longer + s.shown, before + s.source);
    }
    shown + before - longer
}
