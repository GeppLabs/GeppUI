//! How a line of code is parted, so that each letter is painted in its own colour.
use gpui::{
    DecorationRun, FontWeight, GlyphId, Hsla, ShapedGlyph, TestAppContext, TextRun, hsla, point, px,
};

use super::code_row::{Colored, PIECE, Row};
use super::tests_code::open;

fn color(number: usize) -> Hsla {
    hsla(number as f32 / 100.0, 1.0, 0.5, 1.0)
}

/// The colour that the framework paints a letter at this byte in, going on from the one before it.
fn painted_in(looks: &[DecorationRun], glyphs: &[ShapedGlyph]) -> Vec<Hsla> {
    let (mut looks, mut end) = (looks.iter(), 0);
    let mut color = None;
    let paint = glyphs.iter().map(|glyph| {
        while glyph.index >= end {
            let look = looks.next().expect("a colour for each letter");
            end += look.len as usize;
            color = Some(look.color);
        }
        color.expect("a colour")
    });
    paint.collect()
}

/// Every letter has the colour of its place in the text, whichever way its word goes.
#[test]
fn each_letter_has_its_own_colour() {
    let long: Vec<usize> = (0..1_000).collect();
    let back: Vec<usize> = (300..700).rev().collect();
    let lengths = [3, 2, 1, 400, 1, 600];
    let own = |byte: usize| {
        let mut end = 0;
        let number = lengths.iter().position(|len| {
            end += len;
            byte < end
        });
        color(number.unwrap_or(lengths.len() - 1))
    };
    for (text, most) in [
        (long.clone(), 4),
        // A word from the right between two others, over three colours.
        ([&long[..300], &back[..], &long[700..]].concat(), 7),
        (vec![4, 3, 2, 1, 0], 2),
        // One after the last colour.
        (vec![1_006, 1_007], 1),
        (vec![], 0),
    ] {
        let glyphs = text.iter().map(|index| ShapedGlyph {
            id: GlyphId(1),
            position: point(px(0.0), px(0.0)),
            index: *index,
            is_emoji: false,
        });
        let glyphs: Vec<_> = glyphs.collect();
        let numbers = lengths.iter().enumerate();
        let colors = Colored::of(numbers.map(|(number, len)| (*len, color(number))));
        let pieces: Vec<_> = colors.pieces(&glyphs).collect();
        assert!(pieces.len() <= most, "{} pieces", pieces.len());
        assert!(pieces.iter().all(|piece| piece.len() <= PIECE));
        assert_eq!(pieces.concat().len(), glyphs.len());
        for piece in pieces.iter().filter(|piece| piece[0].index < 1_006) {
            let shown = painted_in(&colors.looks(piece), piece);
            let own: Vec<_> = piece.iter().map(|glyph| own(glyph.index)).collect();
            assert_eq!(shown, own);
        }
    }
}

/// Most of a long line is never in view.
#[gpui::test]
fn no_piece_is_made_before_it_is_painted(cx: &mut TestAppContext) {
    let text = "word ".repeat(1_000);
    let mut view = open(cx, "a");
    view.update(|_, window, cx| {
        let run = TextRun {
            len: text.len(),
            font: crate::fonts(cx).mono.font(FontWeight::NORMAL),
            color: color(1),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let colors = Colored::of([(text.len(), color(1))]);
        let system = window.text_system();
        let line = system.shape_line(text.into(), px(12.0), &[run], None);
        let [made, pieces] = Row::of(line, colors).made();
        assert!(pieces >= 5_000 / PIECE, "{pieces} pieces");
        assert_eq!(made, 0);
    });
}
