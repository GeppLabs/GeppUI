//! What is drawn of a part of the text, and where a place in one is in the other. It is what the message
//! shows once it is sent: a mark for each character that nobody sees, that moves what is beside it or that
//! would cover the lines around. A tab is so many blanks.
use std::ops::Range;

use crate::rich_text::mark_part;

/// What is drawn for a tab.
const TAB: &str = "    ";

/// A character that is not drawn as it is held.
struct Change {
    /// Its first byte, and that of what is drawn for it.
    held: usize,
    shown: usize,
    /// How long each is.
    held_len: usize,
    shown_len: usize,
}

/// A part of one line of the text as it is drawn.
#[derive(Default)]
pub(super) struct Shown {
    pub(super) text: String,
    changes: Vec<Change>,
}

impl Shown {
    /// What is drawn of a `part` of `text`, the whole one, without a line break in the part: what stands beside
    /// it says of its first and its last character too whether it is a mark, and so does the end of the text.
    pub(super) fn of(text: &str, part: Range<usize>) -> Self {
        let held = &text[part.clone()];
        if held.bytes().all(|byte| matches!(byte, b' '..=b'~')) {
            return Self {
                text: held.to_owned(),
                changes: Vec::new(),
            };
        }
        let mut marked = String::with_capacity(held.len());
        mark_part(text, part, true, false, &mut marked);
        if marked == held && !held.contains('\t') {
            return Self {
                text: marked,
                changes: Vec::new(),
            };
        }
        let mut shown = Self {
            text: String::with_capacity(marked.len()),
            changes: Vec::new(),
        };
        for ((at, c), mark) in held.char_indices().zip(marked.chars()) {
            let from = shown.text.len();
            match c {
                '\t' => shown.text.push_str(TAB),
                _ => shown.text.push(mark),
            }
            if c == '\t' || c != mark {
                shown.changes.push(Change {
                    held: at,
                    shown: from,
                    held_len: c.len_utf8(),
                    shown_len: shown.text.len() - from,
                });
            }
        }
        shown
    }

    /// Where the character at `held` begins in what is drawn.
    pub(super) fn to_shown(&self, held: usize) -> usize {
        let before = self.changes.partition_point(|change| change.held < held);
        let Some(last) = before.checked_sub(1).and_then(|at| self.changes.get(at)) else {
            return held;
        };
        last.shown + last.shown_len + held.saturating_sub(last.held + last.held_len)
    }

    /// The place in the text of one in what is drawn; in the blanks of a tab, that of its nearer side.
    pub(super) fn to_held(&self, shown: usize) -> usize {
        let before = self.changes.partition_point(|change| change.shown < shown);
        let Some(last) = before.checked_sub(1).and_then(|at| self.changes.get(at)) else {
            return shown;
        };
        let into = shown - last.shown;
        if into >= last.shown_len {
            last.held + last.held_len + into - last.shown_len
        } else if into * 2 <= last.shown_len {
            last.held
        } else {
            last.held + last.held_len
        }
    }
}
