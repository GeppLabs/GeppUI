//! The name and the place of what a question is about, as the person sees them before they answer.
//! Two of them that differ by something that nobody sees are not to look the same, so more of a text
//! is a mark here than where it is only read ([`crate::own_order`]).
use gpui::SharedString;

use crate::editor::words::{document_pictures, turns};
use crate::rich_text::{MARK, mark};
use crate::signs::joiner;

/// What parts a path. A name has no parts.
const PARTS: &[char] = &['/', '\\'];

/// The name of something, from outside, as a question shows it.
pub(super) fn shown_name(name: SharedString) -> SharedString {
    kept(marked(name, &[]))
}

/// The place of something, from outside, as a question shows it.
pub(super) fn shown_place(place: SharedString) -> SharedString {
    in_order(kept(marked(place, PARTS)))
}

/// `text` with a mark for each character of it that a person cannot see, would take for a space that
/// it is not, or that covers what is beside it: first by the rule of a formatted text, then by that of
/// a document, which knows more blanks. Each [`joiner`] is one, also where it has a use: where the font
/// does nothing with it, nobody sees it. A space is one where it would not be seen or counted: beside
/// another one, or where one of the `parts` or the text begins or ends. It is one character for one.
fn marked(text: SharedString, parts: &[char]) -> SharedString {
    if text.bytes().all(|byte| (b'!'..=b'~').contains(&byte)) {
        return text;
    }
    let mut read = String::with_capacity(text.len());
    mark(&text, false, &mut read);
    let picture = document_pictures(&read, false);
    let is_end = |c: Option<char>| c.is_none_or(|c| c == ' ' || parts.contains(&c));
    let mut before = None;
    let mut letters = read.char_indices().peekable();
    let mut shown = String::with_capacity(read.len());
    while let Some((at, c)) = letters.next() {
        let after = letters.peek().map(|(_, after)| *after);
        let is_lost = c == ' ' && (is_end(before) || is_end(after));
        let is_marked = is_lost || joiner(c) || picture(at, c).is_some();
        shown.push(if is_marked { MARK } else { c });
        before = Some(c);
    }
    shown.into()
}

/// `text` with each of its spaces kept with what follows it: a line may end before the space, and not
/// after it. There it is room at the beginning of the next line, and at the end of the one before
/// nobody would see it. Between two digits it is a space as wide as one, since the other makes one
/// number of the two, which are in another order where the writing goes from the right.
fn kept(text: SharedString) -> SharedString {
    if !text.contains(' ') {
        return text;
    }
    let mut pieces = text.split(' ');
    let mut shown = pieces.next().unwrap_or_default().to_owned();
    for piece in pieces {
        let numbers = shown.ends_with(char::is_numeric) && piece.starts_with(char::is_numeric);
        shown.push('\u{200b}');
        shown.push(if numbers { '\u{2007}' } else { '\u{a0}' });
        shown.push_str(piece);
    }
    shown.into()
}

/// `path` with its parts in their order also when one of them is written from the right: a letter
/// of the other direction that nobody sees follows each such part.
fn in_order(path: SharedString) -> SharedString {
    if !path.contains(turns) {
        return path;
    }
    let mut shown = String::with_capacity(path.len() + 8);
    for piece in path.split_inclusive(['/', '\\']) {
        let part = piece.trim_end_matches(['/', '\\']);
        shown.push_str(part);
        if part.contains(turns) {
            shown.push('\u{200e}');
        }
        shown.push_str(&piece[part.len()..]);
    }
    shown.into()
}

#[cfg(test)]
mod tests;
