//! What the person was in the middle of when the view moved, closed or left the screen.
use gpui::{EntityInputHandler, Modifiers, MouseButton, TestAppContext, point, px};

use super::tests_program::{
    Desk, area, close, desk, focus_field, focused, move_to, open, place, set, text,
};
use crate::testing::ViewTest;

/// The input method shows `word` in the field, and may still change it.
fn compose(view: &mut ViewTest<Desk>, word: &str) {
    view.update(|desk, window, cx| {
        let field = desk.content.read(cx).field.clone();
        field.update(cx, |field, cx| {
            field.replace_and_mark_text_in_range(None, word, None, window, cx);
        });
    });
}

#[gpui::test]
fn a_word_goes_on_being_composed_after_a_move(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    view.click("notes-field");
    view.type_text("a");
    compose(&mut view, "k");
    move_to(&mut view, "right");
    compose(&mut view, "ka");
    open(&mut view);
    assert_eq!(text(&view), "aka");
    view.update(|desk, window, cx| {
        let field = desk.content.read(cx).field.clone();
        field.update(cx, |field, cx| {
            field.replace_text_in_range(None, "\u{304b}", window, cx);
        });
    });
    assert_eq!(text(&view), "a\u{304b}");
    view.press("ctrl-z");
    assert_eq!(text(&view), "a", "the word is one step");
}

/// The focus goes back to what opened the modal, and the word stays as it stands: in an area that
/// shows it, or in none.
#[gpui::test]
fn a_word_being_composed_ends_as_the_modal_closes(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    for areas in [vec!["left"], Vec::new()] {
        let shown = !areas.is_empty();
        set(&mut view, |desk| desk.areas = areas);
        view.click("opener");
        view.click("notes-field");
        view.type_text("a");
        compose(&mut view, "k");
        view.press("escape");
        assert_eq!(place(&view), area("left"));
        assert_eq!(view.exists("notes-field"), shown);
        assert_eq!(focused(&mut view), "opener");
        // The program puts the focus there again, with no press that would end the word by itself.
        view.update(|desk, window, cx| {
            desk.notes.clone().open_modal(window, cx);
            focus_field(desk, window, cx);
        });
        view.type_text("b");
        assert_eq!(text(&view), "akb", "the next letter comes after it");
        view.press("ctrl-z ctrl-z");
        assert_eq!(text(&view), "a", "each of them is a step");
        view.press("ctrl-z escape");
        assert_eq!(text(&view), "");
    }
}

/// The framework tells no control of a focus that moves while the person is in another window.
#[gpui::test]
fn a_word_being_composed_ends_as_the_person_comes_back(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    set(&mut view, |desk| desk.areas.clear());
    view.click("opener");
    view.click("notes-field");
    view.type_text("a");
    compose(&mut view, "k");
    view.deactivate();
    close(&mut view);
    assert!(!view.exists("notes-field"));
    assert_eq!(text(&view), "ak");
    view.activate();
    view.update(|desk, window, cx| {
        desk.notes.clone().open_modal(window, cx);
        focus_field(desk, window, cx);
    });
    view.type_text("b");
    assert_eq!(text(&view), "akb", "the next letter comes after it");
}

/// The view left the screen before the button went up, or its place.
#[gpui::test]
fn a_selection_that_was_under_way_does_not_go_on(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    view.click("notes-field");
    view.type_text("one two three");
    // So far from the start of the text.
    let at = |view: &mut ViewTest<Desk>, by: f32| {
        let field = view.bounds("notes-field");
        field.origin + point(px(2.0 + by), field.size.height / 2.0)
    };
    let (left, none) = (MouseButton::Left, Modifiers::none());
    for away in [true, false] {
        let start = at(&mut view, 0.0);
        view.cx().simulate_mouse_down(start, left, none);
        if away {
            set(&mut view, |desk| desk.areas.clear());
            assert!(!view.exists("notes-field"));
            view.cx().simulate_mouse_up(start, left, none);
            set(&mut view, |desk| desk.areas = vec!["left", "right"]);
        } else {
            move_to(&mut view, "right");
        }
        // The pointer comes over it with a button held: pressed elsewhere, or all the time.
        let on = at(&mut view, 60.0);
        view.cx().simulate_mouse_move(on, left, none);
        view.type_text("X");
        assert_eq!(text(&view), "Xone two three", "away: {away}");
        view.press("ctrl-z");
        view.cx().simulate_mouse_up(on, left, none);
    }
}
