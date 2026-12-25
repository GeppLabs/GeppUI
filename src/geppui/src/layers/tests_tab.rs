//! The keyboard with layers open: where Tab and Shift+Tab go, and what has the focus when a dialog
//! opens.
use gpui::TestAppContext;

use super::behind_exclusive;
use super::tests::stack;
use super::tests_page::{ASK, LIST, Page, at, close, open, page, put, set, walk};
use crate::keymap::controls::dialog::CONTEXT;
use crate::testing::ViewTest;

#[gpui::test]
fn tab_from_behind_an_open_dialog_enters_it(cx: &mut TestAppContext) {
    let mut view = page(cx);
    assert_eq!(walk(&mut view, "tab", 3), ["before", "after", "before"]);
    open(&mut view, "ask");
    assert_eq!(
        at(&mut view),
        ASK[0],
        "the dialog takes the focus as it opens"
    );
    for behind in ["before", "after"] {
        put(&mut view, behind);
        assert_eq!(walk(&mut view, "tab", 1), [ASK[0]]);
        put(&mut view, behind);
        assert_eq!(walk(&mut view, "shift-tab", 1), [ASK[2]]);
    }
}

#[gpui::test]
fn shift_tab_from_the_first_control_goes_to_the_last(cx: &mut TestAppContext) {
    let mut view = page(cx);
    open(&mut view, "ask");
    let round = [ASK[2], ASK[1], ASK[0], ASK[2]];
    assert_eq!(walk(&mut view, "shift-tab", 4), round);
    let round = [ASK[0], ASK[1], ASK[2], ASK[0]];
    assert_eq!(walk(&mut view, "tab", 4), round);
}

#[gpui::test]
fn tab_cycles_inside_the_innermost_exclusive_layer(cx: &mut TestAppContext) {
    let mut view = page(cx);
    open(&mut view, "ask");
    open(&mut view, "later");
    assert_eq!(at(&mut view), "later-close");
    let round = ["later-yes", "later-close", "later-yes"];
    assert_eq!(walk(&mut view, "tab", 3), round);
    let round = ["later-close", "later-yes", "later-close"];
    assert_eq!(walk(&mut view, "shift-tab", 3), round);
    // Also when the focus is put in the dialog behind it, where that dialog hears the key. The
    // window's own next control is another one of that dialog.
    put(&mut view, ASK[0]);
    assert_eq!(walk(&mut view, "tab", 1), ["later-close"]);
    // The upper one closes, and Tab is of the lower one again.
    close(&mut view, "later");
    let round = [ASK[0], ASK[1], ASK[2], ASK[0]];
    assert_eq!(walk(&mut view, "tab", 4), round);
}

/// The menu keeps nothing of the keyboard, though it is open.
#[gpui::test]
fn tab_goes_round_a_dialog_over_an_open_menu(cx: &mut TestAppContext) {
    let mut view = page(cx);
    open(&mut view, "menu");
    open(&mut view, "ask");
    assert_eq!(stack(&mut view), ["menu", "ask"]);
    assert_eq!(at(&mut view), ASK[0]);
    let round = [ASK[1], ASK[2], ASK[0]];
    assert_eq!(walk(&mut view, "tab", 3), round);
    let round = [ASK[2], ASK[1], ASK[0]];
    assert_eq!(walk(&mut view, "shift-tab", 3), round);
}

#[gpui::test]
fn a_layer_without_controls_keeps_the_focus_on_its_panel(cx: &mut TestAppContext) {
    let mut view = page(cx);
    set(&mut view, |page, cx| {
        page.guard = Some((cx.focus_handle(), &[]));
    });
    let on_panel = |view: &mut ViewTest<Page>| {
        view.update(|page, window, _| {
            let panel = page.guard.as_ref();
            panel.is_some_and(|(panel, _)| panel.is_focused(window))
        })
    };
    for key in ["tab", "shift-tab"] {
        put(&mut view, "before");
        for _ in 0..2 {
            view.press(key);
            assert!(on_panel(&mut view), "after {key}: {}", at(&mut view));
        }
    }
    view.assert_quiet();
}

/// Going back from the last control of the window leads to the lower of two elements with one
/// handle, then to the control between them, to the upper one and to that control again: a round
/// that never comes to the dialog, nor back to where it began.
#[gpui::test]
fn a_handle_that_two_elements_track_does_not_hold_the_walk(cx: &mut TestAppContext) {
    let mut view = page(cx);
    set(&mut view, |page, cx| {
        page.twice = Some(cx.focus_handle().tab_stop(true));
    });
    open(&mut view, "ask");
    assert_eq!(at(&mut view), ASK[0]);
    view.press("shift-tab");
    let in_dialog = view.update(|_, window, _| {
        let around = window.context_stack();
        around.iter().any(|context| context.contains(CONTEXT))
    });
    assert!(in_dialog, "the focus is behind the dialog");
    assert_eq!(at(&mut view), "", "the dialog's panel has the focus");
    assert_eq!(walk(&mut view, "tab", 2), [ASK[0], ASK[1]]);
}

/// What a program asks before it moves the focus by itself.
#[gpui::test]
fn what_is_behind_an_exclusive_layer_is_known(cx: &mut TestAppContext) {
    let mut view = page(cx);
    let behind = |view: &mut ViewTest<Page>, id: &'static str| {
        view.update(|_, window, cx| {
            let own = crate::focus::handle(id, window, cx);
            behind_exclusive(&own, window, cx)
        })
    };
    open(&mut view, "menu");
    assert!(!behind(&mut view, "before"), "a menu keeps no keyboard");
    close(&mut view, "menu");
    open(&mut view, "ask");
    open(&mut view, "ask-menu");
    assert!(behind(&mut view, "before"));
    assert!(!behind(&mut view, ASK[1]), "it is in the dialog");
    assert!(!behind(&mut view, "menu-a"), "and so is its menu");
    // Another dialog opens over that one.
    open(&mut view, "later");
    assert!(behind(&mut view, ASK[1]) && !behind(&mut view, "later-yes"));
    close(&mut view, "later");
    close(&mut view, "ask");
    assert!(!behind(&mut view, "before"));
}

/// A popover does not keep the keyboard.
#[gpui::test]
fn tab_leaves_a_popover(cx: &mut TestAppContext) {
    let mut view = page(cx);
    open(&mut view, "menu");
    assert_eq!(
        at(&mut view),
        "menu-a",
        "a menu takes the focus as it opens"
    );
    let round = ["menu-b", "before", "after", "menu-a"];
    assert_eq!(walk(&mut view, "tab", 4), round);
}

#[gpui::test]
fn the_arrows_still_cycle_a_menu(cx: &mut TestAppContext) {
    for around in [None, Some("ask")] {
        let mut view = page(cx);
        if let Some(dialog) = around {
            open(&mut view, dialog);
        }
        open(&mut view, around.map_or("menu", |_| "ask-menu"));
        assert_eq!(at(&mut view), "menu-a");
        let round = ["menu-b", "menu-a", "menu-b"];
        assert_eq!(walk(&mut view, "down", 3), round);
    }
}

/// The controls of a layer opened in the dialog are in its round.
#[gpui::test]
fn tab_goes_through_the_layers_opened_in_the_dialog(cx: &mut TestAppContext) {
    let mut view = page(cx);
    open(&mut view, "ask");
    open(&mut view, "ask-menu");
    assert_eq!(at(&mut view), "menu-a");
    let round = ["menu-b", ASK[0], ASK[1], ASK[2], "menu-a"];
    assert_eq!(walk(&mut view, "tab", 5), round);
    let round = [ASK[2], ASK[1], ASK[0], "menu-b", "menu-a"];
    assert_eq!(walk(&mut view, "shift-tab", 5), round);
}

/// The select is the dialog's last control: the window's own next one is behind the dialog.
#[gpui::test]
fn tab_on_an_open_list_closes_it_and_moves_on_inside_the_dialog(cx: &mut TestAppContext) {
    let mut view = page(cx);
    open(&mut view, "ask");
    for (key, next) in [("tab", ASK[0]), ("shift-tab", ASK[1])] {
        open(&mut view, LIST);
        assert_eq!(stack(&mut view), ["ask", LIST]);
        assert_eq!(walk(&mut view, key, 1), [next]);
        assert_eq!(stack(&mut view), ["ask"], "the list is closed");
    }
}

/// The dialog opens in a band below a layer that has the keyboard. It leaves the focus where the
/// person is, however often it is drawn, and takes it once nothing is above it.
#[gpui::test]
fn a_dialog_behind_another_exclusive_layer_waits_for_the_focus(cx: &mut TestAppContext) {
    for (first, then) in [(None, ASK[0]), (Some(ASK[1]), ASK[1])] {
        let mut view = page(cx);
        set(&mut view, |page, cx| {
            page.first = first;
            page.guard = Some((cx.focus_handle(), &["guard-no", "guard-yes"]));
        });
        put(&mut view, "guard-no");
        open(&mut view, "ask");
        assert_eq!(stack(&mut view), ["ask", "guard"]);
        assert_eq!(at(&mut view), "guard-no");
        set(&mut view, |_, _| {});
        assert_eq!(at(&mut view), "guard-no");
        set(&mut view, |page, _| page.guard = None);
        assert_eq!(at(&mut view), then);
        // Once: a focus that is moved later stays where it is.
        put(&mut view, "before");
        set(&mut view, |_, _| {});
        assert_eq!(at(&mut view), "before");
    }
}
