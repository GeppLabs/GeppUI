//! What a field shows, and tells assistive technology, of a text with a character that changes the
//! order of the others without being seen.
use gpui::TestAppContext;

use crate::TextField;
use crate::testing::ViewTest;

/// It is drawn as a mark; the text keeps it, and the caret goes past it as past one character.
#[gpui::test]
fn what_turns_the_text_is_drawn_as_a_mark(cx: &mut TestAppContext) {
    let mut view = ViewTest::open(cx, (200.0, 40.0), |_, cx| TextField::new("name", cx));
    view.click("name");
    for unseen in [
        '\u{202e}', '\u{2066}', '\u{200f}', '\u{61c}', '\u{70f}', '\u{85}', '\u{b}',
    ] {
        let text = format!("a{unseen}bc");
        view.update(|field, _, cx| field.set_text(&text, cx));
        let read = view.elements().into_iter().find(|e| e.id == "name");
        let read = read.and_then(|e| e.value);
        assert_eq!(read.as_deref(), Some("a\u{fffd}bc"), "{unseen:?}");
        view.read(|field, _| {
            assert_eq!(field.text(), text);
            let line = field.line.as_ref().expect("a drawn line");
            assert_eq!(line.text, "a\u{fffd}bc");
            let [before, after] = [1, 4].map(|at| line.x_for_index(at));
            assert_eq!(line.closest_index_for_x(after), 4);
            assert!(before < after);
        });
        // What is typed after it stands after it.
        view.press("home right right");
        view.type_text("-");
        view.read(|field, _| assert_eq!(field.text(), format!("a{unseen}-bc")));
    }
}
