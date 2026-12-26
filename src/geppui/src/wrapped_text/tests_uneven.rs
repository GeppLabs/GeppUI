//! Where a text goes on to the next line when its letters are not all as wide as each other: in two
//! fonts, or in a form that a letter has only where its line ends.
use std::{
    borrow::Cow,
    cell::{Cell, RefCell},
    sync::Arc,
};

use gpui::{
    Bounds, Context, DevicePixels, Font, FontId, FontMetrics, FontRun, GlyphId, IndentAdjustment,
    IntoElement, LineFragment, LineLayout, NoopTextSystem, ParentElement, Pixels,
    PlatformTextSystem, Render, RenderGlyphParams, Result, ShapedGlyph, ShapedRun, Size, Styled,
    TestAppContext, TextRenderingMode, Window, div, font, point, px,
};

use super::tests::{LOOKS, WORDS, run, shape};
use super::{End, LONG, breaks::kind, wrapped_text};
use crate::testing::ViewTest;

/// The font whose letters are twelve pixels wide at the size of these tests; in any other one they
/// are six.
const WIDE: &str = "wide";
/// A letter that takes four times its room where a text ends with it.
const LAST: char = '\u{639}';
/// A letter that fills a line of thirteen letters where a text ends with it.
const FILLS: char = '\u{5e3}';

thread_local! {
    /// What was laid out in one piece.
    static LAID: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// The text system of the tests, with two fonts. A text with a right-to-left letter is painted from
/// its end to its beginning.
struct Uneven(NoopTextSystem);

impl PlatformTextSystem for Uneven {
    fn font_id(&self, font: &Font) -> Result<FontId> {
        Ok(FontId(if font.family == WIDE { 2 } else { 1 }))
    }

    fn layout_line(&self, text: &str, font_size: Pixels, runs: &[FontRun]) -> LineLayout {
        LAID.with_borrow_mut(|laid| laid.push(text.to_owned()));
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

fn uneven(cx: &TestAppContext) -> TestAppContext {
    TestAppContext::build_with_text_system(
        cx.dispatcher.clone(),
        cx.test_function_name(),
        Arc::new(Uneven(NoopTextSystem)),
    )
}

fn column(cx: &TestAppContext, texts: Vec<String>) -> ViewTest<Column> {
    ViewTest::open(&mut uneven(cx), (600.0, 400.0), |_, _| Column(texts))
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

/// Of some scripts a text can have thousands of different letters.
#[gpui::test]
fn a_letter_is_not_laid_out_for_itself(cx: &mut TestAppContext) {
    let mut view = column(cx, Vec::new());
    for first in SCRIPTS.map(|(first, _)| first) {
        let letters: String = (first..first + 500).filter_map(char::from_u32).collect();
        let text = format!("\u{5d0}{letters}");
        LAID.take();
        let (lines, _) = lines(&mut view, &text, 2, ["any", "any"], 72.0);
        let alone = |text: &&String| text.chars().count() == 1;
        assert!(LAID.take().iter().filter(alone).count() < 10, "{first:x}");
        assert_eq!(lines.concat(), text);
    }
}

/// Each width begins with the text in one piece, which is the most of the work for a long one.
#[gpui::test]
fn a_text_is_laid_out_in_one_piece_once(cx: &mut TestAppContext) {
    let mut view = column(cx, Vec::new());
    let shape = shape(WORDS, vec![run(WORDS.len(), "any")]);
    for (width, times) in [(60.0, 1), (72.0, 0), (54.0, 0)] {
        LAID.take();
        view.update(|_, window, _| shape.measure(Some(px(width)), window));
        let whole = LAID.take().iter().filter(|text| *text == WORDS).count();
        assert_eq!(whole, times, "{width}");
        // The text system forgets what two frames did not ask for.
        for _ in 0..2 {
            view.update(|_, _, cx| cx.notify());
            view.settle();
        }
    }
}

/// The scripts of which one letter stands for each other one, by their first and last letters.
const SCRIPTS: [(u32, u32); 7] = [
    (0x3400, 0x4dbf),
    (0x4e00, 0x9fff),
    (0xac00, 0xd7a3),
    (0x13460, 0x143fa),
    (0x17000, 0x187f7),
    (0x18800, 0x18aff),
    // With U+2FFFE, which is no letter.
    (0x20000, 0x3fffd),
];

/// Sentences as people write them, a line of code and a mixture.
const TEXTS: [&str; 9] = [
    concat!(
        "N\u{e3}o foi poss\u{ed}vel abrir \u{201c}relat\u{f3}rio-final (2).txt\u{201d}; tente",
        " de novo.",
    ),
    "let total = path/to/file.rs:12 + (a_b ?? 0) / 3; // ok",
    concat!(
        "\u{8bf7}\u{5728}\u{4fdd}\u{5b58}\u{4e4b}\u{524d}\u{68c0}\u{67e5}\u{6587}\u{4ef6}",
        "\u{ff0c}\u{7136}\u{540e}\u{518d}\u{8bd5}\u{4e00}\u{6b21}\u{3002}\u{6587}\u{4ef6}",
        "\u{ff08}\u{7b2c}\u{4e8c}\u{4efd}\u{ff09}\u{6ca1}\u{6709}\u{6539}\u{53d8}\u{3002}",
    ),
    concat!(
        "\u{30d5}\u{30a1}\u{30a4}\u{30eb}\u{3092}\u{4fdd}\u{5b58}\u{3059}\u{308b}\u{524d}",
        "\u{306b}\u{3001}\u{3082}\u{3046}\u{4e00}\u{5ea6}\u{78ba}\u{8a8d}\u{3057}\u{3066}",
        "\u{304f}\u{3060}\u{3055}\u{3044}\u{3002}\u{300c}\u{306f}\u{3044}\u{300d}\u{3092}",
        "\u{9078}\u{3076}\u{3068}\u{3001}\u{7d9a}\u{304d}\u{307e}\u{3059}\u{3002}",
    ),
    concat!(
        "\u{d30c}\u{c77c}\u{c744} \u{c800}\u{c7a5}\u{d558}\u{ae30} \u{c804}\u{c5d0} \u{b2e4}",
        "\u{c2dc} \u{d655}\u{c778}\u{d574} \u{c8fc}\u{c138}\u{c694}. 3\u{ac1c}\u{c758} ",
        "\u{d30c}\u{c77c}\u{c774} \u{b0a8}\u{c544} \u{c788}\u{c2b5}\u{b2c8}\u{b2e4}.",
    ),
    concat!(
        "\u{5dc}\u{5d0} \u{5dc}\u{5de}\u{5d7}\u{5d5}\u{5e7} \u{5d0}\u{5ea} \u{5d4}\u{5e7}",
        "\u{5d5}\u{5d1}\u{5e5} (12) \u{5dc}\u{5e4}\u{5e0}\u{5d9} \u{5d4}\u{5d2}\u{5d9}\u{5d1}",
        "\u{5d5}\u{5d9}.",
    ),
    concat!(
        "\u{644}\u{627} \u{62a}\u{62d}\u{630}\u{641} \u{647}\u{630}\u{627} \u{627}\u{644}",
        "\u{645}\u{644}\u{641} \u{642}\u{628}\u{644} \u{62d}\u{641}\u{638}\u{647}\u{60c} ",
        "\u{645}\u{646} \u{641}\u{636}\u{644}\u{643}.",
    ),
    concat!(
        "ok \u{1f469}\u{200d}\u{1f680}\u{1f1e7}\u{1f1f7} \u{2764}\u{fe0f}\u{1f44d}\u{1f3fd}! ",
        "\u{1f600}\u{1f601}\u{1f602} a\u{1f603}b",
    ),
    concat!(
        "Abrir \u{6587}\u{4ef6} \u{5e7}\u{5d5}\u{5d1}\u{5e5}.txt 12 \u{d30c}\u{c77c} ",
        "\u{1f44d} (\u{30c6}\u{30b9}\u{30c8})\u{ff1b}\u{20021}\u{20022} e\u{301}\u{4e2d}1",
        "\u{6587}-\u{5b57}",
    ),
];

/// Where the framework ends the lines of `text` in a place of `width`.
fn theirs(window: &Window, text: &str, width: Pixels) -> Vec<usize> {
    let system = window.text_system();
    let mut wrapper = system.line_wrapper(font("any"), px(10.0));
    let text = [LineFragment::text(text)];
    let places = wrapper.wrap_line(&text, width, IndentAdjustment::NoIndent);
    places.map(|place| place.ix).collect()
}

/// In this text system each of these letters is as wide as the others, so both count the same. The
/// framework is asked for one line after another, as a line is cut here.
#[gpui::test]
fn each_line_ends_where_the_framework_ends_it(cx: &mut TestAppContext) {
    let mut view = column(cx, Vec::new());
    for text in TEXTS {
        let first = text.chars().next().map_or(0, char::len_utf8);
        for cells in 1..=30 {
            let width = cells as f32 * 6.0;
            let (cut, _) = lines(&mut view, text, first, ["any", "any"], width);
            let mut at = 0;
            let ends = cut.iter().map(|line| {
                at += line.len();
                at
            });
            let (mut expected, mut start) = (Vec::new(), 0);
            view.update(|_, window, _| {
                while let Some(place) = theirs(window, &text[start..], px(width)).first() {
                    start += place;
                    expected.push(start);
                }
            });
            expected.push(text.len());
            assert_eq!(ends.collect::<Vec<_>>(), expected, "{cut:?} at {cells}");
        }
    }
}

/// The same for every letter of these scripts, beside letters, digits and signs of other kinds.
#[gpui::test]
fn a_letter_stands_only_for_those_of_its_kind(cx: &mut TestAppContext) {
    let mut view = column(cx, Vec::new());
    for (first, last) in SCRIPTS {
        let step = if first == 0x20000 { 7 } else { 1 };
        let letters: Vec<char> = (first..=last)
            .step_by(step)
            .filter_map(char::from_u32)
            .collect();
        for some in letters.chunks(200) {
            let mut text = String::new();
            for c in some {
                text.extend([
                    *c, 'a', *c, *c, '\u{3002}', *c, '(', *c, ')', '1', *c, '\u{1161}',
                ]);
                text.extend([*c, '\u{11a8}', *c, '-', *c, ' ', *c, '\u{301}', '\u{1f600}']);
            }
            let kinds: String = text.chars().map(kind).collect();
            view.update(|_, window, _| {
                for cells in [1, 2, 3, 5] {
                    let width = px(cells as f32 * 6.0);
                    let own = theirs(window, &text, width);
                    assert_eq!(theirs(window, &kinds, width), own, "{:x}", some[0] as u32);
                }
            });
        }
    }
}

struct Titled(String);

impl Render for Titled {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        crate::dialog("dialog", self.0.clone())
    }
}

/// The framework lays a title out in one piece. In lines of their own, the first one of a title
/// that is too long is its beginning, and the last one has the sign for the rest.
#[gpui::test]
fn a_shortened_title_begins_on_its_first_line(cx: &mut TestAppContext) {
    let title = [WORDS; 20].join(" ");
    LAID.take();
    let page = Titled(title.clone());
    ViewTest::open(&mut uneven(cx), (600.0, 400.0), |_, _| page).settle();
    let laid = LAID.take();
    let line = |line: &&String| (10..60).contains(&line.chars().count());
    let lines: Vec<_> = laid.iter().filter(line).collect();
    assert!(
        lines.iter().any(|line| title.starts_with(*line)),
        "{laid:?}"
    );
    assert!(
        lines.iter().any(|line| line.ends_with('\u{2026}')),
        "{laid:?}"
    );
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
