//! A line of code that was laid out, in the pieces that a frame paints or leaves out: a line is up to
//! 8 KiB long, and few of its letters are in view.
use std::cell::{Cell, OnceCell};
use std::ops::Range;

use gpui::{
    App, Bounds, DecorationRun, Hsla, LineLayout, Pixels, Point, ShapedGlyph, ShapedGlyphs,
    ShapedLine, ShapedRun, TextAlign, Window, px,
};

/// The most letters in a piece.
pub(super) const PIECE: usize = 256;

/// A line as it was laid out.
pub(super) struct Row {
    line: ShapedLine,
    colors: Colored,
    /// From the left to the right.
    pieces: Vec<Piece>,
    pub(super) width: Pixels,
}

/// Letters that stand beside each other.
struct Piece {
    from: Pixels,
    to: Pixels,
    /// The run of the line that they are of, and which of its letters they are.
    run: usize,
    letters: Range<usize>,
    /// What is painted, from the first frame on that has them in view: most of a long line never is.
    drawn: OnceCell<(LineLayout, Vec<DecorationRun>)>,
}

/// The parts of a line that have a colour each, one after the other in its text.
pub(super) struct Colored {
    /// Where each ends, and its colour.
    parts: Vec<(usize, Hsla)>,
    /// The one that was asked for the last time, which is most often the one that is asked for next.
    last: Cell<usize>,
}

impl Colored {
    /// Of parts with these lengths, in bytes.
    pub(super) fn of(parts: impl IntoIterator<Item = (usize, Hsla)>) -> Self {
        let ends = parts.into_iter().scan(0, |end, (len, color)| {
            *end += len;
            Some((*end, color))
        });
        Self {
            parts: ends.collect(),
            last: Cell::new(0),
        }
    }

    /// The number of the part that has this byte. What comes after the last one is of that.
    fn at(&self, byte: usize) -> usize {
        let last = self.last.get();
        let begins = last.checked_sub(1).map_or(0, |before| self.parts[before].0);
        let is_same = self.parts.get(last).is_some_and(|(end, _)| byte < *end);
        if is_same && byte >= begins {
            return last;
        }
        let at = self.parts.partition_point(|(end, _)| *end <= byte);
        let at = at.min(self.parts.len().saturating_sub(1));
        self.last.set(at);
        at
    }

    /// The runs of `glyphs` that can be painted at once: the framework goes on to the next colour only
    /// forwards in the text, and the letters of a word from the right go back in it.
    pub(super) fn pieces<'a>(
        &'a self,
        glyphs: &'a [ShapedGlyph],
    ) -> impl Iterator<Item = &'a [ShapedGlyph]> {
        // A part is looked for only where the letters go back.
        let goes_on = move |one: &ShapedGlyph, next: &ShapedGlyph| {
            one.index <= next.index || self.at(one.index) <= self.at(next.index)
        };
        let forwards = glyphs.chunk_by(goes_on);
        forwards.flat_map(|glyphs| glyphs.chunks(PIECE))
    }

    /// The colours of such a run, as the framework reads them: by their lengths from the beginning of the
    /// text on.
    pub(super) fn looks(&self, glyphs: &[ShapedGlyph]) -> Vec<DecorationRun> {
        let (Some(first), Some(last)) = (glyphs.first(), glyphs.last()) else {
            return Vec::new();
        };
        let own = self.parts.get(self.at(first.index)..=self.at(last.index));
        let mut begins = 0;
        let looks = own.unwrap_or_default().iter().map(|(end, color)| {
            let len = end - std::mem::replace(&mut begins, *end);
            DecorationRun {
                len: len as u32,
                color: *color,
                background_color: None,
                underline: None,
                strikethrough: None,
            }
        });
        looks.collect()
    }
}

impl Row {
    /// `line`, which was laid out in one look: to the system each other look begins another text, and a
    /// line of code has thousands.
    pub(super) fn of(line: ShapedLine, colors: Colored) -> Self {
        let mut pieces: Vec<Piece> = Vec::new();
        for (index, run) in line.runs.iter().enumerate() {
            let mut end = 0;
            for glyphs in colors.pieces(&run.glyphs) {
                let Some(first) = glyphs.first() else {
                    continue;
                };
                let begin = end;
                end += glyphs.len();
                let before = pieces.last().map_or(px(0.0), |piece| piece.from);
                let from = before.max(first.position.x);
                if let Some(before) = pieces.last_mut() {
                    before.to = from;
                }
                pieces.push(Piece {
                    from,
                    to: line.width,
                    run: index,
                    letters: begin..end,
                    drawn: OnceCell::new(),
                });
            }
        }
        Self {
            width: line.width,
            line,
            colors,
            pieces,
        }
    }

    /// What is painted of a piece: its letters, each with its place in the line, and their colours.
    fn drawn(&self, piece: &Piece) -> (LineLayout, Vec<DecorationRun>) {
        let (line, run) = (&self.line, &self.line.runs[piece.run]);
        let glyphs = &run.glyphs[piece.letters.clone()];
        let own = ShapedRun {
            font_id: run.font_id,
            glyphs: ShapedGlyphs::from_vec(glyphs.to_vec()),
        };
        let letters = LineLayout {
            font_size: line.font_size,
            width: line.width,
            ascent: line.ascent,
            descent: line.descent,
            runs: vec![own],
            len: line.len,
        };
        (letters, self.colors.looks(glyphs))
    }

    /// How many of its pieces were made to be painted, and how many it has.
    #[cfg(test)]
    pub(super) fn made(&self) -> [usize; 2] {
        let made = self
            .pieces
            .iter()
            .filter(|piece| piece.drawn.get().is_some());
        [made.count(), self.pieces.len()]
    }

    /// Draws the pieces that are in `room`, or cut at a side of it, when the line begins at `origin`.
    pub(super) fn paint(
        &self,
        origin: Point<Pixels>,
        height: Pixels,
        room: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) {
        // A letter may reach a little out of its own place.
        let from = room.left() - height - origin.x;
        let to = room.right() + height - origin.x;
        let first = self.pieces.partition_point(|piece| piece.to <= from);
        let pieces = self.pieces[first..].iter();
        for piece in pieces.take_while(|piece| piece.from < to) {
            let (letters, looks) = piece.drawn.get_or_init(|| self.drawn(piece));
            painted(letters);
            // One that the system cannot draw ends its piece.
            let _ = letters.paint(origin, height, TextAlign::Left, None, looks, window, cx);
        }
    }
}

/// Counts the letters that a frame paints, for the tests.
#[inline]
fn painted(letters: &LineLayout) {
    #[cfg(test)]
    PAINTED.with(|sum| {
        let glyphs = letters.runs.iter().map(|run| run.glyphs.len());
        sum.set(sum.get() + glyphs.sum::<usize>());
    });
    #[cfg(not(test))]
    let _ = letters;
}

#[cfg(test)]
thread_local! {
    pub(super) static PAINTED: Cell<usize> = const { Cell::new(0) };
}
