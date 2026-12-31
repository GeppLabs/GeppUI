//! What a line that comes from outside is read as: with a mark for each character that nobody sees,
//! before any sign in it is looked at.
use super::limits::looked_at;
use super::over::OVER;
pub(super) use crate::editor::words::other_blank;

/// What stands for a character that is not shown.
pub(crate) const MARK: char = char::REPLACEMENT_CHARACTER;
/// The most marks over or under one letter: more would cover the lines around it.
const OVER_MAX: usize = 3;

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

/// Whether `c` stands over, under or around the letter before it.
pub(super) fn over(c: char) -> bool {
    let c = u32::from(c);
    // Edges before it: an odd number of them is within a range.
    let before = OVER.partition_point(|edge| *edge < c);
    before % 2 == 1 || OVER.get(before) == Some(&c)
}

/// Whether `letter` is a picture, which can be made of more than one.
fn picture(letter: char) -> bool {
    matches!(
        letter,
        '\u{a9}' | '\u{ae}' | '\u{203c}'..='\u{2bff}' | '\u{3030}' | '\u{303d}' | '\u{3297}'
            | '\u{3299}' | '\u{1f000}'..='\u{1faff}'
    )
}

/// Whether `letter` is of a script whose letters join each other, or do not, by a character between
/// them.
fn joining(letter: char) -> bool {
    matches!(
        letter,
        '\u{600}'..='\u{109f}' | '\u{1780}'..='\u{18af}' | '\u{fb50}'..='\u{fdff}'
            | '\u{fe70}'..='\u{fefe}'
    )
}

/// What of `c` and of a mark takes more room, if [`mark`] may put one in its place: that can depend on what
/// stands beside it.
pub(super) fn largest(c: char) -> char {
    let is_itself = matches!(c, '\t' | '\n' | ' '..='~');
    let may_go = |c| unseen(c) || joiner(c) || over(c) || other_blank(c);
    if !is_itself && may_go(c) { MARK } else { c }
}

/// What a joiner has to stand after, and which came since then.
#[derive(Clone, Copy, Default)]
struct Joining {
    /// The last character that stands by itself, unless it is a mark now.
    letter: Option<char>,
    /// Something chose how it looks.
    chosen: bool,
    /// Something joined it to the next one.
    joined: bool,
}

impl Joining {
    /// Whether `c`, which joins the parts of a letter or of a picture or says how one looks, does that
    /// here: once for a letter that can have it, and before what it is for. Anywhere else it would only
    /// carry something that nobody sees.
    fn takes(&mut self, c: char, next: Option<char>) -> bool {
        let Some(letter) = self.letter else {
            return false;
        };
        match c {
            '\u{fe0e}' | '\u{fe0f}' if !self.chosen && !self.joined => {
                self.chosen = true;
                let key = matches!(letter, '0'..='9' | '#') && next == Some('\u{20e3}');
                picture(letter) || key
            }
            '\u{200c}' | '\u{200d}' if !self.joined => {
                self.joined = true;
                joining(letter) || (picture(letter) && c == '\u{200d}')
            }
            _ => false,
        }
    }
}

/// Whether `c` joins, or says how a letter looks.
pub(super) fn joiner(c: char) -> bool {
    matches!(c, '\u{200c}' | '\u{200d}' | '\u{fe00}'..='\u{fe0f}')
}

/// Whether what comes after `c` in a line may come to stand after the letter before it: `c` is a space,
/// or a sign that is not shown when it did something.
fn gives_way(c: char) -> bool {
    matches!(c, ' ' | '\t' | '*' | '_' | '`' | '[' | ']' | '!' | '\\')
}

/// Adds `line` to `out` as it is to be read and drawn: one character for one, with [`MARK`] for
/// each that nobody sees, that moves what is beside it, or that would cover the lines around. A tab
/// stays. A joiner stays where it joins something, and nowhere in `code`, where of all blanks only the
/// space and the tab stay. What this gives is given again for itself, and also without the signs in it
/// that did something.
pub(crate) fn mark(line: &str, code: bool, out: &mut String) {
    looked_at(line.len());
    let mut joining = Joining::default();
    // The marks since the last letter.
    let mut marks = 0;
    let mut characters = line.chars().peekable();
    while let Some(c) = characters.next() {
        let stays = if gives_way(c) {
            joining = Joining::default();
            true
        } else if joiner(c) {
            !code && joining.takes(c, characters.peek().copied())
        } else if over(c) {
            marks += 1;
            // How a letter looks is said right after it.
            joining.chosen = true;
            marks <= OVER_MAX && !unseen(c)
        } else {
            marks = 0;
            joining = Joining {
                letter: Some(c),
                ..Joining::default()
            };
            // In code another blank than a space parts no words, but looks as if it did.
            !unseen(c) && !(code && other_blank(c))
        };
        if stays {
            out.push(c);
        } else {
            joining = Joining::default();
            out.push(MARK);
        }
    }
}
