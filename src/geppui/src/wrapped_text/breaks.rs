//! Where a line of a text goes on to the next one ([`super`]).
//!
//! Between which characters a line may end is the framework's knowledge: its wrapper keeps words
//! and joined signs whole. But it counts with the widths of one font, each letter by itself. So the
//! room is counted here, with the widths that the letters were drawn with, and the wrapper is only
//! asked for the last place to go on before the letter that has no room any more.
use std::collections::HashMap;

use gpui::{
    Font, FontId, IndentAdjustment, LineFragment, LineWrapperHandle, Pixels, WindowTextSystem,
    WrappedLine, px,
};

/// How much wider than its place a line may be: many widths that are added up are not exact, and
/// nobody sees half a pixel.
const SLACK: Pixels = px(0.5);

/// How many bytes after the letter without room the wrapper sees, to find where the sign that it
/// belongs to ends. Of a longer sign it sees more, until the end is there.
const AHEAD: usize = 256;

/// The room that each character of `line` took in `drawn`, that line in one piece, at the place of
/// its first byte. What is drawn for several characters is at the first one.
pub(super) fn widths(line: &str, drawn: Option<&WrappedLine>) -> Vec<Pixels> {
    let mut widths = vec![px(0.0); line.len()];
    let Some(drawn) = drawn.map(|line| &line.unwrapped_layout) else {
        return widths;
    };
    // In the order in which they are painted, from the left to the right.
    let glyphs = drawn.runs.iter().flat_map(|run| run.glyphs.iter());
    let mut glyphs = glyphs.peekable();
    while let Some(glyph) = glyphs.next() {
        let end = glyphs.peek().map_or(drawn.width, |next| next.position.x);
        if let Some(width) = widths.get_mut(glyph.index) {
            *width += (end - glyph.position.x).max(px(0.0));
        }
    }
    widths
}

/// The letter that stands for `c` when the wrapper is asked, as long as it is. Where a line may end
/// depends on what kind of letter there is, not on which. The wrapper lays each different one out by
/// itself, and of the scripts named here a text can have thousands, each script of one kind.
pub(super) fn kind(c: char) -> char {
    match c {
        '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' => '\u{4e00}',
        // Korean syllables: without a consonant at the end, and with one.
        '\u{ac00}'..='\u{d7a3}' if (c as u32 - 0xac00).is_multiple_of(28) => '\u{ac00}',
        '\u{ac00}'..='\u{d7a3}' => '\u{ac01}',
        '\u{13460}'..='\u{143fa}' => '\u{13460}',
        '\u{17000}'..='\u{187f7}' | '\u{18800}'..='\u{18aff}' => '\u{17000}',
        '\u{20000}'..='\u{2fffd}' | '\u{30000}'..='\u{3fffd}' => '\u{20000}',
        _ => c,
    }
}

/// What tells where a line may end.
pub(super) struct Breaks<'a> {
    pub(super) wrapper: LineWrapperHandle,
    system: &'a WindowTextSystem,
    font: FontId,
    font_size: Pixels,
    /// What the wrapper counts for a character.
    counted: HashMap<char, Pixels>,
}

impl<'a> Breaks<'a> {
    pub(super) fn new(font: &Font, font_size: Pixels, system: &'a WindowTextSystem) -> Self {
        Self {
            wrapper: system.line_wrapper(font.clone(), font_size),
            system,
            font: system.resolve_font(font),
            font_size,
            counted: HashMap::new(),
        }
    }

    fn count(&mut self, c: char) -> Pixels {
        let (c, system) = (kind(c), self.system);
        let (font, size) = (self.font, self.font_size);
        let count = || system.layout_width(font, size, c);
        *self.counted.entry(c).or_insert_with(count)
    }

    /// Where `line` goes on to another one, for lines of at most `room`. Its characters are as wide
    /// as `widths` says, by their first bytes.
    pub(super) fn places(&mut self, line: &str, widths: &[Pixels], room: Pixels) -> Vec<usize> {
        let mut places = Vec::new();
        let mut start = 0;
        while let Some(place) = self.first(&line[start..], &widths[start..], room) {
            start += place;
            places.push(start);
        }
        places
    }

    /// Where the wrapper ends the first line of `text` for a place of `room`, as it counts.
    fn wrap(&mut self, text: &str, room: Pixels) -> Option<usize> {
        let kinds: String = text.chars().map(kind).collect();
        let (text, none) = ([LineFragment::text(&kinds)], IndentAdjustment::NoIndent);
        let place = self.wrapper.wrap_line(&text, room, none).next();
        place.map(|place| place.ix)
    }

    /// How wide the widest of `lines` is that has no room in a place of `room`. One that is a
    /// single sign is not counted: no other cut makes it narrower.
    pub(super) fn out(&mut self, lines: &[WrappedLine], room: Pixels) -> Option<Pixels> {
        let out = lines.iter().filter(|line| line.width() > room + SLACK);
        out.filter(|line| self.wrap(line.text.trim_end(), px(0.0)).is_some())
            .map(|line| line.width())
            .max()
    }

    fn first(&mut self, line: &str, widths: &[Pixels], room: Pixels) -> Option<usize> {
        let (mut taken, mut before) = (px(0.0), px(0.0));
        for (at, c) in line.char_indices() {
            taken += widths[at];
            let after = before + self.count(c);
            if at > 0 && taken > room + SLACK {
                // In a place of this width, what the wrapper counts has room until this letter.
                let most = (before + after) / 2.0;
                let mut ahead = AHEAD;
                loop {
                    let seen = &line[..line.floor_char_boundary(at + ahead)];
                    let place = self.wrap(seen, most);
                    if place.is_some() || seen.len() == line.len() {
                        return place;
                    }
                    ahead *= 2;
                }
            }
            before = after;
        }
        None
    }
}
