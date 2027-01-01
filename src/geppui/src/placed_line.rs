//! A drawn line of text that knows where each character stands, right-to-left words included.
//!
//! The framework's own functions take the places as rising with the text, and in a line without
//! right-to-left letters they do. In a Hebrew or an Arabic word the first letter stands at the
//! right: the caret goes from the right to the left there, a part of the text can stand in more
//! than one place of the line, and the line is painted in parts, for each to have its own colour.

use std::ops::{Deref, Range};

use gpui::{
    App, DecorationRun, LineLayout, Pixels, Point, ShapedGlyph, ShapedGlyphs, ShapedLine,
    ShapedRun, TextAlign, TextRun, Window, px,
};

use crate::editor::words::turns;

/// How far apart two places are at least. The places of glyphs are sums of widths, and those of two
/// glyphs at one place can differ in their last digit.
const APART: Pixels = px(0.01);

/// A shaped line of text, and the places of its characters.
#[derive(Clone, Debug, Default)]
pub(crate) struct PlacedLine {
    line: ShapedLine,
    /// In the order of the text; empty when nothing in the line goes from the right to the left.
    cells: Vec<Cell>,
    /// How each part of such a line is drawn, with the byte the part ends at, in the same order.
    looks: Vec<(usize, DecorationRun)>,
}

/// What stands at one place of the line: a character with its marks, or a ligature.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Cell {
    /// Its text, in bytes. Between it and the next cell is only what is never drawn.
    start: usize,
    end: usize,
    left: Pixels,
    right: Pixels,
    /// Its text goes from the right to the left.
    leftward: bool,
}

impl Cell {
    /// The edge where its text starts.
    fn before(self) -> Pixels {
        if self.leftward { self.right } else { self.left }
    }

    /// The edge where its text ends.
    fn after(self) -> Pixels {
        if self.leftward { self.left } else { self.right }
    }
}

impl PlacedLine {
    /// `line`, shaped from `runs`.
    pub(crate) fn new(line: ShapedLine, runs: &[TextRun]) -> Self {
        let (mut cells, mut looks) = (Vec::new(), Vec::<(usize, DecorationRun)>::new());
        if !line.text.is_ascii() && line.text.chars().any(turns) {
            cells = self::cells(&line.text, &line);
            let mut end = 0;
            for run in runs {
                end += run.len;
                match looks.last_mut() {
                    Some((last, look)) if looks_as(run, look) => *last = end,
                    _ => looks.push((end, look(run, line.len))),
                }
            }
        }
        Self { line, cells, looks }
    }

    /// Where the caret before byte `index` stands. Between a right-to-left word and what comes
    /// after it in the text, that is the left end of the word, where its next letter would come.
    pub(crate) fn x_for_index(&self, index: usize) -> Pixels {
        if self.cells.is_empty() {
            return self.line.x_for_index(index);
        }
        self.stop(self.cells.partition_point(|cell| cell.start < index))
    }

    /// The caret before the cell number `at` in the text, or after the last one.
    fn stop(&self, at: usize) -> Pixels {
        let earlier = at.checked_sub(1).and_then(|at| self.cells.get(at));
        match (earlier, self.cells.get(at)) {
            (Some(earlier), next) if earlier.leftward || next.is_none() => earlier.after(),
            (_, Some(next)) => next.before(),
            (_, None) => self.line.width,
        }
    }

    /// The left end of the character at byte `index`.
    pub(crate) fn left_of(&self, index: usize) -> Pixels {
        let at = self.cells.partition_point(|cell| cell.end <= index);
        let cell = self.cells.get(at);
        cell.map_or_else(|| self.x_for_index(index), |cell| cell.left)
    }

    /// The byte whose caret stands nearest to `x`; the end of the text past the end of the line.
    pub(crate) fn closest_index_for_x(&self, x: Pixels) -> usize {
        if self.cells.is_empty() {
            return self.line.closest_index_for_x(x);
        }
        if x >= self.line.width {
            return self.line.len;
        }
        let far = |at: &usize| {
            let stop = self.stop(*at);
            // Of two as near, the one at the left.
            ((stop - x).abs(), stop)
        };
        let nearest = (0..=self.cells.len()).min_by(|a, b| far(a).cmp(&far(b)));
        let cell = nearest.and_then(|at| self.cells.get(at));
        cell.map_or(self.line.len, |cell| cell.start)
    }

    /// Tells `found` where the part `range` of the text stands, from the left to the right: one
    /// place, or more when it takes only a part of a right-to-left word and what is beside it. Of
    /// letters drawn as one, all are shown.
    pub(crate) fn each_place(&self, range: Range<usize>, mut found: impl FnMut(Range<Pixels>)) {
        if self.cells.is_empty() {
            return found(self.line.x_for_index(range.start)..self.line.x_for_index(range.end));
        }
        if range.is_empty() {
            return;
        }
        let from = self.cells.partition_point(|cell| cell.end <= range.start);
        let to = self.cells.partition_point(|cell| cell.start < range.end);
        let mut cells = self.cells.get(from..to).unwrap_or_default().to_vec();
        cells.sort_by_key(|cell| cell.left);
        let mut places = cells.iter().map(|cell| cell.left..cell.right);
        let Some(mut place) = places.next() else {
            return;
        };
        for next in places {
            if next.start <= place.end {
                place.end = place.end.max(next.end);
            } else {
                found(std::mem::replace(&mut place, next));
            }
        }
        found(place);
    }

    /// Paints the line, its top left at `origin`: a line without right-to-left text, or in one look,
    /// as the framework does. A glyph that cannot be drawn ends its part.
    pub(crate) fn paint(
        &self,
        origin: Point<Pixels>,
        height: Pixels,
        window: &mut Window,
        cx: &mut App,
    ) {
        let left = TextAlign::Left;
        let parts = self.parts();
        if parts.is_empty() {
            let _ = self.line.paint(origin, height, left, None, window, cx);
        }
        for (part, look) in parts {
            let _ = part.paint(origin, height, left, None, &[look], window, cx);
        }
    }

    /// A line with right-to-left text and more than one look in parts of one look each, from the
    /// left to the right; no part for any other line. The framework goes on to the next look only
    /// forwards in the text: painted as a whole, such a word would have the look of its last letter.
    fn parts(&self) -> Vec<(LineLayout, DecorationRun)> {
        if self.looks.len() < 2 {
            return Vec::new();
        }
        // The number of its look. What comes after the last one's end has the last one.
        let number = |glyph: &ShapedGlyph| {
            let at = self.looks.partition_point(|(end, _)| *end <= glyph.index);
            at.min(self.looks.len() - 1)
        };
        let mut parts: Vec<(usize, LineLayout)> = Vec::new();
        for run in &self.line.runs {
            for glyphs in run.glyphs.chunk_by(|a, b| number(a) == number(b)) {
                let (look, rest) = (number(&glyphs[0]), self.line.width - glyphs[0].position.x);
                let run = ShapedRun {
                    font_id: run.font_id,
                    glyphs: ShapedGlyphs::from_vec(glyphs.to_vec()),
                };
                match parts.last_mut() {
                    Some((last, part)) if *last == look => part.runs.push(run),
                    last => {
                        // It ends where this one starts.
                        if let Some((_, part)) = last {
                            part.width -= rest;
                        }
                        let part = LineLayout {
                            font_size: self.line.font_size,
                            width: rest,
                            ascent: self.line.ascent,
                            descent: self.line.descent,
                            runs: vec![run],
                            len: self.line.len,
                        };
                        parts.push((look, part));
                    }
                }
            }
        }
        let parts = parts.into_iter().map(|(number, part)| {
            let mut look = self.looks[number].1.clone();
            if part.width < APART {
                // Under what has no width of its own, a line would be drawn at its left.
                (look.underline, look.strikethrough) = (None, None);
            }
            (part, look)
        });
        parts.collect()
    }
}

/// How `run` is drawn, for a part of a line of `len` bytes: all of it in this one look.
fn look(run: &TextRun, len: usize) -> DecorationRun {
    DecorationRun {
        len: len as u32,
        color: run.color,
        background_color: run.background_color,
        underline: run.underline,
        strikethrough: run.strikethrough,
    }
}

/// Whether `run` is drawn as `look`.
fn looks_as(run: &TextRun, look: &DecorationRun) -> bool {
    run.color == look.color
        && run.background_color == look.background_color
        && run.underline == look.underline
        && run.strikethrough == look.strikethrough
}

impl Deref for PlacedLine {
    type Target = ShapedLine;

    fn deref(&self) -> &ShapedLine {
        &self.line
    }
}

/// Whether `c` is never drawn: it parts, joins or turns the text around it.
fn undrawn(c: char) -> bool {
    matches!(
        c,
        '\u{61c}'
            | '\u{200b}'..='\u{200f}'
            | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}'
            | '\u{feff}'
    )
}

/// Whether `c` is a mark over, under or in the letter before it: an accent, or a mark of a script
/// that goes from the right to the left.
fn mark(c: char) -> bool {
    matches!(
        c,
        '\u{300}'..='\u{36f}'
            | '\u{591}'..='\u{5bd}'
            | '\u{5bf}'
            | '\u{5c1}'..='\u{5c2}'
            | '\u{5c4}'..='\u{5c5}'
            | '\u{5c7}'
            | '\u{610}'..='\u{61a}'
            | '\u{64b}'..='\u{65f}'
            | '\u{670}'
            | '\u{6d6}'..='\u{6dc}'
            | '\u{6df}'..='\u{6e4}'
            | '\u{6e7}'..='\u{6e8}'
            | '\u{6ea}'..='\u{6ed}'
            | '\u{711}'
            | '\u{730}'..='\u{74a}'
            | '\u{7a6}'..='\u{7b0}'
            | '\u{7eb}'..='\u{7f3}'
            | '\u{816}'..='\u{819}'
            | '\u{81b}'..='\u{823}'
            | '\u{825}'..='\u{827}'
            | '\u{829}'..='\u{82d}'
            | '\u{859}'..='\u{85b}'
            | '\u{897}'..='\u{89f}'
            | '\u{8ca}'..='\u{8e1}'
            | '\u{8e3}'..='\u{8ff}'
            | '\u{fe20}'..='\u{fe2f}'
    )
}

/// Whether the text goes back from `left` to `right`, two glyphs of a run beside each other. Two at
/// one place, or of one character, do not tell.
fn goes_back(left: &ShapedGlyph, right: &ShapedGlyph) -> Option<bool> {
    let tell = right.position.x - left.position.x >= APART && left.index != right.index;
    tell.then_some(left.index > right.index)
}

/// The cells of `text`, in its order. The runs of a layout, and the glyphs of a run, come from
/// the left to the right; in a run that goes from the right to the left their text goes back.
fn cells(text: &str, layout: &LineLayout) -> Vec<Cell> {
    let first_of = |start| text.get(start..).and_then(|text| text.chars().next());
    let mut cells: Vec<Cell> = Vec::new();
    for run in &layout.runs {
        let seen = |glyph: &&ShapedGlyph| !first_of(glyph.index).is_some_and(undrawn);
        let glyphs: Vec<&ShapedGlyph> = run.glyphs.iter().filter(seen).collect();
        let first = cells.len();
        for (at, glyph) in glyphs.iter().enumerate() {
            let earlier = at
                .checked_sub(1)
                .and_then(|at| goes_back(glyphs[at], glyph));
            let later = glyphs.get(at + 1).and_then(|later| goes_back(glyph, later));
            let leftward = earlier.max(later).unwrap_or_else(|| {
                // One place says nothing of the direction, its letter does. The digits of these
                // scripts go from the left to the right.
                first_of(glyph.index).is_some_and(|c| turns(c) && c.is_alphabetic())
            });
            let left = glyph.position.x;
            match cells[first..].last_mut() {
                // Of two letters drawn as one the second can have a glyph without a width, which
                // from the right to the left has the place of the first.
                Some(cell) if leftward && left - cell.left < APART => {
                    cell.start = cell.start.min(glyph.index);
                }
                _ => cells.push(Cell {
                    start: glyph.index,
                    end: text.len(),
                    left,
                    right: layout.width,
                    leftward,
                }),
            }
        }
    }
    // The marks of a character are glyphs of their own, of the same text, or in a run of their own
    // when they have another font or look than it. One can stand over the character beside its own:
    // the place is that of the glyph at the left.
    cells.sort_by_key(|cell| cell.start);
    cells.dedup_by(|next, cell| {
        let same = next.start == cell.start || first_of(next.start).is_some_and(mark);
        if same {
            cell.left = cell.left.min(next.left);
        }
        same
    });
    cells.sort_by_key(|cell| cell.left);
    for at in 1..cells.len() {
        cells[at - 1].right = cells[at].left;
    }
    cells.sort_by_key(|cell| cell.start);
    for at in 0..cells.len() {
        let cell = cells[at];
        let (earlier, later) = (
            at.checked_sub(1).map(|at| cells[at]),
            cells.get(at + 1).copied(),
        );
        let own = text.get(cell.start..later.map_or(text.len(), |later| later.start));
        cells[at].end = cell.start + own.unwrap_or_default().trim_end_matches(undrawn).len();
        // A space, or what else has no direction, can be alone in its run, for its font: it goes
        // back when what comes before it in the text is at its right and what comes after it at
        // its left.
        let back = cells.len() > 1
            && earlier.is_none_or(|earlier| cell.right <= earlier.left)
            && later.is_none_or(|later| later.right <= cell.left);
        if back && first_of(cell.start).is_some_and(|c| !c.is_alphanumeric()) {
            cells[at].leftward = true;
        }
    }
    cells
}

#[cfg(test)]
pub(crate) mod tests;
