//! Places in lines with right-to-left words. The layouts are made by hand, in the form that the
//! platform's text system gives them: the runs, and the glyphs of each, from the left to the
//! right. The text system of the tests lays every script out from the left to the right.
use std::ops::Range;
use std::sync::Arc;

use gpui::{
    FontId, GlyphId, Hsla, LineLayout, Pixels, ShapedGlyph, ShapedGlyphs, ShapedLine, ShapedRun,
    StrikethroughStyle, TextRun, UnderlineStyle, black, font, point, px, white,
};

use super::{PlacedLine, undrawn};

/// The width of each character.
const WIDE: f32 = 10.0;

/// A run on the screen: the part of the text it shows, and whether it goes from the right to the
/// left.
pub(crate) type Run = (Range<usize>, bool);

fn glyph(index: usize, x: f32) -> ShapedGlyph {
    ShapedGlyph {
        id: GlyphId(1),
        position: point(px(x), px(0.0)),
        index,
        is_emoji: false,
    }
}

/// `text` as `runs` show it from the left to the right. What is drawn is 10 pixels wide each.
pub(crate) fn placed(text: &str, runs: &[Run]) -> PlacedLine {
    PlacedLine::new(shaped(text, runs), &[])
}

fn shaped(text: &str, runs: &[Run]) -> ShapedLine {
    let mut x = 0.0;
    let mut shaped = Vec::new();
    for (part, leftward) in runs {
        let mut characters: Vec<(usize, char)> = text[part.clone()].char_indices().collect();
        if *leftward {
            characters.reverse();
        }
        let glyphs = characters.into_iter().map(|(at, c)| {
            let left = x;
            x += if undrawn(c) { 0.0 } else { WIDE };
            glyph(part.start + at, left)
        });
        shaped.push(glyphs.collect::<Vec<_>>());
    }
    line(text, shaped, x)
}

/// `text` as these runs of glyphs show it.
fn of_glyphs(text: &str, runs: Vec<Vec<ShapedGlyph>>, width: f32) -> PlacedLine {
    PlacedLine::new(line(text, runs, width), &[])
}

fn line(text: &str, runs: Vec<Vec<ShapedGlyph>>, width: f32) -> ShapedLine {
    let runs = runs.into_iter().map(|glyphs| ShapedRun {
        font_id: FontId(0),
        glyphs: ShapedGlyphs::from_vec(glyphs),
    });
    let mut line = ShapedLine::default();
    line.text = text.to_owned().into();
    *line = Arc::new(LineLayout {
        width: px(width),
        runs: runs.collect(),
        len: text.len(),
        ..LineLayout::default()
    });
    line
}

/// Where the caret stands before each character of the text, and after the last one.
fn stops(line: &PlacedLine) -> Vec<Pixels> {
    let starts = line.text.char_indices().map(|(at, _)| at);
    let all = starts.chain([line.text.len()]);
    all.map(|at| line.x_for_index(at)).collect()
}

/// Where the part `range` of the text stands.
fn places(line: &PlacedLine, range: Range<usize>) -> Vec<Range<Pixels>> {
    let mut found = Vec::new();
    line.each_place(range, |place| found.push(place));
    found
}

fn pixels<const N: usize>(xs: [f32; N]) -> [Pixels; N] {
    xs.map(px)
}

/// A Hebrew word of four letters, two bytes each, between two Latin ones. On the screen: `a`, a
/// space, the fourth letter to the first, a space, `b`.
const MIXED: &str = "a \u{5e9}\u{5dc}\u{5d5}\u{5dd} b";
const MIXED_RUNS: [Run; 3] = [(0..2, false), (2..10, true), (10..12, false)];

#[test]
fn the_caret_goes_back_inside_a_right_to_left_word() {
    let line = placed(MIXED, &MIXED_RUNS);
    // Before the word's first letter: its right end. After the last: its left end.
    let expected = pixels([0.0, 10.0, 60.0, 50.0, 40.0, 30.0, 20.0, 70.0, 80.0]);
    assert_eq!(stops(&line), expected);
    // One that is alone, at the start and at the end of a line.
    let word = "\u{5e9}\u{5dc}\u{5d5}\u{5dd}";
    let line = placed(word, &[(0..8, true)]);
    assert_eq!(stops(&line), pixels([40.0, 30.0, 20.0, 10.0, 0.0]));
}

#[test]
fn a_press_finds_the_caret_that_stands_nearest() {
    let line = placed(MIXED, &MIXED_RUNS);
    for (at, _) in MIXED.char_indices() {
        let x = line.x_for_index(at);
        for near in [x - px(4.0), x, x + px(4.0)] {
            assert_eq!(line.closest_index_for_x(near), at, "{at} at {near:?}");
        }
    }
    // Halfway between two carets, the one at the left: after the second letter, not after the
    // first.
    assert_eq!(line.closest_index_for_x(px(45.0)), 6);
    // Past the end of the line is the end of its text, whatever way the last word goes.
    assert_eq!(line.closest_index_for_x(px(80.0)), 12);
    let ends = placed("a \u{5e9}\u{5dc}", &[(0..2, false), (2..6, true)]);
    assert_eq!(ends.closest_index_for_x(px(500.0)), 6);
    assert_eq!(ends.closest_index_for_x(px(39.0)), 2);
}

#[test]
fn a_part_of_the_text_can_stand_in_two_places() {
    let line = placed(MIXED, &MIXED_RUNS);
    let whole = px(20.0)..px(60.0);
    assert_eq!(places(&line, 2..10), [whole], "the word is one place");
    assert_eq!(places(&line, 4..8), [px(30.0)..px(50.0)], "two letters");
    // From the start of the line to after the first letter, and from the last one to the end.
    let (start, letter) = (px(0.0)..px(20.0), px(50.0)..px(60.0));
    assert_eq!(places(&line, 0..4), [start, letter]);
    let (letter, end) = (px(20.0)..px(30.0), px(60.0)..px(80.0));
    assert_eq!(places(&line, 8..12), [letter, end]);
    assert_eq!(places(&line, 0..12), [px(0.0)..px(80.0)]);
    assert!(places(&line, 4..4).is_empty());
    // The left end of a character is where its place starts, whatever way its text goes.
    let lefts = [0, 1, 2, 4, 8, 10, 11].map(|at| line.left_of(at));
    assert_eq!(lefts, pixels([0.0, 10.0, 50.0, 40.0, 20.0, 60.0, 70.0]));
    assert_eq!(line.left_of(12), px(80.0), "after the last one");
}

/// The style of a letter puts it in a run of its own, and so do the colours and the selection of a
/// text field.
#[test]
fn a_word_in_several_runs_stands_as_in_one() {
    let whole = placed(MIXED, &MIXED_RUNS);
    let runs = [
        (0..2, false),
        (8..10, true),
        (4..8, true),
        (2..4, true),
        (10..12, false),
    ];
    let split = placed(MIXED, &runs);
    assert_eq!(stops(&split), stops(&whole));
    assert_eq!(places(&split, 4..10), places(&whole, 4..10));
}

#[test]
fn numbers_in_a_right_to_left_text_go_from_the_left_to_the_right() {
    // Two letters, a space, 12, a space, two letters.
    let text = "\u{5d0}\u{5d1} 12 \u{5d2}\u{5d3}";
    let line = placed(text, &[(7..12, true), (5..7, false), (0..5, true)]);
    let expected = pixels([80.0, 70.0, 60.0, 50.0, 40.0, 30.0, 20.0, 10.0, 0.0]);
    // Before the number the caret stands at its right, where the text comes from.
    assert_eq!(stops(&line), expected);
    let digits = places(&line, 5..7);
    assert_eq!(digits, [px(30.0)..px(50.0)]);
    // One Arabic digit alone, between two letters.
    let text = "\u{628}\u{661}\u{628}";
    let line = placed(text, &[(4..6, true), (2..4, false), (0..2, true)]);
    assert_eq!(places(&line, 2..4), [px(10.0)..px(20.0)]);
    assert_eq!(line.x_for_index(4), px(10.0));
    // One digit at the end, at the left of all: the next one would come at its right.
    for digit in ['1', '\u{661}'] {
        let text = format!("\u{5d0}\u{5d1} {digit}");
        let line = placed(&text, &[(5..text.len(), false), (0..5, true)]);
        assert_eq!(stops(&line), pixels([40.0, 30.0, 20.0, 10.0, 10.0]));
    }
}

#[test]
fn a_letter_and_its_marks_are_one_place() {
    // A letter, a point below it, a letter: the glyphs of the first two have one index.
    let text = "\u{5d1}\u{5b8}\u{5d2}";
    let glyphs = vec![glyph(4, 0.0), glyph(0, 10.0), glyph(0, 13.0)];
    let line = of_glyphs(text, vec![glyphs], 20.0);
    assert_eq!(places(&line, 0..4), [px(10.0)..px(20.0)]);
    assert_eq!(line.x_for_index(0), px(20.0));
    // Inside it, as after it. The mark alone is shown with its letter.
    assert_eq!(line.x_for_index(2), px(10.0));
    assert_eq!(line.x_for_index(4), px(10.0));
    assert_eq!(places(&line, 2..4), [px(10.0)..px(20.0)]);
    // Alone in its run, where only the letter tells the direction.
    let glyphs = vec![glyph(0, 0.0), glyph(0, 3.0)];
    let line = of_glyphs("\u{5d1}\u{5b8}", vec![glyphs], 10.0);
    assert_eq!(stops(&line), pixels([10.0, 0.0, 0.0]));
    // A narrow letter whose mark stands over the one beside it, the first of the word.
    let text = "\u{5d1}\u{5d5}\u{5bc}\u{5d2}";
    let glyphs = vec![
        glyph(6, 0.0),
        glyph(2, 10.0),
        glyph(0, 14.0),
        glyph(2, 14.4),
    ];
    let line = of_glyphs(text, vec![glyphs], 24.0);
    assert_eq!(stops(&line), pixels([24.0, 14.0, 10.0, 10.0, 0.0]));
    assert_eq!(places(&line, 0..2), [px(14.0)..px(24.0)]);
    assert_eq!(places(&line, 2..6), [px(10.0)..px(14.0)]);
}

/// The choice ends between a letter and its mark, which has a run of its own then, with its own
/// place in the text: they still are one place, and are chosen together.
#[test]
fn a_mark_in_another_look_stays_with_its_letter() {
    let text = "\u{5d1}\u{5b8}\u{5d2}";
    let runs = vec![
        vec![glyph(4, 0.0)],
        vec![glyph(2, 10.0)],
        vec![glyph(0, 10.0)],
    ];
    let line = of_glyphs(text, runs, 20.0);
    assert_eq!(stops(&line), pixels([20.0, 10.0, 10.0, 0.0]));
    assert_eq!(places(&line, 0..2), [px(10.0)..px(20.0)]);
    assert_eq!(places(&line, 2..4), [px(10.0)..px(20.0)]);
    assert_eq!(places(&line, 4..6), [px(0.0)..px(10.0)]);
    // An accent of a word beside it, that goes from the left to the right.
    let text = "e\u{301}x\u{5d0}";
    let runs = vec![
        vec![glyph(0, 0.0)],
        vec![glyph(1, 10.0)],
        vec![glyph(3, 10.0)],
        vec![glyph(4, 20.0)],
    ];
    let line = of_glyphs(text, runs, 30.0);
    assert_eq!(places(&line, 0..1), [px(0.0)..px(10.0)]);
    assert_eq!(places(&line, 1..3), [px(0.0)..px(10.0)]);
}

/// An Arabic word of two letters that are drawn as one: the first has the drawing, and the second a
/// glyph without a width, at the same place.
#[test]
fn two_letters_drawn_as_one_are_one_place() {
    let text = "\u{644}\u{627}";
    let line = of_glyphs(text, vec![vec![glyph(0, 0.0), glyph(2, 0.0)]], 10.0);
    // Between the two, as after them.
    assert_eq!(stops(&line), pixels([10.0, 0.0, 0.0]));
    // After a letter and before another.
    let text = "\u{633}\u{644}\u{627}\u{645}";
    let glyphs = vec![
        glyph(6, 0.0),
        glyph(2, 10.0),
        glyph(4, 10.0),
        glyph(0, 20.0),
    ];
    let line = of_glyphs(text, vec![glyphs], 30.0);
    assert_eq!(stops(&line), pixels([30.0, 20.0, 10.0, 10.0, 0.0]));
    assert_eq!(places(&line, 2..6), [px(10.0)..px(20.0)]);
    // One of them alone is shown with the other; nothing of them is nowhere.
    assert_eq!(places(&line, 2..4), [px(10.0)..px(20.0)]);
    assert_eq!(places(&line, 4..6), [px(10.0)..px(20.0)]);
    assert!(places(&line, 4..4).is_empty());
    // A press there is after both.
    assert_eq!(line.closest_index_for_x(px(10.0)), 6);
    // Their places are sums that can differ in the last digit, one way or the other.
    for other in [9.999_999, 10.000_001] {
        let mut glyphs = vec![glyph(2, 10.0), glyph(4, other)];
        glyphs.sort_by_key(|glyph| glyph.position.x);
        let line = of_glyphs("ab\u{644}\u{627}", vec![vec![glyph(0, 0.0)], glyphs], 20.0);
        assert_eq!(places(&line, 2..4).len(), 1);
        assert_eq!(places(&line, 2..4), places(&line, 4..6), "{other}");
        assert_eq!(line.x_for_index(4), line.x_for_index(6), "{other}");
    }
    // From the left to the right two at one place are two: the first has no width.
    let text = "abc\u{5d0}";
    let latin = vec![glyph(0, 0.0), glyph(1, 10.0), glyph(2, 10.0)];
    let line = of_glyphs(text, vec![latin, vec![glyph(3, 20.0)]], 30.0);
    assert_eq!(stops(&line), pixels([0.0, 10.0, 10.0, 30.0, 20.0]));
}

#[test]
fn what_is_never_drawn_has_no_place() {
    // Two letters, a mark of exclamation, and the character that makes it go with them: these two
    // come from another font than the letters.
    let text = "\u{5d0}\u{5d1}!\u{200f}";
    let line = placed(text, &[(4..8, true), (0..4, true)]);
    assert_eq!(stops(&line), pixels([30.0, 20.0, 10.0, 0.0, 0.0]));
    assert_eq!(places(&line, 4..5), [px(0.0)..px(10.0)]);
    assert!(places(&line, 5..8).is_empty());
    assert_eq!(line.closest_index_for_x(px(1.0)), 8);
    // One that parts two letters of a word, in a run of its own.
    let text = "\u{6cc}\u{200c}\u{62e}";
    let line = placed(text, &[(5..7, true), (2..5, false), (0..2, true)]);
    assert_eq!(stops(&line), pixels([20.0, 10.0, 10.0, 0.0]));
    assert_eq!(places(&line, 0..2), [px(10.0)..px(20.0)]);
    // From the left to the right too.
    let text = "a\u{200d}b \u{5d0}";
    let line = placed(text, &[(0..6, false), (6..8, true)]);
    assert_eq!(stops(&line), pixels([0.0, 10.0, 10.0, 20.0, 40.0, 30.0]));
    // With nothing beside it a mark goes the line's own way.
    let line = placed("!\u{200f}", &[(0..4, false)]);
    assert_eq!(stops(&line), pixels([0.0, 10.0, 10.0]));
}

/// The text system joins the parts of a line that a line separator divides, each in its own order.
#[test]
fn a_run_can_hold_text_of_both_directions() {
    let text = "\u{5d0}\u{5d1}\u{2028}\u{5d2}\u{5d3}\u{2028}ab";
    let word = |first: usize, x: f32| [glyph(first + 2, x), glyph(first, x + 10.0)];
    let mut glyphs = word(0, 0.0).to_vec();
    glyphs.extend(word(7, 20.0));
    glyphs.extend([glyph(14, 40.0), glyph(15, 50.0)]);
    let line = of_glyphs(text, vec![glyphs], 60.0);
    // Before a separator and before what follows it, the caret stands at the end of what came
    // before.
    let expected = [20.0, 10.0, 0.0, 0.0, 30.0, 20.0, 20.0, 50.0, 60.0];
    assert_eq!(stops(&line), pixels(expected));
}

/// The letters come from another font than the spaces and the digits, so each space is a run.
#[test]
fn a_space_alone_goes_the_way_of_what_is_around_it() {
    // Two letters, a space, 12, a space, two letters.
    let text = "\u{5d0}\u{5d1} 12 \u{5d2}\u{5d3}";
    let whole = placed(text, &[(7..12, true), (5..7, false), (0..5, true)]);
    let runs = [
        (8..12, true),
        (7..8, false),
        (5..7, false),
        (4..5, false),
        (0..4, true),
    ];
    let split = placed(text, &runs);
    assert_eq!(stops(&split), stops(&whole));
    assert_eq!(split.x_for_index(7), px(30.0), "after the number");
    // Between a word that goes one way and one that goes the other, the line's own way.
    let runs = [
        (0..1, false),
        (1..2, false),
        (2..10, true),
        (10..11, false),
        (11..12, false),
    ];
    let split = placed(MIXED, &runs);
    assert_eq!(stops(&split), stops(&placed(MIXED, &MIXED_RUNS)));
    // In a line that goes from the right to the left as a whole the mark at its end is at its left,
    // and one at its start at its right.
    let line = placed("\u{5d0}\u{5d1}!", &[(4..5, false), (0..4, true)]);
    assert_eq!(stops(&line), pixels([30.0, 20.0, 10.0, 0.0]));
    let line = placed("!\u{5d0}\u{5d1}", &[(1..5, true), (0..1, false)]);
    assert_eq!(stops(&line), pixels([30.0, 20.0, 10.0, 0.0]));
}

#[test]
fn a_control_character_can_turn_any_text() {
    // The letters after U+202E go from the right to the left.
    let text = "\u{202e}abc";
    let line = placed(text, &[(0..3, false), (3..6, true)]);
    let expected = pixels([30.0, 30.0, 20.0, 10.0, 0.0]);
    assert_eq!(stops(&line), expected);
}

fn look(len: usize, color: Hsla, underlined: bool) -> TextRun {
    TextRun {
        len,
        font: font("any"),
        color,
        background_color: None,
        underline: underlined.then(UnderlineStyle::default),
        strikethrough: None,
    }
}

/// What is painted by itself: its colour and whether it is underlined, the bytes its glyphs are of,
/// and from where to where.
type Painted = (Hsla, bool, Vec<usize>, Range<Pixels>);

fn painted(line: &PlacedLine) -> Vec<Painted> {
    let parts = line.parts().into_iter().map(|(part, look)| {
        assert_eq!((look.len as usize, part.len), (line.len, line.len));
        let glyphs = part.runs.iter().flat_map(|run| run.glyphs.iter());
        let left = part.runs[0].glyphs[0].position.x;
        let bytes = glyphs.map(|glyph| glyph.index).collect();
        let underlined = look.underline.is_some();
        (look.color, underlined, bytes, left..left + part.width)
    });
    parts.collect()
}

/// The first two letters of the word are chosen, so white, and the two after them underlined.
#[test]
fn a_colour_stays_with_its_letters() {
    let looks = [
        look(2, black(), false),
        look(4, white(), false),
        look(4, black(), true),
        look(2, black(), false),
    ];
    let each = |color, underlined, bytes: [usize; 2], left| {
        let place = px(left)..px(left + 20.0);
        (color, underlined, bytes.to_vec(), place)
    };
    let expected = [
        each(black(), false, [0, 1], 0.0),
        each(black(), true, [8, 6], 20.0),
        each(white(), false, [4, 2], 40.0),
        each(black(), false, [10, 11], 60.0),
    ];
    // A look starts a run of its own; one that did not would still be painted by itself.
    let runs = [(0..2, false), (6..10, true), (2..6, true), (10..12, false)];
    for runs in [&runs[..], &MIXED_RUNS[..]] {
        let line = PlacedLine::new(shaped(MIXED, runs), &looks);
        assert_eq!(painted(&line), expected);
    }
    // What the looks do not reach has the last one, as the framework has it.
    let line = PlacedLine::new(shaped(MIXED, &MIXED_RUNS), &looks[..2]);
    let expected = [
        (black(), false, vec![0, 1], px(0.0)..px(20.0)),
        (white(), false, vec![8, 6, 4, 2, 10, 11], px(20.0)..px(80.0)),
    ];
    assert_eq!(painted(&line), expected);
}

/// The word in two fonts, so in two runs, is chosen as a whole.
#[test]
fn what_is_side_by_side_in_one_look_is_painted_together() {
    let runs = [(0..2, false), (6..10, true), (2..6, true), (10..12, false)];
    let expected = [
        (black(), false, vec![0, 1], px(0.0)..px(20.0)),
        (white(), false, vec![8, 6, 4, 2], px(20.0)..px(60.0)),
        (black(), false, vec![10, 11], px(60.0)..px(80.0)),
    ];
    let whole = [
        look(2, black(), false),
        look(8, white(), false),
        look(2, black(), false),
    ];
    // As a colour of code would have it: two words of one look.
    let split = [
        look(2, black(), false),
        look(4, white(), false),
        look(4, white(), false),
        look(2, black(), false),
    ];
    for looks in [&whole[..], &split[..]] {
        let line = PlacedLine::new(shaped(MIXED, &runs), looks);
        assert_eq!(painted(&line), expected);
    }
}

/// The framework paints these as a whole: a line that has one look, and one that has nothing from
/// the right to the left.
#[test]
fn what_needs_no_parts_has_none() {
    let one = look(6, black(), false);
    let line = |looks: &[TextRun]| PlacedLine::new(shaped(MIXED, &MIXED_RUNS), looks);
    assert!(painted(&line(std::slice::from_ref(&one))).is_empty());
    assert!(painted(&line(&[one.clone(), one.clone()])).is_empty());
    // Whatever two looks differ in, the end of the first is in the middle of the word.
    let others = [
        look(6, white(), false),
        look(6, black(), true),
        TextRun {
            background_color: Some(white()),
            ..one.clone()
        },
        TextRun {
            strikethrough: Some(StrikethroughStyle::default()),
            ..one.clone()
        },
    ];
    for other in others {
        assert_eq!(painted(&line(&[one.clone(), other])).len(), 4);
    }
    let other = look(6, white(), false);
    let plain = shaped("\u{e7}\u{e7}\u{e7}\u{e7}\u{e7}\u{e7}", &[(0..12, false)]);
    assert!(painted(&PlacedLine::new(plain, &[one, other])).is_empty());
}

/// The mark under the letter is underlined and the letter is not: what has no width of its own has
/// no line, which would be drawn beside it.
#[test]
fn what_has_no_width_is_not_underlined() {
    let looks = [look(2, black(), false), look(2, white(), true)];
    let runs = vec![vec![glyph(2, 0.0)], vec![glyph(0, 0.0)]];
    let line = PlacedLine::new(line("\u{5d1}\u{5b8}", runs, 10.0), &looks);
    let expected = [
        (white(), false, vec![2], px(0.0)..px(0.0)),
        (black(), false, vec![0], px(0.0)..px(10.0)),
    ];
    assert_eq!(painted(&line), expected);
}

#[test]
fn a_line_without_right_to_left_text_is_the_framework_s() {
    let text = "a\u{e7}\u{e3}o \u{4e2d}";
    let line = placed(text, &[(0..text.len(), false)]);
    assert!(line.cells.is_empty());
    for at in 0..=text.len() {
        assert_eq!(line.x_for_index(at), line.line.x_for_index(at), "{at}");
        let x = px(at as f32 * 7.0);
        assert_eq!(
            line.closest_index_for_x(x),
            line.line.closest_index_for_x(x)
        );
    }
    // One place, also when nothing is in it.
    assert_eq!(places(&line, 1..3), [px(10.0)..px(20.0)]);
    assert_eq!(places(&line, 3..3), [px(20.0)..px(20.0)]);
}
