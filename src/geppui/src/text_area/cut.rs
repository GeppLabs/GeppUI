//! Where the lines of a paragraph begin, for a place of a width.
//!
//! A piece of the paragraph is laid out at once, from the place where a line begins, and cut by the widths
//! that its letters have there: in their own fonts, and in the form that their neighbours give them. What is
//! left at its end, less than a line, begins the next piece. So a line depends on where it begins and on what
//! follows, and on nothing before it ([`super::rows`]).
//!
//! Between which characters a line may end is the framework's knowledge: its wrapper keeps words and joined
//! signs whole. It is asked only where a letter and what stands before it do not say it alone.
use std::collections::HashMap;
use std::ops::Range;

use gpui::{
    IndentAdjustment, LineFragment, LineLayout, LineWrapperHandle, Pixels, TextRun,
    WindowTextSystem, px,
};

use super::Fit;
use super::shown::Shown;
use crate::signs;

/// How much wider than its place a line may be: many widths that are added up are not exact, and nobody
/// sees half a pixel.
pub(super) const SLACK: Pixels = px(0.5);

/// How many bytes are laid out first, and at most. A key changes a line or two, and a pasted text many.
const PIECE: usize = 512;
const PIECE_MAX: usize = 4096;

/// How many letters of Han are laid out together. The system looks for the font of each one, and in a longer
/// stretch that takes longer for every letter of it. For no other letters is there a gain.
const STRETCH: usize = 64;

/// So near to the end of a piece a letter can have another form than in its paragraph.
const EDGE: usize = 32;

/// How many bytes after the letter without room the wrapper sees, to find where the sign that it belongs
/// to ends. Of a longer sign it sees more, until the end is there.
const AHEAD: usize = 64;

/// How wide letters are alone, in one font and size. Each is laid out by itself to know it, and the window
/// keeps that for a frame.
#[derive(Default)]
pub(super) struct Letters(pub(super) HashMap<char, Pixels>);

/// How many of them are kept. A text of Han has some hundreds, or a few thousand.
pub(super) const LETTERS_MAX: usize = 4096;

impl Letters {
    pub(super) fn width(&mut self, letter: char, measure: impl FnOnce() -> Pixels) -> Pixels {
        if let Some(width) = self.0.get(&letter) {
            return *width;
        }
        if self.0.len() == LETTERS_MAX {
            self.0.clear();
        }
        let width = measure();
        self.0.insert(letter, width);
        width
    }
}

/// Finds where lines begin, for texts of one look in places of one width.
pub(super) struct Cutter<'a> {
    system: &'a WindowTextSystem,
    wrapper: LineWrapperHandle,
    run: TextRun,
    size: Pixels,
    room: Pixels,
    /// The room that each letter of the piece takes, at its first byte.
    widths: Vec<Pixels>,
    letters: &'a mut Letters,
}

/// What a character says of the places beside it.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// A letter or a digit of an alphabet: no line ends between two of them.
    Letter,
    /// A sign that ends a word: no line ends before it, nor after it but at a blank.
    Point,
    /// A sign of Han: a line may end between two of them.
    Sign,
    Blank,
    /// The wrapper knows.
    Other,
}

fn kind(c: char) -> Kind {
    match c {
        ' ' => Kind::Blank,
        ',' | '.' | ';' | ':' => Kind::Point,
        '0'..='9' | 'A'..='Z' | 'a'..='z' => Kind::Letter,
        '\u{d7}' | '\u{f7}' => Kind::Other,
        '\u{c0}'..='\u{24f}' | '\u{5d0}'..='\u{5ea}' | '\u{620}'..='\u{64a}' => Kind::Letter,
        '\u{391}'..='\u{3ff}' | '\u{410}'..='\u{481}' if c.is_alphabetic() => Kind::Letter,
        '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' => Kind::Sign,
        _ => Kind::Other,
    }
}

/// Whether `c` is a letter of Han, which is as wide beside another one as alone.
fn is_han(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}')
}

/// How much of `text` is laid out together. What follows begins between two letters of Han: no mark belongs to
/// the one before, and neither changes the other.
pub(super) fn stretch(text: &str) -> usize {
    let (mut count, mut before) = (0, false);
    for (at, c) in text.char_indices() {
        let own = is_han(c);
        if own && before && count >= STRETCH {
            return at;
        }
        count += usize::from(own);
        before = own;
    }
    text.len()
}

impl<'a> Cutter<'a> {
    pub(super) fn new(
        system: &'a WindowTextSystem,
        wrapper: LineWrapperHandle,
        fit: &Fit,
        letters: &'a mut Letters,
    ) -> Self {
        let run = TextRun {
            len: 0,
            font: fit.font.clone(),
            color: gpui::black(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        Self {
            system,
            wrapper,
            run,
            size: fit.size,
            room: fit.width,
            widths: Vec::new(),
            letters,
        }
    }

    /// Tells `next` where the lines begin that come after the first one of `part`, which ends with a paragraph
    /// of `text`, as long as it says to go on.
    pub(super) fn cut(
        &mut self,
        text: &str,
        part: Range<usize>,
        next: &mut dyn FnMut(usize) -> bool,
    ) {
        let (mut start, mut piece) = (part.start, PIECE);
        while start < part.end {
            let end = text.floor_char_boundary((start + piece).min(part.end));
            let is_end = end == part.end;
            let shown = Shown::of(text, start..end);
            self.lay(&shown.text);
            // The last line begins here, in what is drawn and in the text.
            let (mut at, mut held) = (0, 0);
            let mut is_parted = false;
            while !is_parted && let Some(place) = self.first(&shown.text, at, is_end) {
                at = place;
                // In a place narrower than a tab, some of its blanks are out of view.
                let begins = shown.to_held(place);
                if begins > held {
                    held = begins;
                    // From here on all is what it is after an edit that begins here: the tab has all of its
                    // blanks, and a letter that joined the one before has its form at the beginning.
                    at = shown.to_shown(begins);
                    is_parted = parts_joined(&shown.text, at);
                    if !next(start + held) {
                        return;
                    }
                }
            }
            if is_end && !is_parted {
                return;
            }
            piece = match held {
                _ if is_parted => PIECE,
                0 => piece * 2,
                _ => (piece * 2).min(PIECE_MAX),
            };
            start += held;
        }
    }

    fn lay(&mut self, text: &str) {
        #[cfg(test)]
        super::tests_cost::LAID.with(|laid| laid.set(laid.get() + text.len()));
        self.widths.clear();
        self.widths.resize(text.len(), px(0.0));
        let mut from = 0;
        while from < text.len() {
            let part = &text[from..from + stretch(&text[from..])];
            self.run.len = part.len();
            let runs = std::slice::from_ref(&self.run);
            let line = self.system.layout_line(part, self.size, runs, None);
            widths(&line, &mut self.widths[from..from + part.len()]);
            from += part.len();
        }
    }

    /// Where the line that begins at `start` of the piece `text` ends; none when the piece has no more than
    /// it, or not enough to tell.
    fn first(&mut self, text: &str, start: usize, is_end: bool) -> Option<usize> {
        let mut taken = px(0.0);
        // Where the last word begins, and whether it has letters alone.
        let (mut word, mut is_word) = (None, true);
        let (mut before, mut word_end) = (Kind::Blank, Kind::Blank);
        for (at, c) in text[start..].char_indices() {
            let (at, own) = (start + at, kind(c));
            taken += self.widths[at];
            if own == Kind::Blank {
                if before != Kind::Blank {
                    word_end = before;
                }
                // Blanks go out of view at the end of a line, but not without an end.
                if taken > self.room * 2.0 && at > start {
                    return Some(at);
                }
            } else {
                if before == Kind::Blank && at > start {
                    // Blanks alone are no line of their own: the wrapper parts the word that follows.
                    let is_known = !matches!(word_end, Kind::Other | Kind::Blank);
                    word = is_known.then_some(at);
                    is_word = is_known && own != Kind::Point;
                }
                if at > start && taken > self.room + SLACK {
                    if !is_end && at + EDGE > text.len() {
                        return None;
                    }
                    let place = match (before, own) {
                        (Kind::Sign, Kind::Sign) => at,
                        (_, Kind::Letter | Kind::Point) if is_word => word.unwrap_or(at),
                        _ => self.ask(text, start, at)?,
                    };
                    return Some(whole(text, start, place));
                }
                is_word &= matches!(own, Kind::Letter);
            }
            before = own;
        }
        None
    }

    /// The last place before the letter at `out` where the line that begins at `start` may end.
    fn ask(&mut self, text: &str, start: usize, out: usize) -> Option<usize> {
        let (system, size) = (self.system, self.size);
        let font = system.resolve_font(&self.run.font);
        let letters = &mut *self.letters;
        let mut width = |c| letters.width(c, || system.layout_width(font, size, c));
        // In a place of this width, what the wrapper counts has room until this letter.
        let mut most = px(0.0);
        for c in text[start..out].chars() {
            most += width(c);
        }
        most += text[out..].chars().next().map_or(px(0.0), width) / 2.0;
        let mut ahead = AHEAD;
        loop {
            let end = text.floor_char_boundary(out + ahead);
            let seen = [LineFragment::text(&text[start..end])];
            let none = IndentAdjustment::NoIndent;
            if let Some(place) = self.wrapper.wrap_line(&seen, most, none).next() {
                return Some(start + place.ix);
            }
            if end == text.len() {
                // One sign that is wider than its place, or not all of it is here.
                return None;
            }
            ahead *= 2;
        }
    }
}

/// Whether both sides of `place` have a letter that `are` says.
fn both(text: &str, place: usize, are: impl Fn(char) -> bool) -> bool {
    text[..place].chars().next_back().is_some_and(&are)
        && text[place..].chars().next().is_some_and(are)
}

/// Whether a line that ends at `place` parts two letters of a script that joins each to the next, as Arabic
/// does: the one after it has another width in its line than after the one before.
fn parts_joined(text: &str, place: usize) -> bool {
    both(text, place, |c| {
        signs::joins(c) && !matches!(c, '\u{900}'..='\u{17ff}')
    })
}

/// `place`, or one letter before it when it parts letters that join: the last of a line has another form,
/// which can be the wider one.
fn whole(text: &str, start: usize, place: usize) -> usize {
    if !both(text, place, signs::joins) {
        return place;
    }
    let before = signs::before(text, place);
    if before > start { before } else { place }
}

/// Puts into `widths` the room that each letter of `line` takes, at its first byte: what is drawn for
/// several is at the first one.
fn widths(line: &LineLayout, widths: &mut [Pixels]) {
    // In the order in which they are painted, from the left to the right.
    let glyphs = line.runs.iter().flat_map(|run| run.glyphs.iter());
    let mut glyphs = glyphs.peekable();
    while let Some(glyph) = glyphs.next() {
        let end = glyphs.peek().map_or(line.width, |next| next.position.x);
        if let Some(width) = widths.get_mut(glyph.index) {
            *width += (end - glyph.position.x).max(px(0.0));
        }
    }
}
