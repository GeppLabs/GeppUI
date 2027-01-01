//! Lines shaped in a view test, counted where the UI framework hands a line to the
//! platform's text system.
//!
//! The framework keeps the lines of the last frame: a line drawn again unchanged is taken
//! from there and reaches the platform only when its text, size or fonts changed. The count
//! is therefore the shaping work a frame really did, not the lines it drew.
//!
//! The parts of the UI framework used only here, to adapt when it changes them: the
//! platform text system's trait and the test platform's implementation of it, building a
//! test application around a text system, and the test context's dispatcher.
use std::{
    borrow::Cow,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use gpui::{
    Bounds, DevicePixels, Font, FontId, FontMetrics, FontRun, Global, GlyphId, Hsla, LineLayout,
    MissingGlyphSink, NoopTextSystem, Pixels, PlatformTextSystem, RenderGlyphParams, Result, Size,
    TestAppContext, TextRenderingMode, px,
};

use super::ViewTest;

/// The lines the platform's text system shaped for one test application.
#[derive(Clone, Default)]
struct ShapedLines(Arc<AtomicUsize>);

impl Global for ShapedLines {}

/// The test platform's text system (fixed glyph metrics), counting the lines it shapes.
struct CountingTextSystem {
    inner: NoopTextSystem,
    lines: ShapedLines,
    is_uneven: bool,
}

/// Gives each letter of `line` a width of its own, and a smaller one to a letter of Arabic after another one,
/// as where the two join.
fn uneven(text: &str, line: &mut LineLayout) {
    let (mut place, mut before) = (px(0.0), false);
    for run in &mut line.runs {
        for mut glyph in std::mem::take(&mut run.glyphs) {
            let letter = text[glyph.index..].chars().next().unwrap_or(' ');
            let is_arabic = matches!(letter, '\u{620}'..='\u{64a}');
            let part = match before && is_arabic {
                true => 3,
                false => 4 + u32::from(letter) % 5,
            };
            before = is_arabic;
            glyph.position.x = place;
            run.glyphs.push(glyph);
            place += line.font_size * (part as f32 / 10.0);
        }
    }
    line.width = place;
}

impl PlatformTextSystem for CountingTextSystem {
    fn add_fonts(&self, fonts: Vec<Cow<'static, [u8]>>) -> Result<()> {
        self.inner.add_fonts(fonts)
    }

    fn set_missing_glyph_sink(&self, sink: Option<Arc<dyn MissingGlyphSink>>) {
        self.inner.set_missing_glyph_sink(sink);
    }

    fn all_font_names(&self) -> Vec<String> {
        self.inner.all_font_names()
    }

    fn font_id(&self, descriptor: &Font) -> Result<FontId> {
        self.inner.font_id(descriptor)
    }

    fn prewarm_fonts(&self, font_ids: &[FontId]) {
        self.inner.prewarm_fonts(font_ids);
    }

    fn font_metrics(&self, font_id: FontId) -> FontMetrics {
        self.inner.font_metrics(font_id)
    }

    fn typographic_bounds(&self, font_id: FontId, glyph_id: GlyphId) -> Result<Bounds<f32>> {
        self.inner.typographic_bounds(font_id, glyph_id)
    }

    fn advance(&self, font_id: FontId, glyph_id: GlyphId) -> Result<Size<f32>> {
        self.inner.advance(font_id, glyph_id)
    }

    fn glyph_for_char(&self, font_id: FontId, ch: char) -> Option<GlyphId> {
        self.inner.glyph_for_char(font_id, ch)
    }

    fn glyph_raster_bounds(&self, params: &RenderGlyphParams) -> Result<Bounds<DevicePixels>> {
        self.inner.glyph_raster_bounds(params)
    }

    fn rasterize_glyph(
        &self,
        params: &RenderGlyphParams,
        raster_bounds: Bounds<DevicePixels>,
    ) -> Result<(Size<DevicePixels>, Vec<u8>)> {
        self.inner.rasterize_glyph(params, raster_bounds)
    }

    fn layout_line(&self, text: &str, font_size: Pixels, runs: &[FontRun]) -> LineLayout {
        self.lines.0.fetch_add(1, Ordering::Relaxed);
        let mut line = self.inner.layout_line(text, font_size, runs);
        if self.is_uneven {
            uneven(text, &mut line);
        }
        line
    }

    fn recommended_rendering_mode(&self, font_id: FontId, font_size: Pixels) -> TextRenderingMode {
        self.inner.recommended_rendering_mode(font_id, font_size)
    }

    fn glyph_dilation_for_color(&self, color: Hsla) -> u8 {
        self.inner.glyph_dilation_for_color(color)
    }
}

/// A test application that counts the lines it shapes, for [`ViewTest::shaped_lines`]. It
/// runs on the executor of `cx` (the context a view test receives), so the kit's time
/// and tasks work as in any view test; it is an application of its own, with the same text
/// metrics, and shares no entity, global or window with `cx`. Tasks and timers are those of
/// the one executor, so [`ViewTest::assert_quiet`] and [`ViewTest::fire_timers`] see both
/// applications'; open every window of a test in one application. It ends when the view
/// test is dropped, without being told to quit: what a view does when the application quits
/// does not run.
///
/// ```text
/// #[gpui::test]
/// fn a_keystroke_shapes_one_line(cx: &mut gpui::TestAppContext) {
///     let mut view = ViewTest::open(&mut counted(cx), (320.0, 200.0), |_, cx| Notes::new(cx));
///     view.click("notes");
///     let before = view.shaped_lines();
///     view.type_text("a");
///     assert_eq!(view.shaped_lines() - before, 1);
/// }
/// ```
pub fn counted(cx: &TestAppContext) -> TestAppContext {
    counting(cx, false)
}

fn counting(cx: &TestAppContext, is_uneven: bool) -> TestAppContext {
    let lines = ShapedLines::default();
    let text_system = Arc::new(CountingTextSystem {
        inner: NoopTextSystem,
        lines: lines.clone(),
        is_uneven,
    });
    let mut counted = TestAppContext::build_with_text_system(
        cx.dispatcher.clone(),
        cx.test_function_name(),
        text_system,
    );
    counted.set_global(lines);
    counted
}

impl<V: 'static> ViewTest<V> {
    /// The lines the platform's text system shaped since the application started: each line
    /// the framework did not hold from the frame before (a new line, or one whose text, size,
    /// fonts or width changed), and each single character whose width the framework asks the
    /// platform for directly. A line drawn again unchanged counts nothing, and neither does
    /// a line the framework already holds because another one with the same text, size and
    /// fonts was shaped: a view that asks again for every line it has shows nothing here,
    /// and lines that repeat are shaped once. Compare two readings to count the work of a
    /// step, which may draw more than one frame.
    ///
    /// Panics unless the view was opened in an application made by [`counted`]. The test
    /// text system gives fixed glyph metrics: this counts shaping, it does not time it.
    #[track_caller]
    pub fn shaped_lines(&self) -> usize {
        self.cx
            .try_read_global(|lines: &ShapedLines, _| lines.0.load(Ordering::Relaxed))
            .expect("shaped lines are counted in an application made by `testing::counted`")
    }
}

/// [`counted`] with a font whose letters are not all as wide, and one of Arabic narrower after another.
#[cfg(test)]
pub(crate) fn counted_uneven(cx: &TestAppContext) -> TestAppContext {
    counting(cx, true)
}
