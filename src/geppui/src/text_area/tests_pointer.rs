//! What the pointer selects in a text area, and how the text scrolls with it.
use std::time::Duration;

use gpui::{
    Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, Point, TestAppContext, point, px,
};

use super::tests::{Page, area, caret, height, page, set, widen};
use crate::testing::ViewTest;

/// The place `across` letters from the left of the area and `down` lines from its top.
fn at(view: &mut ViewTest<Page>, across: f32, down: f32) -> Point<Pixels> {
    view.bounds("area").origin + point(px(across * 7.8), px(down * 20.0))
}

fn press(view: &mut ViewTest<Page>, position: Point<Pixels>, count: usize, shift: bool) {
    view.cx().simulate_event(MouseDownEvent {
        position,
        button: MouseButton::Left,
        click_count: count,
        modifiers: if shift {
            Modifiers::shift()
        } else {
            Modifiers::none()
        },
        ..Default::default()
    });
    view.settle();
}

fn drag(view: &mut ViewTest<Page>, position: Point<Pixels>) {
    view.cx()
        .simulate_mouse_move(position, MouseButton::Left, Modifiers::none());
    view.settle();
}

fn release(view: &mut ViewTest<Page>, position: Point<Pixels>) {
    view.cx().simulate_event(MouseUpEvent {
        position,
        button: MouseButton::Left,
        click_count: 1,
        ..Default::default()
    });
    view.settle();
}

#[gpui::test]
fn a_press_puts_the_caret_where_it_is(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area);
    widen(&mut view, 190.0);
    set(&mut view, "aaaa bbbb cccc dddd eeee ffff\nxy");
    for (across, down, expected) in [
        (2.1, 0.5, "aa|aa bbbb cccc dddd eeee ffff\nxy"),
        (1.0, 1.5, "aaaa bbbb cccc dddd e|eee ffff\nxy"),
        // Past the end of a line: before the blank that parts it from the next.
        (23.0, 0.5, "aaaa bbbb cccc dddd| eeee ffff\nxy"),
        (23.0, 2.5, "aaaa bbbb cccc dddd eeee ffff\nxy|"),
        (0.0, 2.5, "aaaa bbbb cccc dddd eeee ffff\n|xy"),
    ] {
        let place = at(&mut view, across, down);
        press(&mut view, place, 1, false);
        release(&mut view, place);
        assert_eq!(caret(&view), expected);
    }
    let place = at(&mut view, 2.0, 0.5);
    press(&mut view, place, 1, true);
    release(&mut view, place);
    assert_eq!(caret(&view), "aa[aa bbbb cccc dddd eeee ffff\n]xy");
}

#[gpui::test]
fn no_press_puts_the_caret_in_a_sign(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area);
    for sign in ["e\u{301}\u{302}", "\u{1f468}\u{200d}\u{1f467}"] {
        set(&mut view, &format!("{sign}b"));
        for half in 0..12 {
            let place = at(&mut view, half as f32 / 2.0 + 0.1, 0.5);
            press(&mut view, place, 1, false);
            release(&mut view, place);
            let head = area(&mut view, |area, _, _| area.state.selection().head);
            assert!([0, sign.len(), sign.len() + 1].contains(&head), "{head}");
        }
    }
}

/// The button went up where nobody heard it.
#[gpui::test]
fn a_move_without_the_button_selects_nothing(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area);
    set(&mut view, "one, two three");
    let start = at(&mut view, 1.0, 0.5);
    press(&mut view, start, 1, false);
    let to = at(&mut view, 3.0, 0.5);
    drag(&mut view, to);
    assert_eq!(caret(&view), "o[ne], two three");
    let on = at(&mut view, 8.0, 0.5);
    view.cx().simulate_mouse_move(on, None, Modifiers::none());
    view.settle();
    assert_eq!(caret(&view), "o[ne], two three");
}

/// It goes on by itself also when the pointer selects nothing new there.
#[gpui::test]
fn a_drag_past_the_lines_in_view_goes_on_to_the_last_one(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area.rows(3));
    set(&mut view, "10\n11\n12\n13\n14\n15\n16\n17");
    view.press("ctrl-home");
    let start = at(&mut view, 1.0, 0.5);
    press(&mut view, start, 1, false);
    // To the right of the last line in view, and then below it there.
    let inside = at(&mut view, 30.0, 2.5);
    drag(&mut view, inside);
    let (selected, asked) = (caret(&view), view.frames_requested());
    assert_eq!(selected, "1[0\n11\n12]\n13\n14\n15\n16\n17");
    let below = at(&mut view, 30.0, 5.0);
    drag(&mut view, below);
    assert_eq!(caret(&view), selected);
    assert!(view.frames_requested() > asked, "it goes on");
    for _ in 0..12 {
        view.advance(Duration::from_millis(40));
    }
    assert_eq!(caret(&view), "1[0\n11\n12\n13\n14\n15\n16\n17]");
    let (asked, _) = (view.frames_requested(), view.settle());
    assert_eq!(
        view.frames_requested(),
        asked,
        "at the last line it is quiet"
    );
}

#[gpui::test]
fn two_presses_take_a_word_and_three_a_paragraph(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area);
    set(&mut view, "one, two three\nfour five\nsix");
    let place = at(&mut view, 6.2, 0.5);
    press(&mut view, place, 2, false);
    assert_eq!(caret(&view), "one, [two] three\nfour five\nsix");
    // Held, it goes on by words, on both sides of the first one.
    let to = at(&mut view, 1.0, 1.5);
    drag(&mut view, to);
    assert_eq!(caret(&view), "one, [two three\nfour] five\nsix");
    let to = at(&mut view, 1.0, 0.5);
    drag(&mut view, to);
    assert_eq!(caret(&view), "[one, two] three\nfour five\nsix");
    release(&mut view, to);
    let place = at(&mut view, 6.0, 1.5);
    press(&mut view, place, 3, false);
    assert_eq!(caret(&view), "one, two three\n[four five\n]six");
    release(&mut view, place);
}

#[gpui::test]
fn a_drag_past_an_edge_scrolls_while_it_is_there(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area.rows(3));
    let lines: Vec<String> = (10..40).map(|n| n.to_string()).collect();
    set(&mut view, &lines.join("\n"));
    view.press("ctrl-home");
    let scrolled =
        |view: &ViewTest<Page>| view.read(|page, cx| -page.area.read(cx).scroll.offset().y);
    let start = at(&mut view, 1.0, 0.5);
    press(&mut view, start, 1, false);
    // Two lines below: the pointer stays, and the time goes on.
    let below = at(&mut view, 1.0, 5.0);
    drag(&mut view, below);
    assert_eq!(
        caret(&view),
        format!("1[0\n11\n1]{}", &lines.join("\n")[7..])
    );
    let mut last = scrolled(&view);
    for _ in 0..3 {
        view.advance(Duration::from_millis(40));
        assert!(scrolled(&view) > last);
        last = scrolled(&view);
    }
    assert!(last <= px(60.0), "a line in 40 ms: {last:?}");
    // The selection goes with it, to the last line in view.
    let selected = caret(&view);
    assert!(selected.contains("[0\n11\n12\n13"), "{selected}");
    // Back in the lines it stops, and nothing more is asked of the next frames.
    let inside = at(&mut view, 1.0, 1.0);
    drag(&mut view, inside);
    let last = scrolled(&view);
    view.advance(Duration::from_millis(400));
    assert_eq!(scrolled(&view), last);
    // Above, back to the first line and no further.
    let above = at(&mut view, 1.0, -3.0);
    drag(&mut view, above);
    for _ in 0..10 {
        view.advance(Duration::from_millis(40));
    }
    assert_eq!(scrolled(&view), px(0.0));
    let (asked, _) = (view.frames_requested(), view.settle());
    view.settle();
    assert_eq!(view.frames_requested(), asked, "at the edge it is quiet");
    release(&mut view, above);
    drag(&mut view, below);
    assert_eq!(scrolled(&view), px(0.0), "nobody holds the button for it");
}

/// The caret after a press at the end of a full line is drawn there, not at the start of the next one.
#[gpui::test]
fn a_press_after_a_line_that_goes_on_stays_in_it(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area);
    set(&mut view, &"a".repeat(60));
    assert_eq!(height(&mut view), px(60.0));
    let place = at(&mut view, 24.3, 0.5);
    press(&mut view, place, 1, false);
    release(&mut view, place);
    let (head, row) = area(&mut view, |area, _, _| {
        let head = area.state.selection().head;
        (head, area.row_of(head))
    });
    assert_eq!((head, row), (24, 0));
}
