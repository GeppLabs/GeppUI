//! A text on one line that is cut where its place ends, where the framework cuts it, without laying
//! it out again: the whole line is there, and the letters of it that fit are drawn with a sign after
//! them.
//!
//! The sign stands where the first letter that it takes the place of stood. Where a font moves some
//! letters closer to each other, the framework may put it a pixel or two beside that, in a text to
//! read. On Windows it only does so for a font that is asked to (`kern`).
use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    App, Bounds, DecorationRun, Font, LineLayout, Pixels, ShapedGlyph, ShapedRun, SharedString,
    Size, TextRun, TruncateFrom, Window, WrappedLineLayout, point, px, size,
};

/// How a line looks, and the sign that ends it where it is cut.
#[derive(Clone, PartialEq)]
pub(super) struct Look {
    pub text: SharedString,
    pub runs: Vec<TextRun>,
    /// The font that says how wide a letter is where the line is cut.
    pub font: Font,
    pub sign: SharedString,
    pub font_size: Pixels,
    pub line_height: Pixels,
}

/// A text laid out on one line.
pub(super) struct Line {
    look: Look,
    whole: Arc<WrappedLineLayout>,
    colors: Box<[DecorationRun]>,
    /// Whether all of it, and its sign, has the ascent and the descent of one font.
    is_even: bool,
    sign: OnceCell<Arc<LineLayout>>,
    asked: Cell<[Asked; ASKED]>,
    /// How it was cut last. One place is asked for at a time, but for the widths that are tried.
    cut: RefCell<Option<(Pixels, Rc<Part>)>>,
}

/// A width that the layout asked about, and the one that the line said it takes there.
type Asked = (Pixels, Pixels);
/// How many of those are known, the last ones: a layout asks about two or three.
const ASKED: usize = 4;

/// What is drawn of a line that is cut.
struct Part {
    /// How many bytes of the text it shows.
    shows: usize,
    line: Arc<LineLayout>,
    /// Its colors, where they are not those of the whole line.
    colors: Option<Box<[DecorationRun]>>,
}

impl Look {
    /// All of the text on one line, as the framework lays it out. It has the one that somebody holds,
    /// unless a font was added since.
    pub(super) fn whole(&self, window: &Window) -> Option<Arc<WrappedLineLayout>> {
        let system = window.text_system();
        let lines = system.shape_text(self.text.clone(), self.font_size, &self.runs, None, None);
        lines.ok()?.first().map(|line| (**line).clone())
    }

    /// The looks of the first `shows` bytes and the sign, which has those of what it stands for.
    fn cut(&self, shows: usize) -> Vec<TextRun> {
        let (mut runs, mut start) = (Vec::new(), 0);
        for run in &self.runs {
            let end = start + run.len;
            let is_last = shows < end;
            let sign = if is_last { self.sign.len() } else { 0 };
            runs.push(TextRun {
                len: end.min(shows) - start + sign,
                ..run.clone()
            });
            if is_last {
                break;
            }
            start = end;
        }
        runs
    }
}

/// What is drawn of `runs` besides their letters. Neighbours that look the same are one: a line under
/// both goes on from one to the other.
fn colors(runs: &[TextRun]) -> Box<[DecorationRun]> {
    let mut colors: Vec<DecorationRun> = Vec::new();
    for run in runs.iter().filter(|run| run.len > 0) {
        let len = u32::try_from(run.len).unwrap_or(u32::MAX);
        if let Some(last) = colors.last_mut()
            && last.color == run.color
            && last.background_color == run.background_color
            && last.underline == run.underline
            && last.strikethrough == run.strikethrough
        {
            last.len = last.len.saturating_add(len);
            continue;
        }
        colors.push(DecorationRun {
            len,
            color: run.color,
            background_color: run.background_color,
            underline: run.underline,
            strikethrough: run.strikethrough,
        });
    }
    colors.into_boxed_slice()
}

impl Line {
    pub(super) fn new(look: Look, whole: Arc<WrappedLineLayout>) -> Self {
        let mut fonts = look.runs.iter().map(|run| &run.font);
        let mut drawn = whole.runs().iter().map(|run| run.font_id);
        let (font, id) = (fonts.next(), drawn.next());
        Self {
            is_even: fonts.all(|own| Some(own) == font) && drawn.all(|own| Some(own) == id),
            colors: colors(&look.runs),
            look,
            whole,
            sign: OnceCell::new(),
            asked: Cell::default(),
            cut: RefCell::default(),
        }
    }

    /// Whether this is what a text of that look is drawn as.
    pub(super) fn is(&self, look: &Look, whole: &Arc<WrappedLineLayout>) -> bool {
        Arc::ptr_eq(&self.whole, whole) && self.look == *look
    }

    /// The room that it takes where there is so much for it; as much as it needs where nobody says.
    pub(super) fn size(&self, width: Option<Pixels>, window: &Window) -> Size<Pixels> {
        #[cfg(test)]
        super::tests::SIZES.with(|asked| asked.set(asked.get() + 1));
        let cut = width.and_then(|width| self.cut(width, window));
        let taken = cut.map_or(self.whole.width(), |cut| cut.line.width).ceil();
        if let Some(width) = width {
            let [first, second, third, _] = self.asked.get();
            self.asked.set([(width, taken), first, second, third]);
        }
        size(taken, self.look.line_height)
    }

    /// The width that the layout asked about for a place that is `width` wide on the screen, where
    /// its sides are on whole pixels. That is the last one near it: should the layout go by one that it
    /// asked about before, and ask about another within a pixel of it besides, the line may be cut a
    /// letter earlier or later.
    fn asked(&self, width: Pixels) -> Pixels {
        let near = |one: Pixels| (one - width).abs() < px(1.0);
        let asked = self.asked.get().into_iter();
        let mut made = asked.filter(|(own, taken)| near(*own) || near(*taken));
        made.next().map_or(width, |(own, _)| own)
    }

    /// What is drawn of it in a place of `width`; none where it fits.
    fn cut(&self, width: Pixels, window: &Window) -> Option<Rc<Part>> {
        if self.whole.width() <= width {
            return None;
        }
        let mut last = self.cut.borrow_mut();
        if let Some((_, part)) = last.as_ref().filter(|(own, _)| *own == width) {
            return Some(part.clone());
        }
        let Look {
            text,
            font,
            sign,
            font_size,
            ..
        } = &self.look;
        // It goes by the widths that the letters have alone, so it may find that all of them fit.
        let mut letters = window.text_system().line_wrapper(font.clone(), *font_size);
        let goes = letters.truncation_range(text, width, sign, TruncateFrom::End);
        let shows = goes.map_or(text.len(), |goes| goes.start);
        let same = last.take().filter(|(_, part)| part.shows == shows);
        let part = same.map_or_else(|| Rc::new(self.part(shows, window)), |(_, part)| part);
        *last = Some((width, part.clone()));
        Some(part)
    }

    /// The first `shows` bytes and the sign.
    fn part(&self, shows: usize, window: &Window) -> Part {
        let whole = &self.whole.unwrapped_layout;
        let of_the_line = |line| Part {
            shows,
            line,
            colors: None,
        };
        if shows == self.look.text.len() {
            return of_the_line(whole.clone());
        }
        if let Some(end) = self.ends(shows) {
            let sign = self.sign(window);
            return of_the_line(Arc::new(joined(whole, (shows, end), &sign)));
        }
        // What is left of a line in several fonts may be less high, and a letter that is drawn as
        // one with the next has another shape without it.
        let look = Look {
            text: format!("{}{}", &self.look.text[..shows], self.look.sign).into(),
            runs: self.look.cut(shows),
            ..self.look.clone()
        };
        let line = look.whole(window);
        Part {
            shows,
            line: line.map_or_else(Arc::default, |line| line.unwrapped_layout.clone()),
            colors: Some(colors(&look.runs)),
        }
    }

    /// Where the letters of the first `shows` bytes end, if the line can be parted there.
    fn ends(&self, shows: usize) -> Option<Pixels> {
        if !self.is_even {
            return None;
        }
        let runs = self.whole.runs().iter();
        let mut glyphs = runs.flat_map(|run| run.glyphs.iter());
        let next = glyphs.find(|glyph| glyph.index >= shows)?;
        (next.index == shows).then_some(next.position.x)
    }

    fn sign(&self, window: &Window) -> Arc<LineLayout> {
        let Look {
            runs,
            sign,
            font_size,
            ..
        } = &self.look;
        let laid = self.sign.get_or_init(|| {
            let run = runs.first().map(|run| TextRun {
                len: sign.len(),
                ..run.clone()
            });
            let system = window.text_system();
            system.layout_line(sign, *font_size, run.as_slice(), None)
        });
        laid.clone()
    }

    /// Draws it in its place, `bounds`.
    pub(super) fn paint(&self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        let room = bounds.size.width;
        let cut = self.cut(self.asked(room), window);
        let (line, colors) = match &cut {
            Some(cut) => (&*cut.line, cut.colors.as_ref().unwrap_or(&self.colors)),
            None => (&*self.whole.unwrapped_layout, &self.colors),
        };
        let (at, align) = (bounds.origin, window.text_style().text_align);
        let height = self.look.line_height;
        // A glyph that cannot be drawn ends its line.
        let _ = line.paint_background(at, height, align, Some(room), colors, window, cx);
        let _ = line.paint(at, height, align, Some(room), colors, window, cx);
    }
}

/// The letters of the first `shows` bytes of `whole`, which end at `end`, and the sign after them.
/// The line has no letter that is written from the right, so its letters go on as its text does.
fn joined(whole: &LineLayout, (shows, end): (usize, Pixels), sign: &LineLayout) -> LineLayout {
    let mut runs = Vec::new();
    for run in &whole.runs {
        let glyphs = run.glyphs.iter().take_while(|glyph| glyph.index < shows);
        runs.push(ShapedRun {
            font_id: run.font_id,
            glyphs: glyphs.cloned().collect(),
        });
    }
    runs.retain(|run| !run.glyphs.is_empty());
    runs.extend(sign.runs.iter().map(|run| {
        // All of the sign is at the byte that it stands for, and has its color.
        let glyphs = run.glyphs.iter().map(|glyph| ShapedGlyph {
            index: shows,
            position: point(glyph.position.x + end, glyph.position.y),
            ..glyph.clone()
        });
        ShapedRun {
            font_id: run.font_id,
            glyphs: glyphs.collect(),
        }
    }));
    // Where nothing else is drawn the line is as high as its sign.
    let (ascent, descent) = if shows == 0 {
        (sign.ascent, sign.descent)
    } else {
        (
            whole.ascent.max(sign.ascent),
            whole.descent.max(sign.descent),
        )
    };
    LineLayout {
        font_size: whole.font_size,
        width: end + sign.width,
        ascent,
        descent,
        runs,
        len: shows + sign.len,
    }
}

#[cfg(test)]
mod tests;
