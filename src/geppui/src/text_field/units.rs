//! Places and lengths in a field's text: whole characters, the UTF-16 units that the platform counts
//! by, one text's places in another, and the most a field holds.
use std::ops::Range;

/// `i` clamped to the text and rounded down to a character boundary. Indexes can come from
/// the previous frame's layout or from the platform IME, so every stored offset passes here.
pub fn boundary(text: &str, i: usize) -> usize {
    let mut i = i.min(text.len());
    while i > 0 && !text.is_char_boundary(i) {
        i -= 1;
    }
    i
}

/// A forward, in-bounds, boundary-aligned range from two offsets in any order.
pub fn span(text: &str, a: usize, b: usize) -> Range<usize> {
    let (a, b) = (boundary(text, a), boundary(text, b));
    a.min(b)..a.max(b)
}

/// A single line: line breaks become spaces, as in an HTML text input.
pub(super) fn one_line(text: &str) -> String {
    text.replace(['\r', '\n', '\u{2028}', '\u{2029}'], " ")
}

/// Uncapped fields still stop at this many characters (a pasted megabyte would be
/// reshaped on every caret blink).
pub(super) const DEFAULT_MAX: usize = 1024;

/// The most a field holds.
#[derive(Clone, Copy)]
pub(super) enum Cap {
    /// So many characters.
    Characters(usize),
    /// So many UTF-16 units.
    Units(usize),
}

impl Cap {
    /// As much of `insert` as fits next to `rest`, whole characters only.
    pub(super) fn fit(self, rest: &str, insert: &str) -> String {
        match self {
            Cap::Characters(max) => clamp_insert(rest, insert, Some(max)),
            Cap::Units(max) => {
                let room = max.saturating_sub(utf16_len(rest));
                insert[..units_within(insert, room)].to_owned()
            }
        }
    }
}

/// The end of the characters of `text` that take `units` at most.
pub(crate) fn units_within(text: &str, units: usize) -> usize {
    let mut taken = 0;
    for (at, character) in text.char_indices() {
        taken += character.len_utf16();
        if taken > units {
            return at;
        }
    }
    text.len()
}

/// The place in `to` of the character that is at `at` in `from`, for two texts of as many
/// characters: a held text and what is drawn of it.
pub(super) fn across(from: &str, to: &str, at: usize) -> usize {
    let before = from[..boundary(from, at)].chars().count();
    to.char_indices().nth(before).map_or(to.len(), |(at, _)| at)
}

fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

pub(super) fn offset_to_utf16(text: &str, offset: usize) -> usize {
    utf16_len(&text[..offset.min(text.len())])
}

pub(super) fn offset_from_utf16(text: &str, utf16: usize) -> usize {
    let mut count = 0;
    for (i, c) in text.char_indices() {
        if count >= utf16 {
            return i;
        }
        count += c.len_utf16();
    }
    text.len()
}

/// Keeps as much of `insert` as fits in `max` characters next to `rest`.
pub fn clamp_insert(rest: &str, insert: &str, max: Option<usize>) -> String {
    let Some(max) = max else {
        return insert.to_owned();
    };
    let room = max.saturating_sub(rest.chars().count());
    insert.chars().take(room).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field_words::{word_end, word_start};

    #[test]
    fn word_motion_and_length_cap() {
        let text = "Our  façade of glass";
        assert_eq!(word_end(text, 0), 3);
        assert_eq!(word_end(text, 3), 12);
        assert_eq!(word_start(text, text.len()), 16);
        assert_eq!(word_start(text, 5), 0);
        assert_eq!(clamp_insert("abc", "defg", Some(5)), "de");
        // The cap counts characters, whatever their UTF-16 length.
        assert_eq!(clamp_insert("", "😀😀😀", Some(2)), "😀😀");
        assert_eq!(clamp_insert("é", "e\u{301}x", Some(3)), "e\u{301}");
        assert_eq!(clamp_insert("x", "yz", None), "yz");
        assert_eq!(offset_from_utf16("a😀b", 3), 5);
        assert_eq!(offset_to_utf16("a😀b", 5), 3);
        // Offsets from a stale layout or the IME never split a character.
        assert_eq!(boundary("aé", 2), 1);
        assert_eq!(boundary("aé", 9), 3);
        assert_eq!(span("abcé", 4, 1), 1..3);
        assert_eq!(one_line("a\r\nb"), "a  b");
    }
}
