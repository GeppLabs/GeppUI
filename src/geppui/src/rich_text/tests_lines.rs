//! How a line of code is drawn: its tabs, its order, the signs at its ends, and one that the system
//! cannot lay out.
use std::{borrow::Cow, cell::RefCell, sync::Arc};

use gpui::{
    Bounds, DevicePixels, Font, FontId, FontMetrics, FontRun, GlyphId, LineLayout, NoopTextSystem,
    Pixels, PlatformTextSystem, RenderGlyphParams, Result, Size, TestAppContext, TextRenderingMode,
    px,
};

use super::block::drawn as drawn_block;
use super::code_lines::{drawn, goes_on, signs};
use super::tests_code::{Page, shown};
use super::tests_parts::read;
use super::{Block, Span, code_to_copy};
use crate::testing::ViewTest;

#[test]
fn a_line_that_goes_on_past_an_edge_has_a_sign_there() {
    let signs = |width: f32, at: f32| goes_on(px(width), px(at), px(100.0));
    assert_eq!(signs(100.0, 0.0), [false, false]);
    assert_eq!(signs(107.0, 0.0), [false, true]);
    assert_eq!(signs(107.0, 3.0), [true, true]);
    assert_eq!(signs(107.0, 7.0), [true, false]);
    // A shorter line of the same code, and an empty one.
    assert_eq!(signs(5.0, 50.0), [true, false]);
    assert_eq!(signs(0.0, 50.0), [false, false]);
}

/// A line that was too long for its block looks like more than one: without the signs its rest could be
/// read as a line of the code.
#[test]
fn a_line_that_goes_on_in_another_block_says_so_in_both() {
    let at = |runs_on, index| signs([false; 2], runs_on, index, 3);
    assert_eq!([0, 1, 2].map(|row| at([false; 2], row)), [[false; 2]; 3]);
    let own = [[true, false], [false, false], [false, true]];
    assert_eq!([0, 1, 2].map(|row| at([true; 2], row)), own);
    // One line alone has both, and those of a line that is wider than its place stay.
    assert_eq!(signs([false; 2], [true; 2], 0, 1), [true; 2]);
    assert_eq!(signs([true, false], [false, true], 0, 1), [true; 2]);
}

/// A line of a text without colours, as it is drawn.
fn text(line: &str) -> String {
    drawn(line, &[]).0
}

#[test]
fn a_tab_goes_to_the_next_column_of_four() {
    assert_eq!(text("\ta\tbcd\te"), "    a   bcd e");
    assert_eq!(text("abcd\te"), "abcd    e");
    assert_eq!(text("\u{4e00}\te"), "\u{4e00}  e");
}

/// The words of a line stand in the order in which they are copied. Without the marks a number after a word
/// from the right would be drawn before it.
#[test]
fn a_word_from_the_right_leaves_what_is_beside_it_in_its_place() {
    let marked = |line: &str| text(line).replace('\u{200e}', "|");
    assert_eq!(marked("cp \u{5d0}\u{5d1} 1"), "cp |\u{5d0}\u{5d1}| 1");
    // Two words, with the space between them.
    assert_eq!(marked("\u{5d0} \u{5d1}"), "|\u{5d0}| |\u{5d1}");
    // The marks over a letter, and what joins two, are in the word.
    let word = "\u{5d0}\u{301}\u{5b0}\u{200d}\u{5d1}";
    assert_eq!(marked(&format!("{word}/a")), format!("|{word}|/a"));
    assert_eq!(marked("a\u{301} 1"), "a\u{301} 1");
    // The copy has none of them.
    let blocks = read("```\ncp \u{5d0} 1\n```\n");
    assert_eq!(code_to_copy(&blocks, 0), "cp \u{5d0} 1");
}

thread_local! {
    /// The texts that were laid out.
    static LAID: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// A text system that lays out nothing of a text with a `~`, as one does that failed.
struct Failing(NoopTextSystem);

impl PlatformTextSystem for Failing {
    fn layout_line(&self, text: &str, font_size: Pixels, runs: &[FontRun]) -> LineLayout {
        LAID.with_borrow_mut(|laid| laid.push(text.to_owned()));
        let is_laid = !text.contains('~');
        let line = is_laid.then(|| self.0.layout_line(text, font_size, runs));
        line.unwrap_or_default()
    }
    fn add_fonts(&self, fonts: Vec<Cow<'static, [u8]>>) -> Result<()> {
        self.0.add_fonts(fonts)
    }
    fn all_font_names(&self) -> Vec<String> {
        self.0.all_font_names()
    }
    fn font_id(&self, font: &Font) -> Result<FontId> {
        self.0.font_id(font)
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

fn failing(cx: &TestAppContext) -> TestAppContext {
    TestAppContext::build_with_text_system(
        cx.dispatcher.clone(),
        cx.test_function_name(),
        Arc::new(Failing(NoopTextSystem)),
    )
}

/// Also beside a word of the text around it.
#[gpui::test]
fn the_words_of_a_code_in_a_line_stand_in_the_order_of_the_copy(cx: &mut TestAppContext) {
    let mut cx = failing(cx);
    for (text, laid) in [
        ("Run `cp \u{5d0} 1` now", "Run _cp _\u{5d0}_ 1_ now"),
        ("\u{5d0} `1 cp` \u{5d0} 1", "\u{5d0} _1 cp_ \u{5d0} 1"),
        ("# `\u{5d0}` 1", "__\u{5d0}_ 1"),
        ("\u{5d0} 1", "\u{5d0} 1"),
        ("Run `cp a 1`", "Run cp a 1"),
        // In a link that shows its signs too. Its address begins a line there.
        (
            "[`cp \u{5d0} 1` https://a.example](https://b.example)",
            "[`_cp _\u{5d0}_ 1_` https://a.example]\n(https://b.example)",
        ),
    ] {
        let laid = laid.replace('_', "\u{200e}");
        let block = &read(text)[0];
        let drawn = drawn_block(block);
        assert_eq!(*drawn.text, laid);
        // The looks go with their words, and the code has its marks within.
        let parts = |block: &Block| {
            let words = |span: &Span| block.text[span.range.clone()].replace('\u{200e}', "");
            let part = |span: &Span| (words(span), span.look);
            block.spans.iter().map(part).collect::<Vec<_>>()
        };
        assert_eq!(parts(&drawn), parts(block));
        let codes = drawn.spans.iter().filter(|span| span.look.code);
        for span in codes.filter(|_| laid.contains('\u{200e}')) {
            let code = &drawn.text[span.range.clone()];
            assert!(code.starts_with('\u{200e}') && code.ends_with('\u{200e}'));
        }
        LAID.take();
        let mut view = ViewTest::open(&mut cx, (400.0, 600.0), |_, _| Page::new(false, text));
        let own = LAID.take();
        let mut lines = laid.split('\n');
        assert!(
            lines.all(|line| own.iter().any(|own| own == line)),
            "{text:?}"
        );
        // What is said of it has none of the marks.
        let name = shown(&mut view, "page-0").name.unwrap_or_default();
        assert_eq!(*name, *block.text);
    }
}

#[gpui::test]
fn a_line_that_the_system_does_not_lay_out_has_a_mark(cx: &mut TestAppContext) {
    let mut cx = failing(cx);
    let mut laid = |code: &str| {
        LAID.take();
        let text = format!("```\n{code}\n```\n");
        ViewTest::open(&mut cx, (400.0, 600.0), |_, _| Page::new(false, &text));
        LAID.take()
    };
    let mark = |laid: Vec<String>| laid.iter().any(|text| text == "\u{fffd}");
    assert!(!mark(laid("rm a")));
    assert!(mark(laid("rm a~")));
}
