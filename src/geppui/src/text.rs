//! What a text that comes from outside is shown as ([`own_order`], [`own_lines`]), and a
//! single-line label with CSS `letter-spacing` ([`spaced_text`]).
//!
//! GPUI has no letter-spacing. The line is shaped once (keeping kerning) and each glyph is
//! painted with an extra offset of `spacing × glyph index`, as spacing is added
//! after every character, including the last one.
use gpui::{
    App, FontWeight, Hsla, IntoElement, Pixels, RenderOnce, SharedString, Styled, TextRun, Window,
    canvas, point, px,
};

use crate::editor::words::{blank, unseen, unseen_in};
use crate::metrics::Metrics;

/// `text` as it is to be shown when it comes from outside and is one line, such as a file's name:
/// each character of it in its own place. One that is not seen and could move, cover or hide the
/// others ([`unseen_in`]) is a mark, U+FFFD; a tab stays. A line break is a mark too.
///
/// It is one character for one, so a place counted in characters is the same in both. In bytes it
/// is not: a control character takes one or two, U+061C and U+070F two, U+1D159 four, and the mark
/// three. The bytes of a part, for its colour, are counted in what this function gives.
pub fn own_order(text: impl Into<SharedString>) -> SharedString {
    let text = text.into();
    if !text.contains(raw) {
        return text;
    }
    let mut shown = String::with_capacity(text.len());
    mark(&text, |_, _| false, &mut shown);
    shown.into()
}

/// [`own_order`] for a text of more than one line, such as a commit's message: its line breaks
/// stay, U+000A with or without U+000D before it.
pub fn own_lines(text: impl Into<SharedString>) -> SharedString {
    let text = text.into();
    if !text.contains(raw) {
        return text;
    }
    let stays = |c, rest: &str| c == '\n' || (c == '\r' && rest.starts_with('\n'));
    let mut shown = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        mark(line, stays, &mut shown);
    }
    shown.into()
}

/// Whether a text with `c` in it has to be looked at: any other one is shown as it is.
fn raw(c: char) -> bool {
    c != '\t' && (unseen(c) || blank(c))
}

/// Puts `line` into `shown` with a mark for each character that is not to be drawn as it is
/// ([`unseen_in`]) but a tab and those that stay: `stays` gets a character and what follows it.
fn mark(line: &str, stays: impl Fn(char, &str) -> bool, shown: &mut String) {
    let unseen = unseen_in(line);
    for (at, c) in line.char_indices() {
        let mark = c != '\t' && unseen(c) && !stays(c, &line[at + c.len_utf8()..]);
        shown.push(if mark { '\u{fffd}' } else { c });
    }
}

/// A single-line label with letter spacing; build it with [`spaced_text`].
#[derive(IntoElement)]
pub struct SpacedText {
    text: SharedString,
    size: f32,
    line_height: f32,
    weight: FontWeight,
    color: Hsla,
    /// Letter spacing in `em`.
    spacing_em: f32,
    /// `min-width: 0; text-overflow: ellipsis`: shrinks in a flex row and ends with "…".
    truncate: bool,
    metrics: Metrics,
}

/// Creates a spaced label; sizes are in CSS pixels.
pub fn spaced_text(text: impl Into<SharedString>, metrics: Metrics) -> SpacedText {
    SpacedText {
        text: text.into(),
        size: 13.0,
        line_height: 20.0,
        weight: FontWeight::NORMAL,
        color: gpui::black(),
        spacing_em: 0.0,
        truncate: false,
        metrics,
    }
}

impl SpacedText {
    /// Font size and line height in CSS pixels (13 and 20 by default).
    pub fn size(mut self, size: f32, line_height: f32) -> Self {
        self.size = size;
        self.line_height = line_height;
        self
    }
    /// The font weight of the UI font (normal by default).
    pub fn weight(mut self, weight: FontWeight) -> Self {
        self.weight = weight;
        self
    }
    /// The text colour (black by default).
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = color;
        self
    }
    /// Letter spacing in `em` of the font size, added after every glyph (0 by default).
    pub fn letter_spacing_em(mut self, em: f32) -> Self {
        self.spacing_em = em;
        self
    }
    /// Lets the label shrink below its width, cutting it with an ellipsis.
    pub fn truncate(mut self) -> Self {
        self.truncate = true;
        self
    }
}

/// How many glyphs fit before an ellipsis of `ellipsis` width in `available`, given each
/// glyph's end (its advance plus the spacing after it). All glyphs fit when the whole line
/// does.
pub fn fitting_glyphs(ends: &[f32], available: f32, ellipsis: f32) -> usize {
    if ends.last().is_none_or(|&w| w <= available + 0.5) {
        return ends.len();
    }
    ends.iter()
        .take_while(|&&end| end + ellipsis <= available)
        .count()
}

/// Glyph x offsets added by letter-spacing, for `count` glyphs.
pub fn spacing_offsets(count: usize, spacing: f32) -> impl Iterator<Item = f32> {
    (0..count).map(move |i| i as f32 * spacing)
}

impl RenderOnce for SpacedText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let m = self.metrics;
        let font = crate::fonts(cx).ui.font(self.weight);
        let run = TextRun {
            len: self.text.len(),
            font: font.clone(),
            color: self.color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let font_size = m.px(self.size);
        let line = window
            .text_system()
            .shape_line(self.text.clone(), font_size, &[run], None);
        let spacing = f32::from(m.px(self.size * self.spacing_em));
        let glyphs: usize = line.runs.iter().map(|r| r.glyphs.len()).sum();
        let width = f32::from(line.width) + spacing * glyphs as f32;
        let line_height = m.px(self.line_height);
        let color = self.color;
        let ellipsis = self.truncate.then(|| {
            let run = TextRun {
                len: "…".len(),
                font,
                color,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            window
                .text_system()
                .shape_line("…".into(), font_size, &[run], None)
        });
        let element = canvas(
            move |_, _, _| (line, ellipsis),
            move |bounds, (line, ellipsis), window, _| {
                let padding: Pixels = (line_height - line.ascent - line.descent) / 2.0;
                let baseline = bounds.origin.y + padding + line.ascent;
                // Glyph ends (advance plus the spacing after it), for the ellipsis cut.
                let positions: Vec<f32> = line
                    .runs
                    .iter()
                    .flat_map(|r| r.glyphs.iter().map(|g| f32::from(g.position.x)))
                    .collect();
                let ends: Vec<f32> = (0..positions.len())
                    .map(|i| {
                        positions
                            .get(i + 1)
                            .copied()
                            .unwrap_or(f32::from(line.width))
                            + spacing * (i + 1) as f32
                    })
                    .collect();
                let fits = match &ellipsis {
                    Some(e) => {
                        fitting_glyphs(&ends, f32::from(bounds.size.width), f32::from(e.width))
                    }
                    None => ends.len(),
                };
                let mut index = 0usize;
                for run in &line.runs {
                    for glyph in &run.glyphs {
                        if index >= fits {
                            break;
                        }
                        let x = bounds.origin.x + glyph.position.x + px(spacing * index as f32);
                        let _ = window.paint_glyph(
                            point(x, baseline),
                            run.font_id,
                            glyph.id,
                            line.font_size,
                            color,
                        );
                        index += 1;
                    }
                }
                if let Some(e) = ellipsis.filter(|_| fits < ends.len()) {
                    let x = bounds.origin.x + px(if fits == 0 { 0.0 } else { ends[fits - 1] });
                    for run in &e.runs {
                        for glyph in &run.glyphs {
                            let _ = window.paint_glyph(
                                point(x + glyph.position.x, baseline),
                                run.font_id,
                                glyph.id,
                                e.font_size,
                                color,
                            );
                        }
                    }
                }
            },
        )
        .w(px(width))
        .h(line_height);
        if self.truncate {
            element.flex_shrink(1.0).min_w_0()
        } else {
            element.flex_none()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{own_lines, own_order};

    /// What is a mark in a text from outside, from the first to the last of each range.
    const MARKED: [(char, char); 9] = [
        // The control characters, but the tab.
        ('\0', '\u{8}'),
        ('\n', '\u{1f}'),
        ('\u{7f}', '\u{9f}'),
        // The letters that are not seen.
        ('\u{61c}', '\u{61c}'),
        ('\u{70f}', '\u{70f}'),
        ('\u{200e}', '\u{200f}'),
        // The separators of lines and paragraphs, and what turns the text after it.
        ('\u{2028}', '\u{202e}'),
        ('\u{2066}', '\u{206f}'),
        // What sets a note between the lines.
        ('\u{fff9}', '\u{fffb}'),
    ];

    #[test]
    fn what_moves_covers_or_hides_a_text_is_a_mark() {
        assert_eq!(own_order("photo\u{202e}gpj.exe"), "photo\u{fffd}gpj.exe");
        assert_eq!(own_order("a\u{85}\u{85}b"), "a\u{fffd}\u{fffd}b");
        for c in '\0'..='\u{ffff}' {
            let marked = MARKED
                .iter()
                .any(|(first, last)| (*first..=*last).contains(&c));
            let expected = if marked { '\u{fffd}' } else { c };
            assert_eq!(own_order(c.to_string()), expected.to_string(), "{c:?}");
        }
        for text in [
            "",
            "\u{5d0}!",
            "\u{6cc}\u{200c}\u{62e}\u{200d}\u{200b}",
            "a\tb",
        ] {
            assert_eq!(own_order(text), text);
            assert_eq!(own_lines(text), text);
        }
    }

    /// Such a letter does what U+200E does where the text has a right-to-left one.
    #[test]
    fn a_blank_letter_is_a_mark_beside_a_right_to_left_one() {
        for c in [
            '\u{115f}',
            '\u{1160}',
            '\u{2800}',
            '\u{3164}',
            '\u{ffa0}',
            '\u{1d159}',
        ] {
            for (before, after) in [("\u{5d0}", "1 - 2"), ("1 - 2", " \u{645}")] {
                let shown = format!("{before}\u{fffd}{after}");
                assert_eq!(own_order(format!("{before}{c}{after}")), shown);
                // In a text of more than one line, that is one of the same line.
                let text = format!("a{c}b\r\n{before}{c}{after}\n{c}");
                assert_eq!(own_lines(text), format!("a{c}b\r\n{shown}\n{c}"));
            }
            // Old Korean, and a pattern of Braille.
            let alone = format!("\u{1112}{c}\u{11ab} \u{2801}{c}!");
            assert_eq!(own_order(alone.clone()), alone);
        }
    }

    #[test]
    fn a_text_of_more_than_one_line_keeps_its_line_breaks() {
        for (text, lines) in [
            ("a\nb\n", "a\nb\n"),
            ("a\r\nb", "a\r\nb"),
            ("a\rb\r", "a\u{fffd}b\u{fffd}"),
            ("a\r\r\nb", "a\u{fffd}\r\nb"),
            (
                "a\u{b}b\u{c}c\u{85}d\u{2028}",
                "a\u{fffd}b\u{fffd}c\u{fffd}d\u{fffd}",
            ),
            ("\u{202e}a\nb\tc", "\u{fffd}a\nb\tc"),
        ] {
            assert_eq!(own_lines(text), lines, "{text:?}");
        }
        assert_eq!(own_order("a\r\nb"), "a\u{fffd}\u{fffd}b");
    }

    #[test]
    fn ellipsis_keeps_the_glyphs_that_fit() {
        let ends = [10.0, 20.0, 30.0, 40.0];
        assert_eq!(super::fitting_glyphs(&ends, 40.0, 8.0), 4);
        assert_eq!(super::fitting_glyphs(&ends, 39.0, 8.0), 3);
        assert_eq!(super::fitting_glyphs(&ends, 25.0, 8.0), 1);
        assert_eq!(super::fitting_glyphs(&ends, 5.0, 8.0), 0);
        assert_eq!(super::fitting_glyphs(&[], 5.0, 8.0), 0);
    }

    #[test]
    fn spacing_accumulates_per_glyph() {
        let offsets: Vec<f32> = super::spacing_offsets(4, 1.12).collect();
        for (got, want) in offsets.iter().zip([0.0, 1.12, 2.24, 3.36]) {
            assert!((got - want).abs() < 1e-5);
        }
    }
}
