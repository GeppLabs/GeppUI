//! What the editor shows, and tells assistive technology, of a line with a character that changes
//! the order of the text without being seen. The text itself keeps it.
use gpui::TestAppContext;

use super::{CodeEditor, display_text, from_display, to_display};
use crate::editor::Language;
use crate::testing::{RenderProbe, ViewTest};

/// Of each form: one that turns what follows, a letter nobody sees, a control character without a
/// picture of its own, and a separator of lines.
const UNSEEN: [char; 8] = [
    '\u{202e}', '\u{2066}', '\u{200e}', '\u{200f}', '\u{61c}', '\u{70f}', '\u{85}', '\u{2028}',
];

/// The mark of U+061C takes a byte more than it does; the places of the others are in `view.rs`.
#[test]
fn a_mark_of_more_bytes_keeps_every_place() {
    let line = "a\u{61c}bc";
    let (shown, marks) = display_text(line, 0..line.len(), 4, false);
    assert_eq!(shown, "a\u{fffd}bc");
    let places = [0, 1, 3, 4, 5];
    let drawn = places.map(|at| to_display(&marks, at));
    assert_eq!(drawn, [0, 1, 4, 5, 6]);
    assert_eq!(drawn.map(|at| from_display(&marks, at)), places);
}

/// A letter with twenty marks between two lines of code: what is drawn and told of it has four, and the text,
/// a copy of it and a search have all.
#[gpui::test]
fn marks_over_a_letter_cover_no_other_line(cx: &mut TestAppContext) {
    let marks = |count: usize| "\u{301}".repeat(count);
    let code = "let allowed = is_signed;";
    let line = format!("e{} = 1", marks(20));
    let text = format!("{code}\n{line}\n{code}");
    let mut view = ViewTest::open(cx, (400.0, 100.0), |_, cx| CodeEditor::new("code", cx));
    view.activate();
    view.click("code");
    view.update(|editor, _, cx| editor.set_text(&text, cx));
    view.press("ctrl-home down");
    let shown = view.elements().into_iter().find(|e| e.id == "code");
    let read = shown.and_then(|e| e.value);
    let drawn = format!("e{}{} = 1", marks(4), "\u{fffd}".repeat(16));
    assert_eq!(read.as_deref(), Some(drawn.as_str()));
    view.press("ctrl-a ctrl-c");
    let copied = view.cx().read_from_clipboard().and_then(|c| c.text());
    assert_eq!(copied.as_deref(), Some(text.as_str()));
    view.read(|editor, _| {
        assert_eq!(&*editor.text(), text);
        let found = crate::editor::search::find_all(&editor.text(), &line, true, false, 9);
        assert_eq!(found.len(), 1);
    });
}

/// Each place is found from the last mark before it, and is where the text up to there ends as it is drawn.
#[test]
fn among_many_marks_every_place_is_kept() {
    let line = "\t\u{61c}ab\u{0}\t\t\u{5d0}\u{202e}c".repeat(20);
    let (shown, marks) = display_text(&line, 0..line.len(), 4, false);
    for (at, _) in line.char_indices() {
        let place = to_display(&marks, at);
        assert_eq!(place, display_text(&line, 0..at, 4, false).0.len(), "{at}");
        assert_eq!(from_display(&marks, place), at);
    }
    assert_eq!(to_display(&marks, line.len()), shown.len());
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

/// A blank that looks like the space of a command has a mark, in every view of the document, until the
/// program says that the document is prose. The text keeps it.
#[gpui::test]
fn another_blank_has_a_mark_in_what_is_no_prose(cx: &mut TestAppContext) {
    let mut view = ViewTest::open(cx, (400.0, 100.0), |_, cx| CodeEditor::new("code", cx));
    let text = "rm\u{a0}-r a\u{2003}b";
    view.update(|editor, _, cx| editor.set_text(text, cx));
    for (is_prose, says) in [
        (false, "rm\u{fffd}-r a\u{fffd}b"),
        (true, "rm\u{a0}-r a\u{fffd}b"),
        (false, "rm\u{fffd}-r a\u{fffd}b"),
    ] {
        view.update(|editor, _, cx| editor.set_prose(is_prose, cx));
        let shown = view.elements().into_iter().find(|e| e.id == "code");
        assert_eq!(shown.and_then(|e| e.value).as_deref(), Some(says));
        view.read(|editor, _| {
            let line = &editor.frame.as_ref().expect("a drawn frame").rows[0].shaped;
            assert_eq!(line.text, says);
            assert_eq!(&*editor.text(), text);
        });
    }
    // Said again, it tells nobody.
    let told = RenderProbe::new();
    let (editor, own) = (view.view().clone(), told.clone());
    let heard = view
        .cx()
        .update(|_, cx| cx.observe(&editor, move |_, _| own.bump()));
    for (is_prose, times) in [(false, 0), (true, 1), (true, 0)] {
        view.update(|editor, _, cx| editor.set_prose(is_prose, cx));
        assert_eq!(told.take(), times, "{is_prose}");
    }
    drop(heard);
}

/// What a person copies from there runs as code does.
#[gpui::test]
fn a_code_in_a_document_of_prose_is_no_prose(cx: &mut TestAppContext) {
    let mut view = ViewTest::open(cx, (400.0, 300.0), |_, cx| CodeEditor::new("code", cx));
    view.activate();
    let text = "a\u{a0}b\n```\nc\u{a0}d\n```\ne\u{a0}f";
    view.update(|editor, _, cx| {
        editor.set_text(text, cx);
        editor.set_language(Language::Markdown, cx);
        editor.set_prose(true, cx);
    });
    let says = ["a\u{a0}b", "```", "c\u{fffd}d", "```", "e\u{a0}f"];
    view.read(|editor, _| {
        let rows = &editor.frame.as_ref().expect("a drawn frame").rows;
        let shown: Vec<_> = rows.iter().map(|row| row.shaped.text.to_string()).collect();
        assert_eq!(shown, says);
        assert_eq!(&*editor.text(), text);
    });
    view.click("code");
    view.press("ctrl-home");
    for line in says {
        let shown = view.elements().into_iter().find(|e| e.id == "code");
        assert_eq!(shown.and_then(|e| e.value).as_deref(), Some(line));
        view.press("down");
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
    // In code it has a mark whatever else is there.
    view.update(|editor, _, cx| editor.set_prose(true, cx));
    for (last, first) in [("\u{5d0}", '\u{fffd}'), ("b", '\u{3164}')] {
        let text = format!("\u{3164}{}{last}", "a".repeat(2000));
        view.update(|editor, _, cx| editor.set_text(&text, cx));
        let shown = view.elements().into_iter().find(|e| e.id == "code");
        let read = shown.and_then(|e| e.value).expect("what is told");
        assert_eq!(read.chars().next(), Some(first), "{last:?}");
        assert!((900..=1000).contains(&read.len()));
    }
}
