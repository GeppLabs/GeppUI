//! Boxes of a line with a right-to-left word, in a frame made by hand: the text system of the tests
//! lays every script out from the left to the right.
use super::*;
use crate::editor::folding::Hidden;
use crate::editor::view::Row;
use crate::metrics::Metrics;
use crate::placed_line::tests::placed;
use gpui::px;

/// `a`, a space and two Hebrew letters. On the screen the second of them comes before the first.
const LINE: &str = "a \u{5d0}\u{5d1}";

fn document() -> Document {
    Document::new(&format!("{LINE}\nb"))
}

fn frame() -> Frame {
    let row = Row {
        line: 0,
        row: 0,
        window: 0..LINE.len(),
        x0: px(0.0),
        substitutes: Vec::new(),
        shaped: placed(LINE, &[(0..2, false), (2..6, true)]),
        number: None,
    };
    Frame {
        gutter: Bounds::default(),
        decorations: Bounds::default(),
        hidden: Hidden::default(),
        placeholders: Vec::new(),
        text: Bounds::default(),
        origin: point(px(100.0), px(50.0)),
        line_height: px(20.0),
        advance: px(10.0),
        rows: vec![row],
        bars: Vec::new(),
        page_rows: 1,
        metrics: Metrics::default(),
    }
}

/// The left and the right edge of each box of `range`, from the start of the line.
fn boxes(range: Range<usize>, line_break: bool) -> Vec<Range<Pixels>> {
    let (doc, frame) = (document(), frame());
    let mut found = Vec::new();
    CodeEditor::each_box(&doc, &frame, range, line_break, |b| {
        assert_eq!((b.top(), b.bottom()), (px(50.0), px(70.0)));
        found.push(b.left() - frame.origin.x..b.right() - frame.origin.x);
    });
    found
}

#[test]
fn a_line_break_stands_at_the_right_end_of_the_line() {
    let (doc, frame) = (document(), frame());
    // The caret after the last letter is at the word's left end; the line's end is not.
    assert_eq!(CodeEditor::x_for(&doc, &frame, 6), px(20.0));
    assert_eq!(CodeEditor::right_of(&doc, &frame, 0), px(40.0));
    // The word and the break are side by side; its second letter and the break are not.
    assert_eq!(boxes(2..6, true), [px(20.0)..px(50.0)]);
    assert_eq!(boxes(4..6, true), [px(20.0)..px(30.0), px(40.0)..px(50.0)]);
    assert_eq!(boxes(6..6, true), [px(40.0)..px(50.0)], "the break alone");
}

#[test]
fn the_left_end_of_a_character_is_where_its_drawing_starts() {
    let (doc, frame) = (document(), frame());
    let left = |offset| CodeEditor::left_of(&doc, &frame, offset);
    assert_eq!([0, 2, 4].map(left), [px(0.0), px(30.0), px(20.0)]);
    // In a line that is not drawn, by its columns.
    assert_eq!(left(7), px(0.0));
}

#[test]
fn a_part_of_a_right_to_left_word_has_a_box_of_its_own() {
    assert_eq!(boxes(2..6, false), [px(20.0)..px(40.0)]);
    assert_eq!(boxes(4..6, false), [px(20.0)..px(30.0)]);
    let (latin, first_letter) = (px(0.0)..px(20.0), px(30.0)..px(40.0));
    assert_eq!(boxes(0..4, false), [latin, first_letter]);
}
