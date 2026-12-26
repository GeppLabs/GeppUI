//! A field with a text that the program did not write, one whose limit is in UTF-16 units and one
//! that nobody can write in.
use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AppContext, ClipboardItem, Context, Entity, EntityInputHandler, IntoElement, Modifiers,
    MouseButton, MouseDownEvent, ParentElement, Pixels, Render, Styled, TestAppContext, Window,
    div, point, px,
};

use crate::testing::ViewTest;
use crate::{AutomationId, TextField, TextFieldEvent};

/// A field 200px wide above a button, or in a box under it, or not on screen. Each character of the
/// tests' font is 7.8px wide.
struct Page {
    field: Entity<TextField>,
    below: bool,
    away: bool,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let shown = |below: bool| {
            let shown = self.below == below && !self.away;
            shown.then(|| div().w(px(200.0)).child(self.field.clone()))
        };
        div()
            .size_full()
            .children(shown(false))
            .child(crate::button("after").label("After"))
            .children(shown(true).map(|field| field.automation_id("below")))
    }
}

fn page(cx: &mut TestAppContext, make: fn(TextField) -> TextField) -> ViewTest<Page> {
    let mut view = ViewTest::open(cx, (400.0, 120.0), |_, cx| Page {
        field: cx.new(|cx| make(TextField::new("field", cx))),
        below: false,
        away: false,
    });
    view.activate();
    view
}

/// A mark of three bytes for each line break.
fn marked(text: &str) -> String {
    text.replace('\n', "\u{2424}")
}

fn text(view: &ViewTest<Page>) -> String {
    view.read(|page, cx| page.field.read(cx).text().to_owned())
}

fn set(view: &mut ViewTest<Page>, text: &str) {
    view.update(|page, _, cx| page.field.update(cx, |field, cx| field.set_text(text, cx)));
    view.settle();
}

fn disable(view: &mut ViewTest<Page>, disabled: bool) {
    view.update(|page, _, cx| {
        page.field
            .update(cx, |field, cx| field.set_disabled(disabled, cx));
    });
    view.settle();
}

#[gpui::test]
fn what_the_program_sets_is_held_as_it_is(cx: &mut TestAppContext) {
    let mut view = page(cx, |field| field.drawn_as(marked));
    set(&mut view, "one\ntwo\u{2028}");
    assert_eq!(text(&view), "one\ntwo\u{2028}");
    let drawn = view.read(|page, cx| page.field.read(cx).drawn());
    assert_eq!(
        drawn.as_ref(),
        "one\u{2424}two ",
        "a break that is left is a space"
    );
    // What the person puts in it is one line.
    view.cx()
        .write_to_clipboard(ClipboardItem::new_string("a\r\nb".into()));
    view.click("field");
    view.press("end ctrl-v");
    assert_eq!(text(&view), "one\ntwo\u{2028}a  b");
    view.press("ctrl-z");
    assert_eq!(text(&view), "one\ntwo\u{2028}");
    // And so is what the program sets in any other field.
    let mut view = page(cx, |field| field);
    set(&mut view, "one\ntwo");
    assert_eq!(text(&view), "one two");
}

/// Where the platform is told that the characters of `range` are, from the field's left.
fn told(view: &mut ViewTest<Page>, range: std::ops::Range<usize>) -> (Pixels, Pixels) {
    view.update(|page, window, cx| {
        page.field.update(cx, |field, cx| {
            let own = field.bounds.expect("the field was drawn");
            let at = field
                .bounds_for_range(range, own, window, cx)
                .expect("it has a line");
            (at.left() - own.left(), at.right() - own.left())
        })
    })
}

#[gpui::test]
fn the_pointer_goes_by_the_character(cx: &mut TestAppContext) {
    let breaks = "\n".repeat(8);
    let mut view = page(cx, |field| field.drawn_as(marked));
    set(&mut view, &format!("{breaks}{}", "z".repeat(12)));
    let mut plain = page(cx, |field| field);
    set(&mut plain, &"z".repeat(20));
    assert_eq!(told(&mut view, 9..11), told(&mut plain, 9..11));
    // The middle of the field is nearest to the place after 13 characters.
    view.click("field");
    view.type_text("X");
    assert_eq!(text(&view), format!("{breaks}zzzzzX{}", "z".repeat(7)));
}

/// What assistive technology reads in the field, as the framework tells it.
fn announced(view: &mut ViewTest<Page>) -> String {
    let tree = view.update(|_, window, _| window.debug_a11y_tree_json());
    let tree = tree.expect("the window was drawn for assistive technology");
    let from = "\"value\": \"";
    let at = tree.find(from).expect("the field has a value") + from.len();
    let end = tree[at..].find('"').expect("the text is closed");
    tree[at..at + end].to_owned()
}

#[gpui::test]
fn what_is_drawn_is_announced(cx: &mut TestAppContext) {
    let mut view = page(cx, |field| field.drawn_as(marked));
    view.cx().simulate_accessibility_activation();
    set(&mut view, "one\ntwo\u{202e}");
    assert_eq!(announced(&mut view), "one\u{2424}two\u{fffd}");
    let mut view = page(cx, |field| field);
    view.cx().simulate_accessibility_activation();
    set(&mut view, "one");
    assert_eq!(announced(&mut view), "one");
}

/// A double click chooses a word of the text held, whose places in it are not those in the one
/// drawn, and what it copies is what is drawn.
#[gpui::test]
fn a_double_click_chooses_the_word_under_it(cx: &mut TestAppContext) {
    let mut view = page(cx, |field| field.drawn_as(marked));
    set(&mut view, "\n\n\nab cde f");
    // The marks and the letters are each 7.8px wide: "cde" is from the sixth to the ninth.
    let at = view.bounds("field").left() + told(&mut view, 7..8).0 + px(3.0);
    let at = point(at, view.bounds("field").center().y);
    for clicks in [1, 2] {
        view.cx().simulate_event(MouseDownEvent {
            button: MouseButton::Left,
            position: at,
            modifiers: Modifiers::none(),
            click_count: clicks,
            first_mouse: false,
        });
        view.cx()
            .simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    }
    let selected = view.read(|page, cx| {
        let field = page.field.read(cx);
        field.text()[field.selection.clone()].to_owned()
    });
    assert_eq!(selected, "cde");
}

fn clipboard(view: &mut ViewTest<Page>) -> String {
    let held = view.cx().read_from_clipboard();
    held.and_then(|item| item.text())
        .expect("a text was copied")
}

/// What the person takes from the field is what they saw in it.
#[gpui::test]
fn what_is_copied_is_what_is_drawn(cx: &mut TestAppContext) {
    let mut view = page(cx, |field| field.drawn_as(marked));
    set(&mut view, "one\ntwo\u{202e}!");
    view.click("field");
    view.press("home right right shift-right shift-right ctrl-c");
    assert_eq!(clipboard(&mut view), "e\u{2424}");
    view.press("ctrl-a ctrl-x");
    assert_eq!(clipboard(&mut view), "one\u{2424}two\u{fffd}!");
    assert_eq!(text(&view), "");
    // A field without a drawing of its own gives its text.
    let mut view = page(cx, |field| field);
    set(&mut view, "one\u{202e}");
    view.click("field");
    view.press("ctrl-a ctrl-c");
    assert_eq!(clipboard(&mut view), "one\u{202e}");
}

/// How far the field went to show the end of `text`, where the caret is.
fn scrolled(cx: &mut TestAppContext, make: fn(TextField) -> TextField, text: &str) -> Pixels {
    let mut view = page(cx, make);
    set(&mut view, text);
    view.read(|page, cx| page.field.read(cx).scroll)
}

#[gpui::test]
fn the_caret_goes_by_the_character(cx: &mut TestAppContext) {
    let held = scrolled(cx, |field| field.drawn_as(marked), &"\n".repeat(60));
    let plain = scrolled(cx, |field| field, &"z".repeat(60));
    assert!(plain > px(200.0), "{plain:?}");
    assert_eq!(held, plain);
}

#[gpui::test]
fn a_limit_in_units_counts_units(cx: &mut TestAppContext) {
    let mut view = page(cx, |field| field.max_units(4));
    set(&mut view, "a😀😀");
    assert_eq!(text(&view), "a😀", "no character is cut");
    view.click("field");
    view.press("end");
    view.type_text("bc");
    assert_eq!(text(&view), "a😀b");
    let mut view = page(cx, |field| field.max_length(3));
    set(&mut view, "a😀😀b");
    assert_eq!(text(&view), "a😀😀", "the other limit counts characters");
}

#[gpui::test]
fn nobody_writes_in_a_disabled_field(cx: &mut TestAppContext) {
    let mut view = page(cx, |field| field);
    set(&mut view, "one");
    view.click("field");
    view.type_text("!");
    assert_eq!(text(&view), "one!");
    // It holds the focus as it is disabled.
    disable(&mut view, true);
    view.type_text("?");
    view.press("backspace");
    view.click("field");
    view.type_text("?");
    view.press("backspace");
    assert_eq!(text(&view), "one!");
    assert!(!view.read(|page, cx| page.field.read(cx).caret_shown()));
    let mut all = view.elements().into_iter();
    let own = all.find(|own| own.id == "field").expect("it is drawn");
    assert_eq!(own.states, ["disabled"]);
    // The keys pass it, and the program still changes it.
    view.update(|_, window, cx| {
        window.blur(cx);
        window.focus_next(cx);
    });
    view.settle();
    assert_eq!(view.focused_control().as_deref(), Some("after"));
    set(&mut view, "two");
    assert_eq!(text(&view), "two");
    disable(&mut view, false);
    view.click("field");
    view.type_text("!");
    assert_eq!(text(&view), "two!");
}

/// What the person was doing in the field ends as it is disabled, and what is written stays.
#[gpui::test]
fn a_field_that_was_disabled_takes_nothing_up_again(cx: &mut TestAppContext) {
    let mut view = page(cx, |field| field);
    set(&mut view, "one");
    view.click("field");
    // The platform is composing a word.
    view.update(|page, window, cx| {
        page.field.update(cx, |field, cx| {
            field.replace_and_mark_text_in_range(None, "x", None, window, cx);
        });
    });
    disable(&mut view, true);
    disable(&mut view, false);
    view.click("field");
    view.type_text("y");
    assert_eq!(text(&view), "onexy");
    // What was composed is a step of its own, as any other text.
    view.press("ctrl-z");
    assert_eq!(text(&view), "onex");
    view.press("ctrl-z");
    assert_eq!(text(&view), "one");
    // The pointer is selecting.
    let bounds = view.bounds("field");
    let (start, end) = (bounds.origin, bounds.center());
    view.cx()
        .simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    disable(&mut view, true);
    view.cx()
        .simulate_mouse_up(start, MouseButton::Left, Modifiers::none());
    disable(&mut view, false);
    view.cx()
        .simulate_mouse_move(end, None::<MouseButton>, Modifiers::none());
    view.settle();
    let selected = view.read(|page, cx| page.field.read(cx).selection.clone());
    assert!(selected.is_empty(), "{selected:?}");
}

/// A program that changes nothing in the text, and so leaves the line breaks in it.
#[gpui::test]
fn a_line_break_that_is_left_is_drawn_as_a_space(cx: &mut TestAppContext) {
    let mut view = page(cx, |field| field.drawn_as(str::to_owned));
    set(&mut view, "one\ntwo\r\n");
    let drawn = view.read(|page, cx| page.field.read(cx).drawn());
    assert_eq!(drawn.as_ref(), "one two  ");
    assert_eq!(text(&view), "one\ntwo\r\n", "the text is held as it is");
    view.click("field");
    view.press("ctrl-a ctrl-c");
    assert_eq!(clipboard(&mut view), "one two  ");
}

/// A platform can end a composition without giving the word again, as when the person presses
/// elsewhere in the field.
#[gpui::test]
fn a_word_that_the_platform_leaves_is_one_step(cx: &mut TestAppContext) {
    let mut view = page(cx, |field| field.max_length(5));
    set(&mut view, "one ");
    let changes = Rc::new(Cell::new(0));
    let count = changes.clone();
    view.update(|page, _, cx| {
        cx.subscribe(&page.field, move |_, _, event: &TextFieldEvent, _| {
            if matches!(event, TextFieldEvent::Changed) {
                count.set(count.get() + 1);
            }
        })
        .detach();
    });
    view.click("field");
    view.press("end");
    view.update(|page, window, cx| {
        page.field.update(cx, |field, cx| {
            field.replace_and_mark_text_in_range(None, "t", None, window, cx);
            field.replace_and_mark_text_in_range(None, "two", None, window, cx);
            field.unmark_text(window, cx);
            assert_eq!(field.marked_text_range(window, cx), None);
            // With nothing composed there is nothing to end.
            field.unmark_text(window, cx);
        });
    });
    assert_eq!((text(&view).as_str(), changes.get()), ("one t", 1));
    view.press("ctrl-z");
    assert_eq!(text(&view), "one ");
}

/// Undo takes back a word that the platform composed, with what was seen of it on the way.
#[gpui::test]
fn a_composed_word_is_one_step(cx: &mut TestAppContext) {
    let mut view = page(cx, |field| field);
    set(&mut view, "one two");
    view.click("field");
    view.press("end ctrl-shift-left");
    view.update(|page, window, cx| {
        page.field.update(cx, |field, cx| {
            for part in ["k", "ka"] {
                field.replace_and_mark_text_in_range(None, part, None, window, cx);
            }
            field.replace_text_in_range(None, "\u{304b}", window, cx);
        });
    });
    assert_eq!(text(&view), "one \u{304b}");
    view.press("ctrl-z");
    assert_eq!(text(&view), "one two");
    view.press("ctrl-y");
    assert_eq!(text(&view), "one \u{304b}");
}

#[gpui::test]
fn a_disabled_search_field_is_not_cleared(cx: &mut TestAppContext) {
    let mut view = page(cx, |field| field.search());
    set(&mut view, "one");
    disable(&mut view, true);
    view.click("field-clear");
    assert_eq!(text(&view), "one");
    disable(&mut view, false);
    view.click("field-clear");
    assert_eq!(text(&view), "");
}

#[gpui::test]
fn a_field_can_take_another_id(cx: &mut TestAppContext) {
    let mut view = page(cx, |field| field);
    view.update(|page, _, cx| {
        page.field.update(cx, |field, cx| {
            field.set_id("renamed");
            cx.notify();
        });
    });
    assert!(view.exists("renamed") && !view.exists("field"));
}

/// The field did not hear the button go up: that was outside the window, or it was not on screen.
#[gpui::test]
fn a_selection_goes_on_only_while_the_button_is_held(cx: &mut TestAppContext) {
    let mut view = page(cx, |field| field);
    set(&mut view, "one two three");
    let field = view.bounds("field");
    let start = field.origin + point(px(2.0), field.size.height / 2.0);
    view.cx()
        .simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    let mut selected = |by: f32, held: Option<MouseButton>| {
        let at = start + point(px(by), px(0.0));
        view.cx().simulate_mouse_move(at, held, Modifiers::none());
        view.settle();
        view.read(|page, cx| page.field.read(cx).selection.clone())
    };
    let left = Some(MouseButton::Left);
    assert_eq!(selected(23.4, left), 0..3);
    assert_eq!(selected(50.0, None), 0..3, "it was let go");
    assert_eq!(selected(70.0, left), 0..3, "this press began elsewhere");
}

#[gpui::test]
fn a_word_being_composed_ends_as_the_focus_leaves(cx: &mut TestAppContext) {
    let mut view = page(cx, |field| field.max_length(4));
    set(&mut view, "one");
    view.click("field");
    view.press("end");
    view.update(|page, window, cx| {
        page.field.update(cx, |field, cx| {
            field.replace_and_mark_text_in_range(None, "xyz", None, window, cx);
        });
    });
    view.click("after");
    assert_eq!(text(&view), "onex", "the limit holds for it now");
    view.click("field");
    view.press("end ctrl-z");
    assert_eq!(text(&view), "one", "it is one step");
}

/// A field after `one` in which the input method shows `k`, and may still change it.
fn composing(cx: &mut TestAppContext) -> ViewTest<Page> {
    let mut view = page(cx, |field| field);
    set(&mut view, "one");
    view.click("field");
    view.press("end");
    compose(&mut view, "k");
    view
}

fn compose(view: &mut ViewTest<Page>, word: &str) {
    view.update(|page, window, cx| {
        page.field.update(cx, |field, cx| {
            field.replace_and_mark_text_in_range(None, word, None, window, cx);
        });
    });
}

/// Nothing else takes the focus, so the field has it as soon as it is back.
#[gpui::test]
fn a_word_being_composed_ends_as_the_field_leaves_the_screen(cx: &mut TestAppContext) {
    let mut view = composing(cx);
    for away in [true, false] {
        view.update(|page, _, cx| {
            page.away = away;
            cx.notify();
        });
        assert_eq!(view.exists("field"), !away);
    }
    view.type_text("b");
    assert_eq!(text(&view), "onekb");
}

/// The focus is still the field's when the person comes back to the window.
#[gpui::test]
fn a_word_being_composed_goes_on_in_a_window_that_was_left(cx: &mut TestAppContext) {
    let mut view = composing(cx);
    view.deactivate();
    view.activate();
    compose(&mut view, "ka");
    assert_eq!(text(&view), "oneka");
}

/// The pointer stays where the field was.
#[gpui::test]
fn a_search_field_that_goes_elsewhere_is_not_under_the_pointer(cx: &mut TestAppContext) {
    let mut view = page(cx, |field| field.search());
    set(&mut view, "one");
    view.hover("field");
    view.update(|page, _, cx| {
        page.below = true;
        cx.notify();
    });
    // The button for clearing it would hear this press before the pointer moves over it.
    let clear = view.bounds("field-clear").center();
    view.cx().simulate_click(clear, Modifiers::none());
    assert_eq!(text(&view), "one");
    view.click("field-clear");
    assert_eq!(text(&view), "");
}
