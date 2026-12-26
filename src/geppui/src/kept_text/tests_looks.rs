//! What is painted of a held text, beside the framework's own: which letters, where, on which line
//! and in which colors. The text system here has letters of several widths, two that are drawn as
//! one, and fonts of several heights.
use std::{borrow::Cow, cell::RefCell, sync::Arc};

use gpui::{
    AnyElement, Bounds, Context, DevicePixels, Font, FontId, FontMetrics, FontRun, GlyphId,
    IntoElement, LineLayout, NoopTextSystem, ParentElement, Pixels, PlatformTextSystem, Render,
    RenderGlyphParams, Result, ShapedGlyph, ShapedRun, SharedString, Size, Styled, StyledText,
    TestAppContext, TextAlign, TextOverflow, TextRenderingMode, TextRun, UnderlineStyle, Window,
    div, font, hsla, point, px, relative,
};

use super::kept_text;
use crate::testing::ViewTest;

/// The font of the texts, one that is higher and one that has the letters that the others lack.
const OWN: FontId = FontId(1);
const HIGH: FontId = FontId(2);
const OTHER: FontId = FontId(3);

thread_local! {
    /// The letters that a program drew for the first time: which, in which font and how far from a
    /// whole pixel.
    static DRAWN: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

struct Letters(NoopTextSystem);

impl Letters {
    /// How high the letters of a font go above their line, and how low below it.
    fn heights(font: FontId) -> (f32, f32) {
        match font {
            HIGH => (1.4, 0.2),
            OTHER => (1.0, 0.6),
            _ => (0.9, 0.3),
        }
    }

    fn width(letter: &str) -> f32 {
        match letter {
            "fi" => 0.5,
            "i" | "l" | "." | "," => 0.3,
            "m" | "\u{1f642}" => 0.9,
            "\u{301}" => 0.0,
            _ => 0.6,
        }
    }
}

impl PlatformTextSystem for Letters {
    fn font_id(&self, font: &Font) -> Result<FontId> {
        Ok(if font.family == "high" { HIGH } else { OWN })
    }

    fn layout_line(&self, text: &str, font_size: Pixels, runs: &[FontRun]) -> LineLayout {
        let (mut x, mut start) = (px(0.0), 0);
        let mut line = LineLayout {
            font_size,
            len: text.len(),
            ..LineLayout::default()
        };
        for run in runs {
            let own = &text[start..start + run.len];
            let mut letters = own.char_indices().peekable();
            while let Some((at, letter)) = letters.next() {
                let joins = letter == 'f' && letters.next_if(|(_, next)| *next == 'i').is_some();
                let end = letters.peek().map_or(own.len(), |(next, _)| *next);
                let font_id = if letter == '\u{1f642}' {
                    OTHER
                } else {
                    run.font_id
                };
                let glyph = ShapedGlyph {
                    id: GlyphId(if joins { 1 } else { u32::from(letter) }),
                    position: point(x, px(0.0)),
                    index: start + at,
                    is_emoji: false,
                };
                x += font_size * Self::width(&own[at..end]);
                line.runs.push(ShapedRun {
                    font_id,
                    glyphs: [glyph].into_iter().collect(),
                });
            }
            start += run.len;
        }
        for run in &line.runs {
            let (above, below) = Self::heights(run.font_id);
            line.ascent = line.ascent.max(font_size * above);
            line.descent = line.descent.max(font_size * below);
        }
        LineLayout { width: x, ..line }
    }

    fn glyph_raster_bounds(&self, glyph: &RenderGlyphParams) -> Result<Bounds<DevicePixels>> {
        DRAWN.with_borrow_mut(|drawn| drawn.push(format!("{glyph:?}")));
        self.0.glyph_raster_bounds(glyph)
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

/// A text in a place of its own.
#[derive(Clone, Debug)]
struct Case {
    text: SharedString,
    /// How many bytes the parts have that look different from the one before.
    parts: Vec<usize>,
    /// The part that is in the higher font.
    high: Option<usize>,
    /// Whether the parts have one color, and one line under all of them.
    alike: bool,
    /// How high its letters are.
    size: f32,
    /// Where its place begins and how wide it is, which are no whole pixels until it is painted.
    from: f32,
    width: f32,
    /// Whether it is in a box of its own in that place, as wide as what is left of it.
    boxed: bool,
    align: TextAlign,
    sign: &'static str,
}

/// How wide the window is.
const ROOM: f32 = 400.0;

/// The view of a case, with the text of this library or the framework's.
struct Shown {
    case: Case,
    kept: bool,
}

impl Case {
    fn runs(&self) -> Vec<TextRun> {
        let looks = self.parts.iter().enumerate().map(|(at, len)| {
            let of = if self.alike { 0 } else { at };
            let hue = of as f32 / self.parts.len() as f32;
            TextRun {
                len: *len,
                font: font(if self.high == Some(at) { "high" } else { "own" }),
                color: hsla(hue, 1.0, 0.3, 1.0),
                background_color: Some(hsla(hue, 1.0, 0.9, 1.0)),
                underline: Some(UnderlineStyle {
                    thickness: px(1.0),
                    wavy: self.alike,
                    ..UnderlineStyle::default()
                }),
                strikethrough: None,
            }
        });
        looks.collect()
    }
}

impl Render for Shown {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let case = &self.case;
        let (text, runs) = (case.text.clone(), case.runs());
        let text: AnyElement = if self.kept {
            kept_text("text", text).runs(runs).into_any_element()
        } else {
            StyledText::new(text).with_runs(runs).into_any_element()
        };
        let sign = TextOverflow::Truncate(case.sign.into());
        // The framework takes a width that is said in pixels to the next whole one.
        let wide = |width: f32| div().flex_none().w(relative(width / ROOM));
        let place = wide(case.width).truncate().text_overflow(sign);
        let place = match case.align {
            TextAlign::Left => place,
            TextAlign::Center => place.text_center(),
            TextAlign::Right => place.text_right(),
        };
        let place = place.font_family("own").text_size(px(case.size));
        let place = if case.boxed {
            place.flex().flex_col().items_start().child(text)
        } else {
            place.child(text)
        };
        let row = div().size_full().flex().items_start();
        row.child(wide(case.from))
            .child(place.line_height(px(19.3)))
    }
}

/// A program that shows the text of this library, and one that shows the framework's.
struct Both([ViewTest<Shown>; 2]);

impl Both {
    fn open(cx: &TestAppContext, case: &Case, scale: f32) -> Self {
        let open = |kept| {
            let mut cx = TestAppContext::build_with_text_system(
                cx.dispatcher.clone(),
                cx.test_function_name(),
                Arc::new(Letters(NoopTextSystem)),
            );
            let case = case.clone();
            let mut view = ViewTest::open(&mut cx, (ROOM, 60.0), |_, _| Shown { case, kept });
            view.cx().simulate_scale_factor_change(scale);
            view
        };
        Self([true, false].map(open))
    }

    /// All that each of them paints for this text.
    fn painted(&mut self, case: &Case) -> [Vec<String>; 2] {
        self.0.each_mut().map(|view| {
            DRAWN.take();
            view.update(|shown, _, cx| {
                shown.case = case.clone();
                cx.notify();
            });
            let mut letters = DRAWN.take();
            letters.sort();
            let mut all = view.update(|_, window, _| {
                let colors = window.painted_quads().into_iter();
                let colors = colors.map(|own| format!("{:?} {:?}", own.bounds, own.background));
                let lines = window.painted_underlines().into_iter();
                let lines = lines.map(|own| format!("{:?} {:?}", own.bounds, own.color));
                colors.chain(lines).collect::<Vec<_>>()
            });
            assert!(!all.is_empty(), "{:?}", case.text);
            all.extend(letters);
            all
        })
    }
}

/// A text in places of several widths, some of them almost as wide as it is, with each of the signs:
/// one letter, several, and one that its font does not have.
fn places(text: &'static str, parts: &[usize], high: Option<usize>, size: f32) -> Vec<Case> {
    // Two letters that are drawn as one are less wide than each alone.
    let own = [FontRun {
        len: text.len(),
        font_id: OWN,
    }];
    let whole = Letters(NoopTextSystem).layout_line(text, px(size), &own);
    let whole = whole.width.as_f32();
    let widths = [4.0, 6.5, 31.0, 48.0, 48.4, 57.0, 63.6, 81.0, 105.0, 300.0];
    let near = [whole - 1.2, whole - 0.4, whole, whole + 3.0];
    let mut cases = Vec::new();
    for width in widths.into_iter().chain(near) {
        for sign in ["\u{2026}", "...", "\u{1f642}"] {
            let at = cases.len();
            cases.push(Case {
                text: text.into(),
                parts: parts.to_vec(),
                high,
                alike: false,
                size,
                from: [3.0, 3.3][at % 2],
                width,
                boxed: at % 4 < 2,
                align: TextAlign::Left,
                sign,
            });
        }
    }
    cases
}

/// Whatever the text, its place and the scale of the screen, what is painted is what the framework
/// paints.
#[gpui::test]
fn it_is_painted_as_the_frameworks_own(cx: &mut TestAppContext) {
    let texts = [
        "hello, world, filling mills",
        "a list -- (of parts)... and more",
        "e\u{301}l e\u{301}l e\u{301}l e\u{301}l e\u{301}l e\u{301}l e\u{301}l",
        "filter filter filter filter filter",
        "smile \u{1f642} and smile \u{1f642} again",
        "a smile at the end of it \u{1f642}",
    ];
    let mut cases = Vec::new();
    for text in texts {
        let each = text.chars().map(char::len_utf8).collect::<Vec<_>>();
        let half = text.char_indices().nth(8).map_or(0, |(at, _)| at);
        for (parts, high, alike) in [
            (vec![text.len()], None, false),
            (vec![half, text.len() - half], None, false),
            (vec![half, text.len() - half], None, true),
            (vec![half, text.len() - half], Some(1), false),
            (vec![half, text.len() - half], Some(1), true),
            (vec![half, 0, text.len() - half], Some(0), false),
            (vec![text.len()], Some(0), false),
            (each, None, false),
        ] {
            // Letters of whole pixels, and of parts of one that never add up to a half: the last bit of
            // a number would say then which pixel is nearer.
            for size in [10.0, 11.17] {
                let own = places(text, &parts, high, size).into_iter();
                cases.extend(own.map(|case| Case { alike, ..case }));
            }
        }
    }
    for (align, scale) in [
        (TextAlign::Left, 1.0),
        (TextAlign::Center, 1.25),
        (TextAlign::Right, 1.5),
    ] {
        let mut both = Both::open(cx, &cases[0], scale);
        for case in &mut cases {
            case.align = align;
            let [ours, own] = both.painted(case);
            assert_eq!(ours, own, "{case:?} at {scale}");
        }
    }
}

/// A line is as wide as the whole pixels that its letters fill, so a place that has those takes no
/// letter of it, and one that has less takes as many as the framework says.
#[gpui::test]
fn a_place_that_is_a_little_narrow_takes_no_letter(cx: &mut TestAppContext) {
    let mut case = Case {
        // Fourteen letters of 6.6 pixels, which are 92.4.
        text: "abcdeabcdeabcd".into(),
        parts: vec![14],
        high: None,
        alike: false,
        size: 11.0,
        from: 3.3,
        width: 93.0,
        boxed: false,
        align: TextAlign::Left,
        sign: "\u{2026}",
    };
    let mut both = Both::open(cx, &case, 1.0);
    let mut all = Vec::new();
    for width in [93.0, 92.4, 92.1, 91.9, 91.2, 86.0] {
        case.width = width;
        let [ours, own] = both.painted(&case);
        assert_eq!(ours, own, "{width}");
        all.push(ours[0].clone());
    }
    assert!(all[0] == all[1] && all[0] == all[2], "{all:?}");
    assert_ne!(all[0], all[3]);
}
