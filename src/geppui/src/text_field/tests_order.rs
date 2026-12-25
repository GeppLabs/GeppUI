//! What a field shows of a text with a character that turns the direction of what follows.
use gpui::TestAppContext;

use crate::TextField;
use crate::testing::ViewTest;

/// It is drawn as a mark; the text keeps it, and the caret goes past it as past one character.
#[gpui::test]
fn what_turns_the_text_is_drawn_as_a_mark(cx: &mut TestAppContext) {
    let mut view = ViewTest::open(cx, (200.0, 40.0), |_, cx| TextField::new("name", cx));
    let text = "a\u{202e}bc";
    view.update(|field, _, cx| field.set_text(text, cx));
    view.read(|field, _| {
        assert_eq!(field.text(), text);
        let line = field.line.as_ref().expect("a drawn line");
        assert_eq!(line.text, "a\u{fffd}bc");
        let [before, after] = [1, 4].map(|at| line.x_for_index(at));
        assert_eq!(line.closest_index_for_x(after), 4);
        assert!(before < after);
    });
}
