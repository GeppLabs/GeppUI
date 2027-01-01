//! What a person does in a text area: the keys, what they send, and what goes in.
//!
//! The area is 200px wide, 10 of them its bar's, and each character of the tests' font is 7.8px wide: a
//! line has 24.
use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AppContext, ClipboardItem, Context, Entity, EntityInputHandler, InputEvent, InteractiveElement,
    IntoElement, KeyDownEvent, Keystroke, ParentElement, Pixels, Render, Styled, TestAppContext,
    Window, div, px,
};

use super::{TextArea, TextAreaEvent};
use crate::keymap::text_area::Submit;
use crate::testing::{ViewTest, counted};

/// The area in a column of a height, and a button after it.
pub(super) struct Page {
    pub(super) area: Entity<TextArea>,
    /// Another button beside the area, in a row.
    pub(super) in_row: bool,
    pub(super) width: f32,
    pub(super) height: f32,
    pub(super) heard: Rc<RefCell<Vec<TextAreaEvent>>>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let column = div().w(px(self.width)).h(px(self.height)).flex().flex_col();
        let column = match self.in_row {
            true => column.child(
                div()
                    .flex()
                    .child(self.area.clone())
                    .child(crate::button("beside").label("Beside")),
            ),
            false => column.child(self.area.clone()),
        };
        div()
            .size_full()
            .child(column)
            .child(crate::button("after").label("After"))
            .on_key_down(|event: &KeyDownEvent, window, cx| {
                if event.keystroke.key != "tab" {
                    return;
                }
                match event.keystroke.modifiers.shift {
                    false => crate::layers::focus_next(window, cx),
                    true => crate::layers::focus_previous(window, cx),
                }
                cx.stop_propagation();
            })
    }
}

pub(super) fn page(
    cx: &mut TestAppContext,
    make: impl FnOnce(TextArea) -> TextArea,
) -> ViewTest<Page> {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let hears = heard.clone();
    let mut view = ViewTest::open(cx, (640.0, 480.0), |_, cx| {
        let area = cx.new(|cx| make(TextArea::new("area", cx)));
        let hear = move |_: &mut Page, _, event: &TextAreaEvent, _: &mut Context<Page>| {
            hears.borrow_mut().push(event.clone());
        };
        cx.subscribe(&area, hear).detach();
        Page {
            area,
            in_row: false,
            width: 200.0,
            height: 400.0,
            heard,
        }
    });
    view.activate();
    view.click("area");
    view
}

pub(super) fn widen(view: &mut ViewTest<Page>, width: f32) {
    view.update(|page, _, cx| {
        page.width = width;
        cx.notify();
    });
    view.settle();
}

/// What the program has heard since the last time.
pub(super) fn heard(view: &ViewTest<Page>) -> Vec<TextAreaEvent> {
    view.read(|page, _| page.heard.take())
}

pub(super) fn area<R>(
    view: &mut ViewTest<Page>,
    change: impl FnOnce(&mut TextArea, &mut Window, &mut Context<TextArea>) -> R,
) -> R {
    let done = view.update(|page, window, cx| {
        let area = page.area.clone();
        area.update(cx, |area, cx| change(area, window, cx))
    });
    view.settle();
    done
}

pub(super) fn set(view: &mut ViewTest<Page>, text: &str) {
    area(view, |area, _, cx| area.set_text(text, cx));
}

pub(super) fn text(view: &ViewTest<Page>) -> String {
    view.read(|page, cx| page.area.read(cx).text().to_owned())
}

/// The text with `|` where the caret is, or with what is selected in brackets.
pub(super) fn caret(view: &ViewTest<Page>) -> String {
    view.read(|page, cx| {
        let area = page.area.read(cx);
        let (text, selection) = (area.text(), area.state.selection());
        let (start, end) = (selection.start(), selection.end());
        let (before, inside, after) = (&text[..start], &text[start..end], &text[end..]);
        match inside {
            "" => format!("{before}|{after}"),
            _ => format!("{before}[{inside}]{after}"),
        }
    })
}

/// The lines as they are drawn, each with its part of the text.
pub(super) fn rows(view: &ViewTest<Page>) -> Vec<String> {
    view.read(|page, cx| {
        let area = page.area.read(cx);
        let text = area.state.buffer();
        let rows = (0..area.rows.count()).map(|row| area.rows.range(row, text));
        rows.map(|row| text.slice(row).to_owned()).collect()
    })
}

pub(super) fn height(view: &mut ViewTest<Page>) -> Pixels {
    view.bounds("area").size.height
}

pub(super) fn paste(view: &mut ViewTest<Page>, text: &str) {
    view.cx()
        .write_to_clipboard(ClipboardItem::new_string(text.into()));
    view.press("ctrl-v");
}

/// The word that an input method is composing at the caret.
pub(super) fn compose(view: &mut ViewTest<Page>, word: &str) {
    area(view, |area, window, cx| {
        area.replace_and_mark_text_in_range(None, word, None, window, cx);
    });
}

/// A key goes down, or is down since before.
pub(super) fn down(view: &mut ViewTest<Page>, key: &'static str, is_held: bool) {
    let down = KeyDownEvent {
        keystroke: Keystroke::parse(key).expect("a key"),
        is_held,
        prefer_character_input: false,
    };
    view.cx().update(|window, cx| {
        window.dispatch_event(down.to_platform_input(), cx);
    });
    view.settle();
}

pub(super) fn sent(text: &str) -> TextAreaEvent {
    TextAreaEvent::Submitted(text.to_owned().into())
}

#[gpui::test]
fn enter_sends_and_shift_enter_starts_a_line(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area);
    view.type_text("one");
    view.press("shift-enter");
    view.type_text("two");
    assert_eq!(caret(&view), "one\ntwo|");
    assert_eq!(height(&mut view), px(40.0));
    heard(&view);
    for key in ["enter", "ctrl-enter"] {
        view.press(key);
        assert_eq!(heard(&view), [sent("one\ntwo")], "{key}");
    }
    // With Alt it is no key of the area, and the text stays when nothing is said.
    view.press("alt-enter");
    assert_eq!((heard(&view), text(&view)), (vec![], "one\ntwo".to_owned()));
    area(&mut view, |area, _, cx| area.submit(cx));
    assert_eq!(heard(&view), [sent("one\ntwo")], "a button of the program");
}

/// A key that stays down says so, and what it did once it does not do again.
#[gpui::test]
fn enter_acts_once_for_a_press(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area);
    view.type_text("draft");
    heard(&view);
    view.press_held("enter", 5);
    assert_eq!(heard(&view), [sent("draft")]);
    // It went down on something else, which gave the area the focus.
    for _ in 0..3 {
        down(&mut view, "enter", true);
    }
    assert_eq!((heard(&view), text(&view)), (vec![], "draft".to_owned()));
    // The one that ends a word sends nothing, however long it is held.
    compose(&mut view, "\u{304b}");
    view.press_held("enter", 5);
    assert_eq!(heard(&view), [TextAreaEvent::Changed]);
    assert_eq!(text(&view), "draft\u{304b}");
    view.press("enter");
    assert_eq!(heard(&view), [sent("draft\u{304b}")]);
}

/// The action has no key when a menu brings it: it sends nothing, and the next key does not either.
#[gpui::test]
fn the_action_without_its_key_sends_nothing(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area);
    view.type_text("one");
    heard(&view);
    view.cx().dispatch_action(Submit);
    view.type_text("a");
    assert_eq!(heard(&view), [TextAreaEvent::Changed]);
    assert_eq!(text(&view), "onea");
}

#[gpui::test]
fn a_blank_text_is_not_sent(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area.empties_itself());
    for blank in ["", " ", "\n\n", " \u{a0}\t\n"] {
        set(&mut view, blank);
        view.press("enter");
        area(&mut view, |area, _, cx| area.submit(cx));
        assert_eq!(heard(&view), []);
        assert_eq!(text(&view), blank);
    }
}

/// What is typed after Enter is never in what was sent, nor added to it: also when the program has not
/// heard of it yet.
#[gpui::test]
fn it_empties_itself_in_the_same_key(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area.empties_itself());
    view.type_text("one");
    heard(&view);
    let area = view.read(|page, _| page.area.clone());
    view.cx().update(|window, cx| {
        for key in ["enter", "a", "b"] {
            let key = gpui::Keystroke::parse(key).expect("a key");
            window.dispatch_keystroke(key, cx);
        }
        assert_eq!(area.read(cx).text(), "ab");
    });
    view.settle();
    let changed = TextAreaEvent::Changed;
    let after = [sent("one"), changed.clone(), changed.clone(), changed];
    assert_eq!(heard(&view), after);
    assert_eq!(height(&mut view), px(20.0));
    // Undo goes back to the empty text and no further.
    view.press("ctrl-z ctrl-z ctrl-z");
    assert_eq!(text(&view), "");
    // A held key sends once.
    view.type_text("two");
    heard(&view);
    view.press_held("enter", 5);
    let all = heard(&view);
    assert_eq!(all, [sent("two"), TextAreaEvent::Changed]);
}

#[gpui::test]
fn enter_ends_a_word_that_is_being_composed(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area);
    view.type_text("a ");
    heard(&view);
    compose(&mut view, "\u{304b}");
    assert_eq!(heard(&view), [], "it is told when it ends");
    view.press("enter");
    assert_eq!(heard(&view), [TextAreaEvent::Changed]);
    assert_eq!(caret(&view), "a \u{304b}|");
    view.press("enter");
    assert_eq!(heard(&view), [sent("a \u{304b}")]);
    // The word is a step of its own, and so is what comes after it.
    view.type_text("b");
    view.press("ctrl-z");
    assert_eq!(text(&view), "a \u{304b}");
    view.press("ctrl-z");
    assert_eq!(text(&view), "a ");
    view.press("ctrl-y ctrl-y");
    assert_eq!(text(&view), "a \u{304b}b");
}

#[gpui::test]
fn what_is_composed_ends_with_the_focus_and_with_any_key(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area);
    compose(&mut view, "ka");
    compose(&mut view, "kan");
    assert_eq!(text(&view), "kan");
    let marked = area(&mut view, |area, window, cx| {
        area.marked_text_range(window, cx)
    });
    assert_eq!(marked, Some(0..3));
    view.update(|_, window, cx| window.blur(cx));
    view.settle();
    assert_eq!(heard(&view), [TextAreaEvent::Changed]);
    view.click("area");
    view.press("end");
    compose(&mut view, "ji");
    view.press("left");
    assert_eq!(caret(&view), "kanj|i");
    assert_eq!(heard(&view), [TextAreaEvent::Changed]);
    // Disabled, the word stays too.
    compose(&mut view, "x");
    area(&mut view, |area, _, cx| {
        area.set_disabled(true, cx);
        assert!(area.state.marked().is_none(), "it has ended already");
    });
    assert_eq!(heard(&view), [TextAreaEvent::Changed]);
    assert_eq!(text(&view), "kanjxi");
}

#[gpui::test]
fn a_selection_has_no_caret_and_is_left_at_its_edge(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area);
    let shows = |view: &ViewTest<Page>| view.read(|page, cx| page.area.read(cx).caret_shown());
    set(&mut view, "one two");
    assert!(shows(&view));
    for (key, left) in [("left", "one t|wo"), ("right", "one two|")] {
        view.press("end shift-left shift-left");
        assert_eq!(caret(&view), "one t[wo]");
        assert!(!shows(&view));
        view.press(key);
        assert_eq!(caret(&view), left);
        assert!(shows(&view));
    }
}

#[gpui::test]
fn up_and_down_go_by_the_lines_as_they_are_drawn(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area);
    widen(&mut view, 190.0);
    set(
        &mut view,
        "aaaa bbbb cccc dddd eeee ffff\nxy\nlonger than xy",
    );
    assert_eq!(
        rows(&view),
        ["aaaa bbbb cccc dddd ", "eeee ffff", "xy", "longer than xy"]
    );
    // The place in the line stays through a short one.
    let up = [
        "aaaa bbbb cccc dddd eeee ffff\nxy|\nlonger than xy",
        "aaaa bbbb cccc dddd eeee ffff|\nxy\nlonger than xy",
        "aaaa bbbb cccc| dddd eeee ffff\nxy\nlonger than xy",
        "|aaaa bbbb cccc dddd eeee ffff\nxy\nlonger than xy",
        "|aaaa bbbb cccc dddd eeee ffff\nxy\nlonger than xy",
    ];
    for expected in up {
        view.press("up");
        assert_eq!(caret(&view), expected);
    }
    view.press("right down down down");
    let down = "aaaa bbbb cccc dddd eeee ffff\nxy\nl|onger than xy";
    assert_eq!(caret(&view), down);
    view.press("down");
    assert_eq!(
        caret(&view),
        "aaaa bbbb cccc dddd eeee ffff\nxy\nlonger than xy|"
    );
    // With Shift it selects, and without it a selection is left at its edge on that side.
    view.press("shift-up shift-up");
    let selected = "aaaa bbbb cccc dddd eeee ffff[\nxy\nlonger than xy]";
    assert_eq!(caret(&view), selected);
    view.press("down");
    let end = "aaaa bbbb cccc dddd eeee ffff\nxy\nlonger than xy|";
    assert_eq!(caret(&view), end);
}

#[gpui::test]
fn home_and_end_go_to_the_edges_of_the_line_and_with_ctrl_of_the_text(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area);
    widen(&mut view, 190.0);
    set(&mut view, "aaaa bbbb cccc dddd eeee ffff\nxy");
    view.press("up home");
    let start = "aaaa bbbb cccc dddd |eeee ffff\nxy";
    assert_eq!(caret(&view), start);
    view.press("end");
    assert_eq!(caret(&view), "aaaa bbbb cccc dddd eeee ffff|\nxy");
    // Before the blank that parts the line from the next: what is typed there is seen there.
    view.press("up up end");
    assert_eq!(caret(&view), "aaaa bbbb cccc dddd| eeee ffff\nxy");
    view.press("end shift-home");
    assert_eq!(caret(&view), "[aaaa bbbb cccc dddd] eeee ffff\nxy");
    view.press("ctrl-end");
    assert_eq!(caret(&view), "aaaa bbbb cccc dddd eeee ffff\nxy|");
    view.press("ctrl-shift-home");
    assert_eq!(caret(&view), "[aaaa bbbb cccc dddd eeee ffff\nxy]");
    view.press("ctrl-home");
    assert_eq!(caret(&view), "|aaaa bbbb cccc dddd eeee ffff\nxy");
}

/// Where a line ends in the middle of a long word there are two places for one caret.
#[gpui::test]
fn the_end_of_a_line_without_a_blank_is_not_the_start_of_the_next(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area);
    set(&mut view, &"a".repeat(60));
    let row = |view: &ViewTest<Page>| {
        view.read(|page, cx| {
            let area = page.area.read(cx);
            let head = area.state.selection().head;
            (area.row_of(head), head)
        })
    };
    view.press("ctrl-home end");
    assert_eq!(row(&view), (0, 24));
    view.press("end");
    assert_eq!(row(&view), (0, 24), "it stays");
    view.press("home");
    assert_eq!(row(&view), (0, 0));
    view.press("end down");
    assert_eq!(row(&view), (1, 48), "and keeps its place in the line");
    view.press("right left");
    assert_eq!(row(&view), (2, 48), "by letters it is before the next one");
    view.press("up");
    assert_eq!(row(&view), (1, 24));
}

#[gpui::test]
fn a_page_is_as_many_lines_as_are_in_view_but_one(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area.rows(4));
    let lines: Vec<String> = (10..30).map(|n| n.to_string()).collect();
    set(&mut view, &lines.join("\n"));
    let line = |view: &ViewTest<Page>| {
        let text = caret(view);
        let line = text.lines().find(|line| line.contains('|'));
        line.map(|line| line.replace('|', "")).unwrap_or_default()
    };
    view.press("ctrl-home pagedown");
    assert_eq!(line(&view), "13");
    view.press("pagedown pagedown pageup");
    assert_eq!(line(&view), "16");
    view.press("pageup pageup pageup");
    assert_eq!(line(&view), "10");
    assert_eq!(caret(&view).find('|'), Some(0));
    view.press("ctrl-end shift-pageup");
    assert!(caret(&view).ends_with("[\n27\n28\n29]"), "{}", caret(&view));
}

/// A letter with its accents and a picture of several parts are one press each.
#[gpui::test]
fn a_press_goes_over_a_whole_sign(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area);
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
    let whole = format!("e\u{301}{family}\u{1f1e7}\u{1f1f7}x");
    set(&mut view, &whole);
    let left = [
        format!("e\u{301}{family}\u{1f1e7}\u{1f1f7}|x"),
        format!("e\u{301}{family}|\u{1f1e7}\u{1f1f7}x"),
        format!("e\u{301}|{family}\u{1f1e7}\u{1f1f7}x"),
        format!("|e\u{301}{family}\u{1f1e7}\u{1f1f7}x"),
    ];
    for expected in &left {
        view.press("left");
        assert_eq!(caret(&view), *expected);
    }
    for expected in left.iter().rev().skip(1) {
        view.press("right");
        assert_eq!(caret(&view), *expected);
    }
    view.press("backspace backspace");
    assert_eq!(caret(&view), "e\u{301}|x");
    view.press("home delete");
    assert_eq!(caret(&view), "|x");
}

#[gpui::test]
fn words_and_line_breaks_go_with_ctrl(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area);
    set(&mut view, "one two\nthree");
    for expected in [
        "one two\n|three",
        "one two|\nthree",
        "one |two\nthree",
        "|one two\nthree",
    ] {
        view.press("ctrl-left");
        assert_eq!(caret(&view), expected);
    }
    view.press("ctrl-right ctrl-right ctrl-right");
    assert_eq!(caret(&view), "one two\n|three");
    view.press("ctrl-backspace ctrl-backspace");
    assert_eq!(caret(&view), "one |three");
    view.press("ctrl-delete");
    assert_eq!(caret(&view), "one |");
}

#[gpui::test]
fn undo_goes_by_words_pastes_and_lines(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area);
    view.type_text("one two");
    paste(&mut view, " a long paste");
    view.type_text("!");
    view.press("shift-enter");
    view.type_text("x");
    let texts = [
        "one two a long paste!\nx",
        "one two a long paste!",
        "one two a long paste",
        "one two",
        "one",
        "",
    ];
    for expected in &texts[1..] {
        view.press("ctrl-z");
        assert_eq!(text(&view), *expected);
    }
    for expected in texts[..5].iter().rev() {
        view.press("ctrl-y");
        assert_eq!(text(&view), *expected);
    }
    heard(&view);
    view.press("ctrl-y");
    assert_eq!(heard(&view), [], "nothing is left to do again");
    // The letters of one word that are deleted are one step.
    view.press("ctrl-end backspace backspace backspace ctrl-z");
    assert_eq!(text(&view), texts[0]);
}

#[gpui::test]
fn it_is_the_same_area_under_another_id(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area);
    view.type_text("one two");
    view.press("left");
    area(&mut view, |area, _, cx| {
        area.set_id("renamed");
        cx.notify();
    });
    assert!(view.exists("renamed") && !view.exists("area"));
    assert_eq!(caret(&view), "one tw|o");
    view.type_text("-");
    assert_eq!(caret(&view), "one tw-|o");
    view.press("ctrl-z ctrl-z");
    assert_eq!(text(&view), "one");
}

/// The program says something else in an empty area, and nothing else in it is drawn again.
#[gpui::test]
fn another_placeholder_is_drawn(cx: &mut TestAppContext) {
    let mut view = page(&mut counted(cx), |area| area.placeholder("Write"));
    for (text, lines) in [("Write, or stop the answer", 1), ("Write", 1), ("Write", 0)] {
        let before = view.shaped_lines();
        area(&mut view, |area, _, cx| {
            area.set_placeholder(text);
            cx.notify();
        });
        assert_eq!(view.shaped_lines() - before, lines, "{text}");
    }
    assert_eq!(text(&view), "");
}

#[gpui::test]
fn tab_goes_to_the_next_control_and_a_pasted_one_stays(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area);
    paste(&mut view, "a\tb");
    assert_eq!(text(&view), "a\tb");
    view.press("tab");
    assert_eq!(view.focused_control().as_deref(), Some("after"));
    assert_eq!(text(&view), "a\tb");
    view.press("shift-tab");
    view.type_text("c");
    assert_eq!(text(&view), "a\tbc");
}

/// It goes to the clipboard as it is held, though marks are drawn.
#[gpui::test]
fn a_copy_has_what_was_written(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area);
    let held = "a\u{200b}b\tc\u{202e}d";
    set(&mut view, held);
    let copied = |view: &mut ViewTest<Page>| {
        let item = view.cx().read_from_clipboard();
        item.and_then(|item| item.text()).unwrap_or_default()
    };
    view.press("ctrl-a ctrl-c");
    assert_eq!(copied(&mut view), held);
    view.press("ctrl-x");
    assert_eq!(
        (copied(&mut view).as_str(), text(&view)),
        (held, String::new())
    );
    // With nothing selected the clipboard stays.
    view.press("ctrl-c ctrl-x");
    assert_eq!(copied(&mut view), held);
}

#[gpui::test]
fn nobody_writes_in_one_that_is_off(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area);
    view.type_text("one");
    area(&mut view, |area, _, cx| area.set_disabled(true, cx));
    heard(&view);
    view.click("area");
    view.type_text("two");
    view.press("enter");
    assert_eq!((text(&view), heard(&view)), ("one".to_owned(), vec![]));
    assert!(!view.read(|page, cx| page.area.read(cx).focused));
    set(&mut view, "the program can");
    assert_eq!(text(&view), "the program can");
    // On again, it has the focus that it had.
    area(&mut view, |area, _, cx| area.set_disabled(false, cx));
    view.type_text("!");
    assert_eq!(text(&view), "the program can!");
}

#[gpui::test]
fn the_platform_counts_in_its_own_units(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area);
    set(&mut view, "a\u{1f600}\nb\u{e9}c");
    view.press("shift-left");
    area(&mut view, |area, window, cx| {
        let selected = area.selected_text_range(false, window, cx);
        assert_eq!(selected.map(|selected| selected.range), Some(6..7));
        let mut adjusted = None;
        // Half of a picture is all of it, and what is past the end is the end.
        let read = area.text_for_range(2..99, &mut adjusted, window, cx);
        assert_eq!(read.as_deref(), Some("\u{1f600}\nb\u{e9}c"));
        assert_eq!(adjusted, Some(1..7));
        let bounds = gpui::Bounds::new(gpui::point(px(100.0), px(50.0)), gpui::Size::default());
        let place = area.bounds_for_range(5..6, bounds, window, cx);
        let place = place.expect("the area was drawn");
        assert_eq!(place.origin.y, px(70.0), "the second line");
        assert!((place.origin.x - px(107.8)).abs() < px(0.1));
        area.replace_text_in_range(Some(1..3), "x", window, cx);
        assert_eq!(area.text(), "ax\nb\u{e9}c");
    });
}
