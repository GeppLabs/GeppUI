//! Where a text goes on to the next line when its letters are not all as wide as each other: in two
//! fonts, or in a form that a letter has only where its line ends.
use std::{borrow::Cow, cell::Cell, sync::Arc};

use gpui::{
    Bounds, Context, DevicePixels, Font, FontId, FontMetrics, FontRun, GlyphId, IntoElement,
    LineLayout, NoopTextSystem, ParentElement, Pixels, PlatformTextSystem, Render,
    RenderGlyphParams, Result, ShapedGlyph, ShapedRun, Size, Styled, TestAppContext,
    TextRenderingMode, Window, div, point, px,
};

use super::tests::{LOOKS, WORDS, run, shape};
use super::{End, LONG, wrapped_text};
use crate::testing::ViewTest;

/// The font whose letters are twelve pixels wide at the size of these tests; in any other one they
/// are six.
const WIDE: &str = "wide";
/// A letter that takes four times its room where a text ends with it.
const LAST: char = '\u{639}';
/// A letter that fills a line of thirteen letters where a text ends with it.
const FILLS: char = '\u{5e3}';

/// The text system of the tests, with two fonts. A text with a right-to-left letter is painted from
/// its end to its beginning.
struct Uneven(NoopTextSystem);

impl PlatformTextSystem for Uneven {
    fn font_id(&self, font: &Font) -> Result<FontId> {
        Ok(FontId(if font.family == WIDE { 2 } else { 1 }))
    }

    fn layout_line(&self, text: &str, font_size: Pixels, runs: &[FontRun]) -> LineLayout {
        let cell = font_size * 0.6;
        let (mut run, mut end) = (0, runs.first().map_or(0, |run| run.len));
        let mut letters = Vec::new();
        for (index, _) in text.char_indices() {
            while index >= end && run + 1 < runs.len() {
                run += 1;
                end += runs[run].len;
            }
            let wide = runs.get(run).is_some_and(|run| run.font_id == FontId(2));
            letters.push((index, cell * if wide { 2.0 } else { 1.0 }));
        }
        let words = text.trim_end();
        if words.ends_with(LAST) && words.chars().count() > 1 {
            letters[words.chars().count() - 1].1 += cell * 3.0;
        }
        let count = letters.len();
        if words.ends_with(FILLS) && words.chars().count() > 1 {
            letters[count - 1].1 += cell * 13_usize.saturating_sub(count) as f32;
        }
        if text.contains(super::turns) {
            letters.reverse();
        }
        let mut x = px(0.0);
        let glyphs = letters.into_iter().map(|(index, width)| {
            let position = point(x, px(0.0));
            x += width;
            ShapedGlyph {
                id: GlyphId(1),
                position,
                index,
                is_emoji: false,
            }
        });
        let glyphs = glyphs.collect();
        LineLayout {
            width: x,
            runs: vec![ShapedRun {
                font_id: FontId(1),
                glyphs,
            }],
            ..self.0.layout_line(text, font_size, runs)
        }
    }

    fn add_fonts(&self, fonts: Vec<Cow<'static, [u8]>>) -> Result<()> {
        self.0.add_fonts(fonts)
    }

    fn all_font_names(&self) -> Vec<String> {
        self.0.all_font_names()
    }

    fn font_metrics(&self, font: FontId) -> FontMetrics {
        self.0.font_metrics(font)
    }

    fn typographic_bounds(&self, font: FontId, glyph: GlyphId) -> Result<Bounds<f32>> {
        self.0.typographic_bounds(font, glyph)
    }

    fn advance(&self, font: FontId, glyph: GlyphId) -> Result<Size<f32>> {
        self.0.advance(font, glyph)
    }

    fn glyph_for_char(&self, font: FontId, c: char) -> Option<GlyphId> {
        self.0.glyph_for_char(font, c)
    }

    fn glyph_raster_bounds(&self, glyph: &RenderGlyphParams) -> Result<Bounds<DevicePixels>> {
        self.0.glyph_raster_bounds(glyph)
    }

    fn rasterize_glyph(
        &self,
        glyph: &RenderGlyphParams,
        bounds: Bounds<DevicePixels>,
    ) -> Result<(Size<DevicePixels>, Vec<u8>)> {
        self.0.rasterize_glyph(glyph, bounds)
    }

    fn recommended_rendering_mode(&self, font: FontId, size: Pixels) -> TextRenderingMode {
        self.0.recommended_rendering_mode(font, size)
    }
}

/// Texts one below the other, made in one place of the program.
struct Column(Vec<String>);

impl Render for Column {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let texts = self.0.iter().enumerate();
        let named = texts.map(|(at, text)| wrapped_text(text.clone()).id(("text", at)));
        div()
            .text_size(px(10.0))
            .children(named.map(|text| div().child(text)))
    }
}

fn column(cx: &TestAppContext, texts: Vec<String>) -> ViewTest<Column> {
    let mut cx = TestAppContext::build_with_text_system(
        cx.dispatcher.clone(),
        cx.test_function_name(),
        Arc::new(Uneven(NoopTextSystem)),
    );
    ViewTest::open(&mut cx, (600.0, 400.0), |_, _| Column(texts))
}

/// The lines of `text` for a place of `width`, each with its own width. The font of the part up to
/// `at` is the first one, and that of the rest the second.
fn lines(
    view: &mut ViewTest<Column>,
    text: &str,
    at: usize,
    fonts: [&'static str; 2],
    width: f32,
) -> (Vec<String>, Vec<f32>) {
    let runs = vec![run(at, fonts[0]), run(text.len() - at, fonts[1])];
    let shape = shape(text, runs);
    view.update(|_, window, _| {
        let lines = shape.cut_lines(Some(px(width)), window.text_system());
        let texts = lines.iter().map(|line| line.text.to_string()).collect();
        let widths = lines.iter().map(|line| f32::from(line.width())).collect();
        (texts, widths)
    })
}

/// The first font is that of a commit's number or of the words before a code, and most of the text
/// is in the other one.
#[gpui::test]
fn each_letter_counts_with_the_width_of_its_own_font(cx: &mut TestAppContext) {
    let mut view = column(cx, Vec::new());
    let words: Vec<&str> = WORDS.split_inclusive(' ').collect();
    let two = words[..2].concat().len();
    // Twelve letters of the narrow font have room, or six of the wide one.
    let (cut, widths) = lines(&mut view, WORDS, two, ["narrow", WIDE], 72.0);
    let expected = [
        words[..2].concat(),
        words[2].into(),
        words[3].into(),
        words[4].into(),
    ];
    assert_eq!(cut, expected);
    assert_eq!(widths, [54.0, 36.0, 72.0, 36.0]);
    // Nor is a line shorter than it could be.
    let (cut, widths) = lines(&mut view, WORDS, two, [WIDE, "narrow"], 72.0);
    let expected = [words[0].into(), words[1].into(), words[2..].concat()];
    assert_eq!(cut, expected);
    assert_eq!(widths, [36.0, 72.0, 72.0]);
}

#[gpui::test]
fn a_line_that_came_out_wider_than_its_place_is_cut_again(cx: &mut TestAppContext) {
    let mut view = column(cx, Vec::new());
    let word = format!("\u{628}\u{628}\u{628}\u{628}{LAST} ");
    let text = word.repeat(4);
    // Two words have room as they are in the whole text, and one with its last letter at the end.
    let (cut, widths) = lines(&mut view, &text, word.len(), ["any", "any"], 72.0);
    assert_eq!(cut, [&*word; 4]);
    assert_eq!(widths, [54.0; 4]);
    // Where a letter has no room at all the text is there, and it ends.
    for width in [0.0, 3.0] {
        let (cut, _) = lines(&mut view, &text, word.len(), ["any", "any"], width);
        assert_eq!(cut.concat(), text);
    }
    // Where a narrower place does not help, the lines are as long as they were.
    let word = format!("\u{628}\u{628}\u{628}{FILLS} ");
    let (cut, widths) = lines(&mut view, &word.repeat(4), word.len(), ["any", "any"], 72.0);
    assert_eq!(cut, [word.repeat(2), word.repeat(2)]);
    assert_eq!(widths, [78.0; 2]);
}

/// Two emojis with U+200D between them are one sign, and so are many. No line ends inside one, so
/// one that is wider than its place leaves it, and nothing else does.
#[gpui::test]
fn a_sign_that_is_wider_than_its_place_leaves_the_other_lines_as_they_are(cx: &mut TestAppContext) {
    let mut view = column(cx, Vec::new());
    let word = format!("\u{628}\u{628}\u{628}\u{628}{LAST} ");
    let (before, after) = (word.repeat(3), format!(" {}", word.repeat(3)));
    // One sign of 24 characters, twice the place, and one of more than the wrapper sees at first.
    for signs in [12, 300] {
        let sign = "\u{1f600}\u{200d}".repeat(signs);
        let text = format!("{before}{sign}{after}");
        let mut cut = |text: &str| lines(&mut view, text, word.len(), ["any", "any"], 72.0);
        let (lines, widths) = cut(&text);
        let expected = [cut(&before).0, vec![sign.clone()], cut(&after).0].concat();
        assert_eq!(lines, expected);
        for (line, width) in lines.iter().zip(widths) {
            assert!(width <= 72.0 || *line == sign, "{line:?}: {width}");
        }
    }
}

/// The framework, which shortens such a text, counts with the first font alone. What is left can
/// be less than there is room for, but it has the sign, and nothing is out of its place.
#[gpui::test]
fn a_text_of_two_fonts_has_no_more_lines_than_it_may(cx: &mut TestAppContext) {
    let mut view = column(cx, Vec::new());
    let text = WORDS.repeat(4);
    let mut shape = shape(&text, vec![run(3, "narrow"), run(text.len() - 3, WIDE)]);
    let (lines, sign) = (2, "...".into());
    shape.end = Some(End { lines, sign });
    let lines: Vec<String> = view.update(|_, window, _| {
        let lines = shape.cut_lines(Some(px(120.0)), window.text_system());
        assert!(lines.iter().all(|line| line.width() <= px(120.0)));
        lines.iter().map(|line| line.text.to_string()).collect()
    });
    assert!((1..=2).contains(&lines.len()), "{lines:?}");
    let shown = lines.concat();
    let words = shown.strip_suffix("...").expect("the sign");
    assert!(words.len() > 3 && text.starts_with(words), "{lines:?}");
}

/// Each of them finds what was kept of it, not what was kept of the one before.
#[gpui::test]
fn texts_of_one_place_are_kept_by_their_names(cx: &mut TestAppContext) {
    let texts = ["1 ", "2 ", "3 "].map(|at| at.to_owned() + &WORDS.repeat(LONG));
    let mut view = column(cx, texts.to_vec());
    let before = LOOKS.with(Cell::get);
    view.update(|_, _, cx| cx.notify());
    view.settle();
    assert_eq!(LOOKS.with(Cell::get), before);
}
