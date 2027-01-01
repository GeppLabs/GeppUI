//! What a text area does with a text for which it has no room, and what the program hears of it.
use gpui::{
    ClipboardItem, EntityInputHandler, InputEvent, KeyDownEvent, KeyUpEvent, Keystroke,
    TestAppContext,
};

use super::tests::{Page, area, caret, compose, down, heard, page, paste, sent, set, text};
use super::{TextAreaEvent, UNITS_MAX};
use crate::keymap::text_field::Paste;
use crate::testing::ViewTest;

/// What the platform writes, by a key or without one.
fn write(view: &mut ViewTest<Page>, text: &str) {
    area(view, |area, window, cx| {
        area.replace_text_in_range(None, text, window, cx);
    });
}

/// Holds the key of a letter down: it writes the letter, and again for each of the `repeats`.
fn hold(view: &mut ViewTest<Page>, letter: &str, repeats: usize) {
    let keystroke = Keystroke {
        key: letter.to_owned(),
        ..Keystroke::default()
    };
    for is_held in std::iter::once(false).chain(std::iter::repeat_n(true, repeats)) {
        let down = KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held,
            prefer_character_input: false,
        };
        view.cx().update(|window, cx| {
            window.dispatch_event(down.to_platform_input(), cx);
        });
        write(view, letter);
    }
    view.cx().update(|window, cx| {
        window.dispatch_event(KeyUpEvent { keystroke }.to_platform_input(), cx);
    });
}

fn copied(view: &mut ViewTest<Page>, text: &str) {
    let item = ClipboardItem::new_string(text.to_owned());
    view.cx().write_to_clipboard(item);
}

#[gpui::test]
fn a_paste_goes_in_whole_or_not_at_all(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area.max_units(10));
    view.type_text("abcd");
    heard(&view);
    paste(&mut view, "1234567");
    assert_eq!(heard(&view), [TextAreaEvent::TooLong { over: 1 }]);
    assert_eq!(text(&view), "abcd");
    // What it takes the place of makes room, a line break is one unit, and a picture two.
    view.press("shift-left");
    paste(&mut view, "123\r\n5\u{1f600}");
    assert_eq!(heard(&view), [TextAreaEvent::Changed]);
    assert_eq!(caret(&view), "abc123\n5\u{1f600}|");
    paste(&mut view, "");
    assert_eq!(heard(&view), []);
}

#[gpui::test]
fn what_is_typed_and_composed_goes_in_as_far_as_there_is_room(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area.max_units(5));
    view.type_text("abcdefg");
    assert_eq!(text(&view), "abcde");
    view.press("shift-enter");
    assert_eq!(text(&view), "abcde");
    view.press("backspace backspace");
    compose(&mut view, "12\u{1f600}");
    assert_eq!(text(&view), "abc12\u{1f600}", "it is cut when it ends");
    view.press("left");
    assert_eq!(text(&view), "abc12");
    // The program is told by how much its own text was too long.
    let mut left_out = |text: &str| area(&mut view, |area, _, cx| area.set_text(text, cx));
    assert_eq!((left_out("12\r\n34"), left_out("1234\u{1f600}")), (0, 1));
    assert_eq!(text(&view), "1234", "no half of a picture");
    let most = page(cx, |area| area.max_units(usize::MAX));
    let most = most.read(|page, cx| page.area.read(cx).most_units);
    assert_eq!(most, UNITS_MAX);
}

#[gpui::test]
fn a_key_that_is_held_tells_once_that_there_is_no_room(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area.max_units(3));
    let no_room = |over: &[usize]| -> Vec<_> {
        let over = over.iter().copied();
        over.map(|over| TextAreaEvent::TooLong { over }).collect()
    };
    hold(&mut view, "a", 6);
    assert_eq!(text(&view), "aaa");
    let heard_all = heard(&view);
    assert_eq!(heard_all[..3], vec![TextAreaEvent::Changed; 3]);
    assert_eq!(heard_all[3..], no_room(&[1]));
    // The next one tells it again, as each letter does.
    hold(&mut view, "a", 6);
    hold(&mut view, "b", 0);
    assert_eq!(heard(&view), no_room(&[1, 1]));
    // So do the keys of a binding.
    copied(&mut view, "1");
    for keys in ["shift-enter", "ctrl-v"] {
        view.press_held(keys, 6);
        view.press_held(keys, 6);
        assert_eq!(heard(&view), no_room(&[1, 1]), "{keys}");
    }
    // Another text is told while the key of the last letter is still down.
    copied(&mut view, "12");
    view.type_text("cd");
    view.press_held("ctrl-v", 6);
    assert_eq!(heard(&view), no_room(&[1, 1, 2]));
    assert_eq!(text(&view), "aaa");
}

/// Nobody hears the key go up that was down when the focus left.
#[gpui::test]
fn after_the_focus_was_gone_a_held_key_tells_again(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area.max_units(3));
    view.type_text("aaa");
    heard(&view);
    let told = [TextAreaEvent::TooLong { over: 1 }];
    down(&mut view, "a", false);
    write(&mut view, "a");
    assert_eq!(heard(&view), told);
    view.update(|_, window, cx| window.blur(cx));
    view.settle();
    view.click("area");
    for told in [&told[..], &[]] {
        down(&mut view, "a", true);
        write(&mut view, "a");
        assert_eq!(heard(&view), told);
    }
}

/// A text without its end is not sent: the person sees first what is left of it.
#[gpui::test]
fn a_word_that_has_no_room_is_told_and_nothing_is_sent(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area.max_units(5).empties_itself());
    view.type_text("abc");
    heard(&view);
    compose(&mut view, "1234");
    area(&mut view, |area, _, cx| area.submit(cx));
    let told = [TextAreaEvent::Changed, TextAreaEvent::TooLong { over: 2 }];
    assert_eq!((heard(&view), text(&view)), (told.into(), "abc12".into()));
    area(&mut view, |area, _, cx| area.submit(cx));
    assert_eq!(heard(&view), [sent("abc12"), TextAreaEvent::Changed]);
}

/// The word that is being composed ends in its room before the platform writes somewhere else, whose place is
/// another one then.
#[gpui::test]
fn a_word_ends_before_an_input_somewhere_else(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area.max_units(6));
    // Before the word, after it, and over its end.
    for (place, after) in [(0..1, "xb12cd"), (7..8, "ab12cx"), (3..7, "ab1xd")] {
        set(&mut view, "abcd");
        view.press("left left");
        compose(&mut view, "1234");
        area(&mut view, |area, window, cx| {
            area.replace_text_in_range(Some(place.clone()), "x", window, cx);
        });
        assert_eq!(text(&view), after, "{place:?}");
        let changed = TextAreaEvent::Changed;
        let told = [changed.clone(), TextAreaEvent::TooLong { over: 2 }, changed];
        assert_eq!(heard(&view), told, "{place:?}");
    }
    // Another word begins there.
    set(&mut view, "abcd");
    compose(&mut view, "1234");
    area(&mut view, |area, window, cx| {
        area.replace_and_mark_text_in_range(Some(0..1), "x", None, window, cx);
        assert_eq!(area.marked_text_range(window, cx), Some(0..1));
    });
    assert_eq!(text(&view), "xbcd12");
}

/// What an input method writes in a part of its word leaves the rest of the word no way around its room.
#[gpui::test]
fn a_word_that_is_written_in_a_part_ends_as_a_whole(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area.max_units(6));
    let told = [TextAreaEvent::Changed, TextAreaEvent::TooLong { over: 2 }];
    set(&mut view, "abcd");
    compose(&mut view, "1234");
    area(&mut view, |area, window, cx| {
        area.replace_text_in_range(Some(5..6), "x", window, cx);
        assert_eq!(area.marked_text_range(window, cx), None);
    });
    assert_eq!(
        (text(&view), heard(&view)),
        ("abcd1x".into(), told.to_vec())
    );
    // So does a part that it composes again, with the caret where that ends.
    set(&mut view, "abcd");
    compose(&mut view, "1234");
    heard(&view);
    for (selected, caret) in [(None, 6..6), (Some(0..1), 5..6)] {
        area(&mut view, |area, window, cx| {
            area.replace_and_mark_text_in_range(Some(5..6), "x", selected, window, cx);
            assert_eq!(area.marked_text_range(window, cx), Some(4..8));
            let now = area.selected_text_range(false, window, cx);
            assert_eq!(now.map(|now| now.range), Some(caret));
        });
        assert_eq!(text(&view), "abcd1x34");
    }
    area(&mut view, |area, _, cx| area.submit(cx));
    assert_eq!(
        (text(&view), heard(&view)),
        ("abcd1x".into(), told.to_vec())
    );
}

#[gpui::test]
fn what_comes_without_a_key_tells_each_time_that_there_is_no_room(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area.max_units(4));
    view.type_text("abc");
    heard(&view);
    // An input method gives a word: what is over is told in all, after what went in.
    compose(&mut view, "12345");
    assert_eq!(heard(&view), []);
    write(&mut view, "12345");
    assert_eq!(text(&view), "abc1");
    let told = [TextAreaEvent::Changed, TextAreaEvent::TooLong { over: 4 }];
    assert_eq!(heard(&view), told);
    write(&mut view, "de");
    write(&mut view, "fgh");
    let told = [2, 3].map(|over| TextAreaEvent::TooLong { over });
    assert_eq!(heard(&view), told);
    // A paste that is chosen in a menu.
    copied(&mut view, "1");
    view.click("area");
    for _ in 0..2 {
        view.cx().dispatch_action(Paste);
    }
    assert_eq!(heard(&view), vec![TextAreaEvent::TooLong { over: 1 }; 2]);
}
