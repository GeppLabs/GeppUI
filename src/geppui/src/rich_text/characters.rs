//! What a line that comes from outside is read as: with a mark for each character that nobody sees,
//! before any sign in it is looked at.
use std::ops::Range;

use super::limits::looked_at;
use crate::editor::words::{lost_blank, other_blank};
use crate::signs::{Joining, OVER_MAX, parts};
pub(super) use crate::signs::{joiner, over};

/// What stands for a character that is not shown.
pub(crate) const MARK: char = char::REPLACEMENT_CHARACTER;

/// Characters that are not visible text, from the first to the last of each range and in order,
/// besides the two at the end of every plane.
const UNSEEN: &[(char, char)] = &[
    ('\0', '\u{1f}'),            // C0 controls
    ('\u{7f}', '\u{9f}'),        // DEL and C1 controls
    ('\u{ad}', '\u{ad}'),        // soft hyphen
    ('\u{34f}', '\u{34f}'),      // combining grapheme joiner
    ('\u{600}', '\u{605}'),      // Arabic number signs
    ('\u{61c}', '\u{61c}'),      // Arabic letter mark
    ('\u{6dd}', '\u{6dd}'),      // Arabic end of ayah
    ('\u{70f}', '\u{70f}'),      // Syriac abbreviation mark
    ('\u{890}', '\u{891}'),      // Arabic pound and piastre marks above
    ('\u{8e2}', '\u{8e2}'),      // Arabic disputed end of ayah
    ('\u{115f}', '\u{1160}'),    // Hangul fillers
    ('\u{17b4}', '\u{17b5}'),    // Khmer inherent vowels
    ('\u{180b}', '\u{180f}'),    // Mongolian selectors and vowel separator
    ('\u{200b}', '\u{200f}'),    // zero widths, direction marks
    ('\u{2028}', '\u{202e}'),    // line and paragraph separators, embeddings, overrides
    ('\u{2060}', '\u{206f}'),    // word joiner, invisible operators, isolates
    ('\u{2800}', '\u{2800}'),    // empty pattern of Braille
    ('\u{3164}', '\u{3164}'),    // Hangul filler
    ('\u{e000}', '\u{f8ff}'),    // private use
    ('\u{fdd0}', '\u{fdef}'),    // no characters
    ('\u{fe00}', '\u{fe0f}'),    // variation selectors
    ('\u{feff}', '\u{feff}'),    // zero-width no-break space
    ('\u{ffa0}', '\u{ffa0}'),    // halfwidth Hangul filler
    ('\u{fff0}', '\u{ffff}'),    // specials
    ('\u{110bd}', '\u{110bd}'),  // Kaithi number sign
    ('\u{110cd}', '\u{110cd}'),  // Kaithi number sign above
    ('\u{13430}', '\u{13442}'),  // Egyptian hieroglyph format controls and blanks
    ('\u{1bca0}', '\u{1bca3}'),  // shorthand format controls
    ('\u{1d159}', '\u{1d159}'),  // empty note
    ('\u{1d173}', '\u{1d17a}'),  // musical format controls
    ('\u{e0000}', '\u{e0fff}'),  // tags, more variation selectors
    ('\u{f0000}', '\u{10ffff}'), // private use
];

fn within(ranges: &[(char, char)], c: char) -> bool {
    let next = ranges.partition_point(|(_, last)| *last < c);
    ranges.get(next).is_some_and(|(first, _)| *first <= c)
}

/// Whether nothing is drawn for `c`, or it moves what is beside it.
fn unseen(c: char) -> bool {
    u32::from(c) & 0xfffe == 0xfffe || within(UNSEEN, c)
}

/// Whether `c`, which a text may have, is a mark in code: another blank than a space or a tab parts no words
/// there, but looks as if it did, and one that [`parts`] a word is a part of the word that nobody sees.
pub(super) fn no_code(c: char) -> bool {
    other_blank(c) || matches!(c, '\u{ad}' | '\u{200b}')
}

/// What of `c` and of a mark takes more room, if [`mark`] may put one in its place: that can depend on what
/// stands beside it.
pub(super) fn largest(c: char) -> char {
    let is_itself = matches!(c, '\t' | '\n' | ' '..='~');
    let may_go = |c| unseen(c) || over(c) || other_blank(c);
    if !is_itself && may_go(c) { MARK } else { c }
}

/// Whether what comes after `c` in a line may come to stand after the letter before it: `c` is a space,
/// or a sign that is not shown when it did something.
fn gives_way(c: char) -> bool {
    matches!(c, ' ' | '\t' | '*' | '_' | '`' | '[' | ']' | '!' | '\\')
}

/// Adds `line` to `out` as it is to be read and drawn: one character for one, with [`MARK`] for
/// each that nobody sees, that moves what is beside it, or that would cover the lines around. A tab
/// stays. A joiner stays where it joins something, one U+00AD or U+200B between two letters, and none of
/// them in `code`, where of all blanks only the space and the tab stay: in a text another one stays too,
/// unless it is a [`lost_blank`]. What this gives is given again for itself.
pub(crate) fn mark(line: &str, code: bool, out: &mut String) {
    mark_part(line, 0..line.len(), false, code, out);
}

/// A letter that joins others, as one that may still come.
const TO_COME: char = '\u{627}';

/// How far back the marks are looked for that stand over the letter before a part of a line.
const NEAR: usize = 32;

/// [`mark`] for a `part` of `line` that begins and ends between two signs, as it is within the line. Where the
/// whole text ends with `line` it `grows`, and the next letter may still come: at the end a U+200C or a U+200D
/// stays after a letter that it can join, and one blank after a letter.
pub(crate) fn mark_part(line: &str, part: Range<usize>, grows: bool, code: bool, out: &mut String) {
    looked_at(part.len());
    let mut joining = Joining::default();
    let ahead = &line[..part.start];
    // The marks since the last letter.
    let near = ahead.chars().rev().take(NEAR);
    let near = near.take_while(|c| over(*c) || joiner(*c) || gives_way(*c));
    let mut marks = near.filter(|c| over(*c)).count();
    // The one before, and what it is read as.
    let mut held = ahead.chars().next_back();
    let mut before = held.filter(|c| !unseen(*c));
    let mut room = [0; 4];
    let to_come: &str = TO_COME.encode_utf8(&mut room);
    for (at, c) in line[part.clone()].char_indices() {
        let rest = &line[part.start + at + c.len_utf8()..];
        let next = if grows && rest.is_empty() {
            to_come
        } else {
            rest
        };
        let stays = if gives_way(c) {
            joining = Joining::default();
            true
        } else if joiner(c) {
            // A mark over the letter would be one too many, and nothing joins the sign that stands for it.
            let is_last = marks == OVER_MAX && next.starts_with(over);
            !code && joining.takes(c, next) && !is_last
        } else if over(c) {
            marks += 1;
            joining.mark();
            marks <= OVER_MAX && !unseen(c)
        } else {
            marks = 0;
            joining = Joining::after(c);
            let after = rest.chars().next().filter(|c| !unseen(*c));
            let is_lost = lost_blank(held, c, next.chars().next());
            (!unseen(c) || parts(before, c, after)) && !(code && no_code(c)) && !is_lost
        };
        if !stays {
            joining = Joining::default();
        }
        let read = if stays { c } else { MARK };
        (held, before) = (Some(c), Some(read));
        out.push(read);
    }
}
