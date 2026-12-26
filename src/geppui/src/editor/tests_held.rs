//! What the person was in the middle of in the editor when the button went up elsewhere, or when
//! the focus left.
use std::time::Duration;

use gpui::{
    AppContext, Context, Entity, EntityInputHandler, Focusable, IntoElement, Modifiers,
    MouseButton, ParentElement, Render, Styled, TestAppContext, Window, div, point, px,
};

use super::{CodeEditor, Selection};
use crate::button;
use crate::testing::ViewTest;

/// Two editors of one text, `notes` and `other`, and a button under those that are on screen.
struct Page {
    editors: [Entity<CodeEditor>; 2],
    shown: Vec<usize>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let shown = self.shown.iter().map(|at| {
            let editor = self.editors[*at].clone();
            div().w(px(400.0)).h(px(120.0)).child(editor)
        });
        div()
            .size_full()
            .children(shown)
            .child(button("after").label("After"))
    }
}

/// The page with the first editor on screen.
fn page(cx: &mut TestAppContext, text: &str) -> ViewTest<Page> {
    let mut view = ViewTest::open(cx, (480.0, 320.0), |_, cx| {
        let notes = cx.new(|cx| {
            let mut editor = CodeEditor::new("notes", cx);
            editor.set_text(text, cx);
            editor
        });
        let other = cx.new(|cx| CodeEditor::shared_view("other", &notes, cx));
        Page {
            editors: [notes, other],
            shown: vec![0],
        }
    });
    view.activate();
    view
}

fn show(view: &mut ViewTest<Page>, editors: Vec<usize>) {
    view.update(|page, _, cx| {
        page.shown = editors;
        cx.notify();
    });
}

fn selection(view: &ViewTest<Page>) -> Selection {
    view.read(|page, cx| page.editors[0].read(cx).selection())
}

fn text(view: &ViewTest<Page>) -> String {
    view.read(|page, cx| page.editors[0].read(cx).text().to_owned())
}

/// The input method shows `word` in the first editor, and may still change it.
fn compose(view: &mut ViewTest<Page>, word: &str) {
    view.update(|page, window, cx| {
        page.editors[0].update(cx, |editor, cx| {
            editor.replace_and_mark_text_in_range(None, word, None, window, cx);
        });
    });
}

/// The editor did not hear the button go up.
#[gpui::test]
fn a_selection_goes_on_only_while_the_button_is_held(cx: &mut TestAppContext) {
    let mut view = page(cx, "one two three four five six seven eight nine ten");
    let start = view.bounds("notes").origin + point(px(120.0), px(8.0));
    view.cx()
        .simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    let mut selected = |by: f32, held: Option<MouseButton>| {
        let at = start + point(px(by), px(0.0));
        view.cx().simulate_mouse_move(at, held, Modifiers::none());
        view.settle();
        let selection = selection(&view);
        selection.end() - selection.start()
    };
    let left = Some(MouseButton::Left);
    let first = selected(50.0, left);
    assert!(first > 0);
    assert!(selected(100.0, left) > first);
    let last = selected(80.0, left);
    assert_eq!(selected(150.0, None), last, "it was let go");
    assert_eq!(selected(180.0, left), last, "this press began elsewhere");
}

/// It left the screen in the middle of a selection that went on below its edge.
#[gpui::test]
fn an_editor_that_comes_back_does_not_go_on_selecting(cx: &mut TestAppContext) {
    let mut view = page(cx, &"one two\n".repeat(1_000));
    let notes = view.bounds("notes");
    let start = notes.origin + point(px(120.0), px(8.0));
    let below = notes.bottom_left() + point(px(120.0), px(30.0));
    let (left, none) = (MouseButton::Left, Modifiers::none());
    view.cx().simulate_mouse_down(start, left, none);
    view.cx().simulate_mouse_move(below, left, none);
    let first = selection(&view).end();
    view.settle();
    assert!(selection(&view).end() > first, "it scrolls by itself");
    show(&mut view, Vec::new());
    assert!(!view.exists("notes"));
    view.cx().simulate_mouse_up(below, left, none);
    let last = selection(&view);
    show(&mut view, vec![0]);
    view.advance(Duration::from_millis(100));
    view.assert_quiet();
    // The pointer comes over it with a button that was pressed elsewhere.
    view.cx().simulate_mouse_move(start, left, none);
    view.settle();
    assert_eq!(selection(&view), last);
}

/// Also when it is not drawn again as the focus leaves.
#[gpui::test]
fn a_word_being_composed_ends_as_the_focus_leaves(cx: &mut TestAppContext) {
    let mut view = page(cx, "one");
    for drawn in [true, false] {
        view.click("notes");
        view.press("ctrl-end");
        compose(&mut view, "k");
        view.update(|page, window, cx| {
            if !drawn {
                page.shown.clear();
            }
            let after = crate::focus::handle("after", window, cx);
            window.focus(&after, cx);
        });
        assert_eq!(view.exists("notes"), drawn);
        show(&mut view, vec![0]);
        // The focus comes back without a press, which would end the word by itself.
        view.update(|page, window, cx| {
            let editor = page.editors[0].focus_handle(cx);
            window.focus(&editor, cx);
        });
        view.type_text("b");
        assert_eq!(text(&view), "onekb", "the next letter comes after it");
        view.press("ctrl-z ctrl-z");
        assert_eq!(text(&view), "one", "each of them is a step");
    }
}

/// It had the focus when it left the screen, and has not when it comes back.
#[gpui::test]
fn an_editor_that_comes_back_leaves_a_word_in_another(cx: &mut TestAppContext) {
    let mut view = page(cx, "one");
    show(&mut view, vec![0, 1]);
    view.click("other");
    show(&mut view, vec![0]);
    view.click("notes");
    view.press("ctrl-end");
    compose(&mut view, "ka");
    show(&mut view, vec![0, 1]);
    compose(&mut view, "kan");
    assert_eq!(text(&view), "onekan");
}
