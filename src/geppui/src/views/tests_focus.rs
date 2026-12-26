//! The focus of a view that moves, and of a modal that closes.
use gpui::{Focusable, TestAppContext, point, px};

use super::Place;
use super::tests_program::{
    Desk, Draws, area, change, close, desk, focus_field, focused, move_to, open, place, set, text,
};
use crate::testing::ViewTest;

/// Opens the modal as a person does, from the control outside the view.
fn enlarge(view: &mut ViewTest<Desk>) {
    view.click("opener");
    assert_eq!(place(view), Place::Modal);
    assert_eq!(focused(view), "notes-modal-close");
}

#[gpui::test]
fn closing_the_modal_returns_the_view_and_the_focus(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    move_to(&mut view, "right");
    let outside = |view: &mut ViewTest<Desk>| {
        let corner = view.bounds("desk").origin + point(px(2.0), px(2.0));
        view.cx().simulate_click(corner, Default::default());
        view.settle();
    };
    type Leave = fn(&mut ViewTest<Desk>);
    let ways: [Leave; 2] = [
        |view| view.press("escape"),
        |view| view.click("notes-modal-close"),
    ];
    let mut closed = 0;
    let mut left = |view: &mut ViewTest<Desk>, way: &dyn Fn(&mut ViewTest<Desk>)| {
        enlarge(view);
        view.click("notes-field");
        way(view);
        closed += 1;
        assert_eq!(place(view), area("right"));
        assert!(!view.exists("notes-modal"));
        assert_eq!(view.bounds("notes"), view.bounds("right"));
        assert_eq!(focused(view), "opener");
        assert_eq!(view.read(|desk, _| desk.closed), closed);
    };
    for way in ways {
        left(&mut view, &way);
    }
    left(&mut view, &outside);
    // The program closes it, and does not hear of it.
    enlarge(&mut view);
    close(&mut view);
    assert_eq!(focused(&mut view), "opener");
    assert_eq!(view.read(|desk, _| desk.closed), 3);
}

#[gpui::test]
fn a_view_moved_while_typing_keeps_its_field(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    view.click("notes-field");
    view.type_text("a");
    move_to(&mut view, "right");
    view.type_text("b");
    open(&mut view);
    view.type_text("c");
    close(&mut view);
    view.type_text("d");
    open(&mut view);
    move_to(&mut view, "left");
    view.type_text("e");
    assert_eq!(text(&view), "abcde");
    let blurs = view.read(|desk, cx| desk.content.read(cx).blurs);
    assert_eq!(blurs, 0, "the field had the focus all the time");
}

/// The control that opened it is in the view too, and the person went on to the field.
#[gpui::test]
fn a_focus_that_stayed_in_the_view_is_not_taken_back(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    view.update(|_, window, cx| {
        let first = crate::focus::handle("notes-first", window, cx);
        window.focus(&first, cx);
    });
    open(&mut view);
    assert_eq!(focused(&mut view), "notes-first");
    view.click("notes-field");
    view.press("escape");
    assert_eq!(place(&view), area("left"));
    assert_eq!(focused(&mut view), "notes-field");
    // From the dialog's own button it goes back to what opened it.
    view.click("notes-field");
    open(&mut view);
    view.click("notes-modal-close");
    assert_eq!(focused(&mut view), "notes-field");
}

#[gpui::test]
fn without_its_opener_the_focus_stays_in_the_view(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    enlarge(&mut view);
    set(&mut view, |desk| desk.opener = false);
    view.click("notes-field");
    view.press("escape");
    assert_eq!(focused(&mut view), "notes-field");
    let blurs = view.read(|desk, cx| desk.content.read(cx).blurs);
    assert_eq!(blurs, 0);
    // On the dialog's button it has nowhere to stay: the view's first control has it.
    set(&mut view, |desk| desk.opener = true);
    enlarge(&mut view);
    set(&mut view, |desk| desk.opener = false);
    view.press("escape");
    assert_eq!(focused(&mut view), "notes-first");
}

/// Nothing had the focus as the modal closed, and what opened it is not on screen.
#[gpui::test]
fn a_modal_closed_without_a_focus_gives_it_to_the_view(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    enlarge(&mut view);
    set(&mut view, |desk| desk.opener = false);
    view.update(|desk, window, cx| {
        window.blur(cx);
        desk.notes.clone().close_modal(window, cx);
    });
    assert_eq!(focused(&mut view), "notes-first");
}

/// It is on screen behind the modal, and not in the frame without the modal.
#[gpui::test]
fn an_opener_that_goes_with_the_modal_does_not_get_the_focus(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    enlarge(&mut view);
    view.click("notes-field");
    view.update(|desk, window, cx| {
        desk.opener = false;
        desk.notes.clone().close_modal(window, cx);
    });
    assert_eq!(focused(&mut view), "notes-field");
}

/// The other way round: it comes back in that frame.
#[gpui::test]
fn an_opener_that_comes_back_with_the_area_has_the_focus(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    enlarge(&mut view);
    set(&mut view, |desk| desk.opener = false);
    view.click("notes-field");
    view.update(|desk, window, cx| {
        desk.opener = true;
        desk.notes.clone().close_modal(window, cx);
    });
    assert_eq!(focused(&mut view), "opener");
}

/// Nothing is drawn for the modal then: the area with the view settles the focus.
#[gpui::test]
fn a_modal_that_is_drawn_only_while_it_is_open_gives_the_focus_back(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    set(&mut view, |desk| desk.modal = Draws::Open);
    enlarge(&mut view);
    view.press("escape");
    assert_eq!(focused(&mut view), "opener");
    enlarge(&mut view);
    set(&mut view, |desk| desk.opener = false);
    view.press("escape");
    assert_eq!(focused(&mut view), "notes-first");
}

#[gpui::test]
fn a_control_focused_after_the_open_has_the_focus(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    view.click("opener");
    close(&mut view);
    view.update(|desk, window, cx| {
        desk.notes.clone().open_modal(window, cx);
        focus_field(desk, window, cx);
    });
    assert_eq!(focused(&mut view), "notes-field");
    view.press("escape");
    assert_eq!(focused(&mut view), "opener");
}

/// A program refuses the close.
#[gpui::test]
fn a_modal_reopened_as_it_closes_keeps_the_keyboard(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    for on_screen in [true, false] {
        enlarge(&mut view);
        view.click("notes-field");
        set(&mut view, |desk| {
            desk.refuses = true;
            desk.opener = on_screen;
            desk.closed = 0;
        });
        view.press("escape");
        assert_eq!(place(&view), Place::Modal);
        assert_eq!(view.read(|desk, _| desk.closed), 1);
        assert_eq!(focused(&mut view), "notes-field");
        let blurs = view.read(|desk, cx| desk.content.read(cx).blurs);
        assert_eq!(
            blurs,
            usize::from(!on_screen),
            "only the close before took it"
        );
        // What opened it first has the focus back, when it closes at last.
        set(&mut view, |desk| {
            desk.refuses = false;
            desk.opener = true;
        });
        view.press("escape");
        assert_eq!(focused(&mut view), "opener", "on screen: {on_screen}");
    }
    // A control that the program focused between the two has it instead.
    enlarge(&mut view);
    view.click("notes-field");
    view.update(|desk, window, cx| {
        let notes = desk.notes.clone();
        notes.close_modal(window, cx);
        window.focus(&desk.home, cx);
        notes.open_modal(window, cx);
    });
    assert_eq!(focused(&mut view), "notes-field");
    view.press("escape");
    assert_eq!(focused(&mut view), "home");
}

/// The program took the focus out of the modal before both.
#[gpui::test]
fn a_modal_reopened_without_the_focus_takes_it(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    enlarge(&mut view);
    view.update(|desk, window, cx| {
        let notes = desk.notes.clone();
        window.focus(&desk.home, cx);
        notes.close_modal(window, cx);
        notes.open_modal(window, cx);
    });
    assert_eq!(focused(&mut view), "notes-modal-close");
    view.press("escape");
    assert_eq!(focused(&mut view), "home");
    // Or took it from the window.
    enlarge(&mut view);
    view.update(|desk, window, cx| {
        let notes = desk.notes.clone();
        window.blur(cx);
        notes.close_modal(window, cx);
        notes.open_modal(window, cx);
    });
    assert_eq!(focused(&mut view), "notes-modal-close");
    view.press("escape");
    assert_eq!(focused(&mut view), "opener");
    // One that the program puts on a control of the view in between stays there.
    enlarge(&mut view);
    view.update(|desk, window, cx| {
        let notes = desk.notes.clone();
        window.focus(&desk.home, cx);
        notes.close_modal(window, cx);
        focus_field(desk, window, cx);
        notes.open_modal(window, cx);
    });
    assert_eq!(focused(&mut view), "notes-field");
}

/// The modal above it has the focus all the time.
#[gpui::test]
fn a_modal_reopened_under_another_keeps_its_opener(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    enlarge(&mut view);
    view.click("notes-first");
    view.click("other-control");
    view.update(|desk, window, cx| {
        let notes = desk.notes.clone();
        notes.close_modal(window, cx);
        notes.open_modal(window, cx);
    });
    assert_eq!(place(&view), Place::Modal);
    assert_eq!(focused(&mut view), "other-control");
    view.press("escape");
    assert_eq!(focused(&mut view), "notes-first");
    view.press("escape");
    assert_eq!(focused(&mut view), "opener");
}

/// Neither an area nor the modal was drawn since it closed, so nothing asked where the focus goes.
#[gpui::test]
fn a_modal_opened_after_a_frame_without_the_view_starts_anew(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    set(&mut view, |desk| {
        desk.modal = Draws::Open;
        desk.areas.clear();
    });
    enlarge(&mut view);
    view.click("notes-field");
    view.press("escape");
    assert!(!view.exists("notes"));
    assert_eq!(focused(&mut view), "opener");
    enlarge(&mut view);
}

/// The person is faster than the window.
#[gpui::test]
fn a_modal_closed_twice_before_a_frame_says_so_once(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    enlarge(&mut view);
    view.cx().update(|window, cx| {
        for _ in 0..2 {
            crate::layers::escape(window, cx);
        }
    });
    view.settle();
    assert_eq!(place(&view), area("left"));
    assert_eq!(view.read(|desk, _| desk.closed), 1);
    assert_eq!(focused(&mut view), "opener");
}

/// The program does not draw it any more, and did not close it.
#[gpui::test]
fn a_view_that_goes_with_its_modal_leaves_nothing(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    enlarge(&mut view);
    set(&mut view, |desk| {
        desk.modal = Draws::Never;
        desk.areas.clear();
    });
    assert!(view.layers().is_empty());
    assert_eq!(focused(&mut view), "home");
}

/// The window has the control `aside`, and it is no place for the focus of the view.
#[gpui::test]
fn without_opener_view_or_control_the_window_keeps_the_keyboard(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    enlarge(&mut view);
    set(&mut view, |desk| {
        desk.opener = false;
        desk.areas.clear();
    });
    assert!(view.exists("aside"));
    view.press("escape");
    assert_eq!(place(&view), area("left"));
    assert_eq!(focused(&mut view), "home");
    // The area comes later. The focus is the window's by then, and stays.
    set(&mut view, |desk| desk.areas = vec!["left"]);
    assert_eq!(focused(&mut view), "home");
    // The view is there and has no control.
    open(&mut view);
    view.update(|_, window, cx| {
        let close = crate::focus::handle("notes-modal-close", window, cx);
        window.focus(&close, cx);
    });
    change(&mut view, |notes| notes.controls = false);
    view.update(|desk, window, cx| {
        desk.home = cx.focus_handle();
        desk.notes.clone().close_modal(window, cx);
    });
    assert!(view.exists("notes") && !view.exists("notes-first"));
    assert_eq!(focused(&mut view), "home");
}

#[gpui::test]
fn a_move_out_of_the_modal_takes_the_focus_along(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    enlarge(&mut view);
    view.click("notes-field");
    move_to(&mut view, "right");
    assert_eq!(focused(&mut view), "notes-field");
    enlarge(&mut view);
    move_to(&mut view, "left");
    assert_eq!(focused(&mut view), "notes-first");
    // Also into the area that it came from.
    enlarge(&mut view);
    view.click("notes-field");
    move_to(&mut view, "left");
    assert_eq!(place(&view), area("left"));
    assert_eq!(focused(&mut view), "notes-field");
    // A focus outside the view is not touched by a move from area to area.
    view.click("opener");
    close(&mut view);
    move_to(&mut view, "right");
    assert_eq!(focused(&mut view), "opener");
}

#[gpui::test]
fn a_focus_that_the_program_moves_as_the_modal_closes_stays(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    for before in [true, false] {
        enlarge(&mut view);
        view.update(|desk, window, cx| {
            if before {
                window.focus(&desk.home, cx);
            }
            desk.notes.clone().close_modal(window, cx);
            if !before {
                window.focus(&desk.home, cx);
            }
        });
        assert_eq!(focused(&mut view), "home", "moved before: {before}");
    }
}

/// The keyboard is the upper one's.
#[gpui::test]
fn a_modal_that_closes_under_another_leaves_the_focus(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    enlarge(&mut view);
    view.click("notes-first");
    assert!(view.exists("other-modal"));
    view.click("other-control");
    close(&mut view);
    assert_eq!(place(&view), area("left"));
    assert_eq!(focused(&mut view), "other-control");
    // What opened the upper one is in its area by now, and has the focus back.
    view.press("escape");
    assert!(!view.exists("other-modal"));
    assert_eq!(focused(&mut view), "notes-first");
}

/// The program asks something in the place of the modal that the person closed.
#[gpui::test]
fn a_modal_opened_as_another_closes_has_the_keyboard(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    for draws in [Draws::Always, Draws::Open] {
        for on_screen in [true, false] {
            set(&mut view, |desk| {
                desk.modal = draws;
                desk.opener = true;
            });
            enlarge(&mut view);
            view.update(|desk, window, cx| {
                desk.opener = on_screen;
                desk.notes.clone().close_modal(window, cx);
                desk.other.clone().open_modal(window, cx);
            });
            assert_eq!(focused(&mut view), "other-modal-close");
            view.press("tab");
            assert_eq!(focused(&mut view), "other-control");
            view.press("escape");
            assert_eq!(place(&view), area("left"));
        }
    }
}

/// The menu takes the focus as it is drawn, in the frame without the modal.
#[gpui::test]
fn a_menu_opened_as_the_modal_closes_has_the_keyboard(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    for draws in [Draws::Always, Draws::Open] {
        for on_screen in [true, false] {
            set(&mut view, |desk| {
                desk.modal = draws;
                (desk.opener, desk.offers) = (true, false);
            });
            enlarge(&mut view);
            view.update(|desk, window, cx| {
                (desk.opener, desk.offers) = (on_screen, true);
                desk.notes.clone().close_modal(window, cx);
            });
            assert_eq!(focused(&mut view), "desk-item", "on screen: {on_screen}");
        }
    }
}

/// As a program does with something new, once that is on screen.
#[gpui::test]
fn a_control_focused_after_the_frame_without_the_modal_keeps_the_focus(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    enlarge(&mut view);
    view.update(|desk, window, cx| {
        desk.after = Some(crate::focus::handle("aside", window, cx));
        desk.notes.clone().close_modal(window, cx);
    });
    assert_eq!(focused(&mut view), "aside");
}

/// Nothing was drawn between the two, so nothing happened to the focus.
#[gpui::test]
fn a_modal_that_was_never_drawn_leaves_the_focus(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    view.click("notes-field");
    view.update(|desk, window, cx| {
        let notes = desk.notes.clone();
        notes.open_modal(window, cx);
        notes.close_modal(window, cx);
    });
    assert_eq!(place(&view), area("left"));
    assert_eq!(focused(&mut view), "notes-field");
}

#[gpui::test]
fn a_press_beside_its_controls_gives_the_view_the_focus(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    view.click("opener");
    close(&mut view);
    let within = |view: &mut ViewTest<Desk>| {
        view.update(|desk, window, cx| {
            let own = desk.notes.focus_handle(cx);
            (own.is_focused(window), own.contains_focused(window, cx))
        })
    };
    assert_eq!(within(&mut view), (false, false));
    let corner = view.bounds("notes").bottom_right() - point(px(3.0), px(3.0));
    view.cx().simulate_click(corner, Default::default());
    view.settle();
    assert_eq!(within(&mut view), (true, true));
    view.press("tab");
    assert_eq!(focused(&mut view), "notes-first");
    assert_eq!(within(&mut view), (false, true));
    // A program that knows no control of it puts the focus there too.
    view.click("aside");
    view.update(|desk, window, cx| {
        let own = desk.notes.focus_handle(cx);
        window.focus(&own, cx);
    });
    assert_eq!(within(&mut view), (true, true));
}
