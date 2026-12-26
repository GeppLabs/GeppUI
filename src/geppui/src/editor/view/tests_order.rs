//! What the editor shows, and tells assistive technology, of a line with a character that changes
//! the order of the text without being seen. The text itself keeps it.
use gpui::TestAppContext;

use super::{CodeEditor, display_text, from_display, to_display};
use crate::testing::ViewTest;

/// Of each form: one that turns what follows, a letter nobody sees, a control character without a
/// picture of its own, and a separator of lines.
const UNSEEN: [char; 8] = [
    '\u{202e}', '\u{2066}', '\u{200e}', '\u{200f}', '\u{61c}', '\u{70f}', '\u{85}', '\u{2028}',
];

/// The mark of U+061C takes a byte more than it does; the places of the others are in `view.rs`.
#[test]
fn a_mark_of_more_bytes_keeps_every_place() {
    let line = "a\u{61c}bc";
    let (shown, marks) = display_text(line, 0..line.len(), 4);
    assert_eq!(shown, "a\u{fffd}bc");
    let places = [0, 1, 3, 4, 5];
    let drawn = places.map(|at| to_display(&marks, at));
    assert_eq!(drawn, [0, 1, 4, 5, 6]);
    assert_eq!(drawn.map(|at| from_display(&marks, at)), places);
}

#[gpui::test]
fn what_is_not_seen_has_a_mark_of_its_own_place(cx: &mut TestAppContext) {
    let mut view = ViewTest::open(cx, (400.0, 100.0), |_, cx| CodeEditor::new("code", cx));
    view.activate();
    view.click("code");
    for unseen in UNSEEN {
        let text = format!("x{unseen} 1 - 2");
        view.update(|editor, _, cx| editor.set_text(&text, cx));
        let shown = view.elements().into_iter().find(|e| e.id == "code");
        let read = shown.and_then(|e| e.value);
        assert_eq!(read.as_deref(), Some("x\u{fffd} 1 - 2"), "{unseen:?}");
        view.read(|editor, _| {
            let line = &editor.frame.as_ref().expect("a drawn frame").rows[0].shaped;
            assert_eq!(line.text, "x\u{fffd} 1 - 2");
            assert_eq!(&*editor.text(), text);
        });
        // The caret goes past it as past one character, and what is copied has it.
        view.press("ctrl-home right shift-right ctrl-c right right");
        let head = view.read(|editor, _| editor.selection().head);
        assert_eq!(head, 1 + unseen.len_utf8() + 1, "{unseen:?}");
        let copied = view.cx().read_from_clipboard().and_then(|c| c.text());
        assert_eq!(copied, Some(unseen.to_string()));
    }
}

/// A control character keeps the picture that it always had, for assistive technology too.
#[gpui::test]
fn a_control_character_is_read_as_its_picture(cx: &mut TestAppContext) {
    let mut view = ViewTest::open(cx, (400.0, 100.0), |_, cx| CodeEditor::new("code", cx));
    view.update(|editor, _, cx| editor.set_text("a\tb\u{b}c\u{7f}", cx));
    let shown = view.elements().into_iter().find(|e| e.id == "code");
    let read = shown.and_then(|e| e.value);
    assert_eq!(read.as_deref(), Some("a\tb\u{240b}c\u{2421}"));
}

/// Only the beginning of a long line is told, and what is drawn of a blank letter there depends on
/// the whole line.
#[gpui::test]
fn what_is_told_of_a_long_line_has_the_marks_of_the_whole_line(cx: &mut TestAppContext) {
    let mut view = ViewTest::open(cx, (400.0, 100.0), |_, cx| CodeEditor::new("code", cx));
    for (last, first) in [("\u{5d0}", '\u{fffd}'), ("b", '\u{3164}')] {
        let text = format!("\u{3164}{}{last}", "a".repeat(2000));
        view.update(|editor, _, cx| editor.set_text(&text, cx));
        let shown = view.elements().into_iter().find(|e| e.id == "code");
        let read = shown.and_then(|e| e.value).expect("what is told");
        assert_eq!(read.chars().next(), Some(first), "{last:?}");
        assert!((900..=1000).contains(&read.len()));
    }
}
