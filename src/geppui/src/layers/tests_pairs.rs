//! Two layers open at once: what Escape closes, and a press outside both, in one and in the other.
use gpui::{
    Modifiers, Pixels, Point, PromptLevel, TestAppContext, fallback_prompt_renderer, point, px,
};

use super::escape;
use super::tests::stack;
use super::tests_page::{LIST, Page, open, page, set};
use crate::testing::ViewTest;

/// A layer and the one that opens above it, in it or not.
struct Pair {
    below: &'static str,
    above: &'static str,
    /// A control of the one above.
    control: &'static str,
    /// What is open after a press on that control.
    after_above: &'static [&'static str],
    /// What is open after a press in the one below, beside the one above.
    after_below: &'static [&'static str],
}

const PAIRS: [Pair; 6] = [
    Pair {
        below: "ask",
        above: LIST,
        control: "choice-option-b",
        after_above: &["ask"],
        after_below: &["ask"],
    },
    Pair {
        below: "form",
        above: LIST,
        control: "choice-option-b",
        after_above: &["form"],
        after_below: &["form"],
    },
    Pair {
        below: "ask",
        above: "ask-menu",
        control: "menu-a",
        after_above: &["ask", "ask-menu"],
        after_below: &["ask"],
    },
    // The upper dialog is as wide as the lower one and less high, so a press in it is in both.
    Pair {
        below: "ask",
        above: "later",
        control: "later-yes",
        after_above: &["ask", "later"],
        after_below: &["ask"],
    },
    Pair {
        below: "menu",
        above: "ask",
        control: "ask-yes",
        after_above: &["ask"],
        after_below: &["menu"],
    },
    Pair {
        below: "form",
        above: "menu",
        control: "menu-a",
        after_above: &["menu"],
        after_below: &["form"],
    },
];

/// Runs `test` on a window of its own for each pair, with both layers open.
fn on_each_pair(cx: &mut TestAppContext, test: impl Fn(&mut ViewTest<Page>, &Pair, &str)) {
    for pair in PAIRS {
        let mut view = page(cx);
        open(&mut view, pair.below);
        open(&mut view, pair.above);
        let name = format!("{} over {}", pair.above, pair.below);
        assert_eq!(stack(&mut view), [pair.below, pair.above], "{name}");
        test(&mut view, &pair, &name);
    }
}

fn press(view: &mut ViewTest<Page>, at: Point<Pixels>) {
    view.cx().simulate_click(at, Modifiers::none());
    view.settle();
}

/// A corner of the window, where no layer has its panel.
fn corner(view: &mut ViewTest<Page>) -> Point<Pixels> {
    view.bounds("page").bottom_right() - point(px(10.0), px(10.0))
}

/// The program hears the key, or the component that has the focus.
#[gpui::test]
fn each_escape_closes_one_layer(cx: &mut TestAppContext) {
    on_each_pair(cx, |view, pair, name| {
        view.press("escape");
        assert_eq!(stack(view), [pair.below], "{name}");
        view.press("escape");
        assert_eq!(stack(view), [""; 0], "{name}");
    });
}

/// Also two dialogs of the window's own, each of which judges the press by itself.
#[gpui::test]
fn a_press_outside_both_layers_closes_both(cx: &mut TestAppContext) {
    on_each_pair(cx, |view, _, name| {
        let corner = corner(view);
        press(view, corner);
        assert_eq!(stack(view), [""; 0], "{name}");
    });
}

#[gpui::test]
fn a_press_in_the_upper_layer_closes_the_lower_only_if_it_is_outside_it(cx: &mut TestAppContext) {
    on_each_pair(cx, |view, pair, name| {
        view.click(pair.control);
        assert_eq!(stack(view), pair.after_above, "{name}");
    });
}

/// Near a corner of the lower panel, where it has no control.
#[gpui::test]
fn a_press_in_the_lower_layer_closes_the_upper(cx: &mut TestAppContext) {
    on_each_pair(cx, |view, pair, name| {
        let at = view.bounds(pair.below).origin + point(px(4.0), px(4.0));
        let above: &[&str] = match pair.above {
            LIST => &["choice-option-a", "choice-option-b"],
            above => &[above],
        };
        for above in above {
            assert!(!view.bounds(above).contains(&at), "{name}");
        }
        press(view, at);
        assert_eq!(stack(view), pair.after_below, "{name}");
    });
}

#[gpui::test]
fn a_dialog_without_a_handler_lets_no_escape_through(cx: &mut TestAppContext) {
    let mut view = page(cx);
    set(&mut view, |page, _| page.deaf = true);
    open(&mut view, "menu");
    open(&mut view, "ask");
    assert!(view.cx().update(escape), "the dialog hears it");
    view.settle();
    assert_eq!(stack(&mut view), ["menu", "ask"]);
    view.press("escape");
    assert_eq!(stack(&mut view), ["menu", "ask"]);
}

/// The prompt is above every layer, and a press on it is its own.
#[gpui::test]
fn a_press_while_the_framework_asks_is_outside_no_layer(cx: &mut TestAppContext) {
    let mut view = page(cx);
    open(&mut view, "ask");
    view.update(|_, window, cx| {
        cx.set_prompt_builder(fallback_prompt_renderer);
        let answer = window.prompt(PromptLevel::Info, "Sure?", None, &["Yes"], cx);
        drop(answer);
    });
    assert!(view.update(|_, window, _| window.has_active_prompt()));
    let corner = corner(&mut view);
    press(&mut view, corner);
    assert_eq!(stack(&mut view), ["ask"]);
}
