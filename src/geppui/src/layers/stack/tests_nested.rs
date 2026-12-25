//! The layers that open in others, without a window: their order, the round in which the framework
//! prepares each, and whose panel a position is in.
use gpui::{point, px};

use super::{Band, NESTED, ROUNDS, Says, Stack};

type Layers = Stack<&'static str, &'static str>;

fn ids(stack: &Layers) -> Vec<String> {
    stack.layers().map(|(id, _)| id.to_string()).collect()
}

fn round(stack: &Layers, key: u64) -> u8 {
    stack.entry(key).map_or(0, |entry| stack.round(entry))
}

fn in_order(stack: &Layers) -> bool {
    stack.entries.is_sorted_by_key(|entry| entry.priority)
}

#[test]
fn a_layer_opened_in_another_is_above_all_that_is_open_there() {
    let mut stack = Layers::default();
    let dialog = stack.open("dialog".into(), Band::DIALOG, None);
    let later = stack.open("later".into(), Band::DIALOG, None);
    // Whatever its band.
    let list = stack.open("list".into(), Band::LIST, Some(dialog));
    let menu = stack.open("menu".into(), Band::MENU, Some(dialog));
    assert_eq!(ids(&stack), ["dialog", "list", "menu", "later"]);
    let places = [dialog, list, menu, later].map(|key| stack.priority(key));
    assert!(places.is_sorted_by(|below, above| below < above));
    // What opens in the menu is above the menu, and what opens in the list then above both.
    stack.open("in the menu".into(), Band::NOTICE, Some(menu));
    stack.open("in the list".into(), Band::NOTICE, Some(list));
    let expected = [
        "dialog",
        "list",
        "menu",
        "in the menu",
        "in the list",
        "later",
    ];
    assert_eq!(ids(&stack), expected);
}

#[test]
fn a_layer_of_the_window_is_above_what_is_open_in_the_one_below() {
    let mut stack = Layers::default();
    let first = stack.open("first".into(), Band::MENU, None);
    stack.open("in the first".into(), Band::LIST, Some(first));
    let second = stack.open("second".into(), Band::MENU, None);
    assert_eq!(ids(&stack), ["first", "in the first", "second"]);
    stack.open("also in the first".into(), Band::LIST, Some(first));
    assert_eq!(ids(&stack)[3], "second");
    assert_eq!(stack.priority(second) & NESTED, 0);
}

/// They never reach the place of the window's next layer.
#[test]
fn past_the_last_place_in_a_layer_they_share_it() {
    let mut stack = Layers::default();
    let owner = stack.open("owner".into(), Band::MENU, None);
    let above = stack.open("above".into(), Band::MENU, None);
    let mut below = stack.open("in it".into(), Band::MENU, Some(owner));
    for _ in 0..300 {
        let key = stack.open("in it".into(), Band::MENU, Some(owner));
        stack.close(below);
        below = key;
    }
    assert_eq!(stack.priority(below), stack.priority(owner) | NESTED);
    assert!(stack.priority(below) < stack.priority(above));
    let newest = stack.open("newest".into(), Band::MENU, Some(owner));
    assert_eq!(stack.priority(newest), stack.priority(below));
    assert_eq!(ids(&stack), ["owner", "in it", "newest", "above"]);
    assert!(in_order(&stack));
    // The place is free again once none is open.
    stack.close(below);
    stack.close(newest);
    let first = stack.open("first again".into(), Band::MENU, Some(owner));
    assert_eq!(stack.priority(first), stack.priority(owner) + 1);
}

/// The framework prepares the list of the first layer after the second one, so the second waits.
#[test]
fn a_layer_waits_for_what_is_open_below_it() {
    let mut stack = Layers::default();
    let first = stack.open("first".into(), Band::MENU, None);
    let second = stack.open("second".into(), Band::MENU, None);
    assert!(!stack.waits(first) && !stack.waits(second) && !stack.crossed());
    let list = stack.open("list".into(), Band::LIST, Some(first));
    let deeper = stack.open("deeper".into(), Band::LIST, Some(list));
    assert_eq!(
        [first, list, deeper].map(|key| round(&stack, key)),
        [1, 2, 3]
    );
    assert!(stack.crossed());
    assert!(stack.waits(second));
    assert!(stack.waits(second) && round(&stack, second) == 3);
    assert!(!stack.waits(second) && !stack.crossed());
    // What is in the one that waits goes with it, and what is below waits for nothing above.
    let above = stack.open("above".into(), Band::LIST, Some(second));
    assert_eq!(round(&stack, above), 4);
    assert!(!stack.waits(list) && !stack.waits(deeper));
    // Drawn again, it takes its place in the first round again.
    assert!(stack.drawn(second, Says::default()).is_some());
    assert_eq!((round(&stack, second), round(&stack, above)), (1, 2));
}

#[test]
fn no_layer_waits_past_the_last_round() {
    let mut stack = Layers::default();
    let mut below = stack.open("lowest".into(), Band::MENU, None);
    for _ in 1..ROUNDS {
        below = stack.open("next".into(), Band::MENU, Some(below));
        assert!(!stack.too_deep(below));
    }
    let deepest = stack.open("too deep".into(), Band::MENU, Some(below));
    assert!(stack.too_deep(deepest));
    let above = stack.open("above".into(), Band::DIALOG, None);
    // Counted, so that a layer that waited for ever fails here instead of never ending.
    let waited = (0..=ROUNDS).filter(|_| stack.waits(above)).count();
    assert_eq!(waited, usize::from(ROUNDS) - 1);
    assert_eq!(round(&stack, above), ROUNDS);
    assert!(!stack.crossed(), "nothing can wait any more");
}

#[test]
fn a_position_in_a_layer_is_in_the_ones_around_it() {
    let mut stack = Layers::default();
    let square = |at: f32| {
        gpui::Bounds::from_corners(point(px(at), px(at)), point(px(at + 10.0), px(at + 10.0)))
    };
    let dialog = stack.open("dialog".into(), Band::DIALOG, None);
    let menu = stack.open("menu".into(), Band::MENU, Some(dialog));
    let list = stack.open("list".into(), Band::LIST, Some(menu));
    let other = stack.open("other".into(), Band::LIST, None);
    let keys = [dialog, menu, list, other];
    for (key, at) in [(dialog, 0.0), (menu, 100.0), (list, 200.0), (other, 300.0)] {
        stack.set_panel(key, 1, square(at));
    }
    let holders = |stack: &Layers, at: f32| {
        keys.map(|key| stack.holds(key, point(px(at + 5.0), px(at + 5.0))))
    };
    assert_eq!(holders(&stack, 0.0), [true, false, false, false]);
    assert_eq!(holders(&stack, 100.0), [true, true, false, false]);
    assert_eq!(holders(&stack, 200.0), [true, true, true, false]);
    assert_eq!(holders(&stack, 300.0), [false, false, false, true]);
    assert_eq!(holders(&stack, 400.0), [false; 4]);
    // A layer drawn again keeps its panel, which may be in a view that is not drawn again.
    stack.drawn(list, Says::default());
    assert_eq!(holders(&stack, 200.0), [true, true, true, false]);
    // Another panel takes the place of the first, which goes then and takes nothing with it.
    stack.set_panel(list, 2, square(500.0));
    stack.drop_panel(list, 1);
    assert_eq!(holders(&stack, 200.0), [false; 4]);
    assert_eq!(holders(&stack, 500.0), [true, true, true, false]);
    stack.drop_panel(list, 2);
    assert_eq!(holders(&stack, 500.0), [false; 4]);
}

#[test]
fn an_exclusive_layer_hears_escape_before_those_behind_it() {
    let mut stack = Layers::default();
    let says = |escape, exclusive| Says { escape, exclusive };
    let menu = stack.open("menu".into(), Band::MENU, None);
    let dialog = stack.open("dialog".into(), Band::DIALOG, None);
    let list = stack.open("list".into(), Band::LIST, Some(dialog));
    stack.drawn(menu, says(Some("close the menu"), None));
    assert_eq!(stack.exclusive(), None);
    stack.drawn(dialog, says(None, Some("the dialog's panel")));
    assert_eq!(stack.exclusive(), Some(&"the dialog's panel"));
    assert_eq!(stack.escape(), Some(None));
    stack.drawn(list, says(Some("close the list"), None));
    assert_eq!(stack.escape(), Some(Some(&"close the list")));
    assert_eq!(stack.exclusive(), Some(&"the dialog's panel"));
    stack.close(dialog);
    stack.close(list);
    assert_eq!(stack.exclusive(), None);
    assert_eq!(stack.escape(), Some(Some(&"close the menu")));
}
