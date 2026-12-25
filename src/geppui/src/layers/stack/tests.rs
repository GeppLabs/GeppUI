//! The order of the layers, without a window.
use super::{Band, Says, Stack, priority};

type Layers = Stack<&'static str, &'static str>;

/// Opens a layer of the window's own and gives its key and its priority.
fn open(stack: &mut Layers, id: &'static str, band: Band) -> (u64, usize) {
    let key = stack.open(id.into(), band, None);
    (key, stack.priority(key))
}

fn ids(stack: &Layers) -> Vec<String> {
    stack.layers().map(|(id, _)| id.to_string()).collect()
}

/// The layer is drawn, and does `escape` on Escape. Gives back what it did before.
fn answers(stack: &mut Layers, key: u64, escape: Option<&'static str>) -> Option<&'static str> {
    let says = Says {
        escape,
        exclusive: None,
    };
    stack.drawn(key, says)?.escape
}

#[test]
fn the_band_decides_before_the_order_of_opening() {
    let mut stack = Stack::default();
    let list = open(&mut stack, "list", Band::LIST).1;
    let dialog = open(&mut stack, "dialog", Band::DIALOG).1;
    let notice = open(&mut stack, "notice", Band::NOTICE).1;
    let menu = open(&mut stack, "menu", Band::MENU).1;
    assert!(notice < menu && menu < dialog && dialog < list);
    assert_eq!(ids(&stack), ["notice", "menu", "dialog", "list"]);
    // A program's own band goes between the library's.
    let between = open(&mut stack, "between", Band::new(25)).1;
    assert!(menu < between && between < dialog);
    assert_eq!(ids(&stack), ["notice", "menu", "between", "dialog", "list"]);
}

#[test]
fn a_later_layer_of_the_same_band_is_above() {
    let mut stack = Stack::default();
    let (first, below) = open(&mut stack, "first", Band::MENU);
    let above = open(&mut stack, "second", Band::MENU).1;
    assert!(below < above);
    // The first one closes, and what opens then is above the one that stayed.
    assert!(stack.close(first).is_some());
    assert!(open(&mut stack, "third", Band::MENU).1 > above);
    assert_eq!(ids(&stack), ["second", "third"]);
}

/// The order is that of the band alone: what is open in another one changes nothing.
#[test]
fn the_order_starts_again_when_a_band_has_no_layer() {
    let mut stack = Stack::default();
    open(&mut stack, "notice", Band::NOTICE);
    let (key, first) = open(&mut stack, "one", Band::MENU);
    assert_eq!(first, priority(Band::MENU, 0));
    open(&mut stack, "dialog", Band::DIALOG);
    stack.close(key);
    open(&mut stack, "another notice", Band::NOTICE);
    assert_eq!(open(&mut stack, "two", Band::MENU).1, first);
}

/// The last places are of the same height, and still in the order of opening for Escape.
#[test]
fn past_the_last_place_layers_share_it() {
    let mut stack = Stack::default();
    let mut below = open(&mut stack, "first", Band::MENU).0;
    let mut last = 0;
    for _ in 0..70_000 {
        let (key, place) = open(&mut stack, "next", Band::MENU);
        stack.close(below);
        (below, last) = (key, place);
    }
    assert_eq!(last, priority(Band::MENU, u16::MAX));
    assert!(last < priority(Band::new(21), 0));
    assert_eq!(open(&mut stack, "newest", Band::MENU).1, last);
    assert_eq!(ids(&stack), ["next", "newest"]);
}

#[test]
fn escape_is_of_the_innermost_layer_that_has_one() {
    let mut stack = Stack::default();
    assert_eq!(stack.escape(), None);
    let menu = open(&mut stack, "menu", Band::MENU).0;
    let dialog = open(&mut stack, "dialog", Band::DIALOG).0;
    open(&mut stack, "list", Band::LIST);
    assert_eq!(stack.escape(), None, "no layer has one");
    assert_eq!(answers(&mut stack, menu, Some("close the menu")), None);
    assert_eq!(stack.escape(), Some(Some(&"close the menu")));
    answers(&mut stack, dialog, Some("close the dialog"));
    assert_eq!(stack.escape(), Some(Some(&"close the dialog")));
    let said = stack.close(dialog).and_then(|said| said.escape);
    assert_eq!(said, Some("close the dialog"));
    assert_eq!(stack.escape(), Some(Some(&"close the menu")));
    let before = answers(&mut stack, menu, None);
    assert_eq!(before, Some("close the menu"));
    assert_eq!(stack.escape(), None);
}
