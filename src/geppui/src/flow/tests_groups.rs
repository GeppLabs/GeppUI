//! Parts that are in one thing for assistive technology.
use gpui::{TestAppContext, px};

use super::tests::{Page, Parts, page, top_of, wheel};
use super::tests_tab::walk;
use crate::list::ScrollTo;
use crate::testing::ViewTest;

/// Forty parts of 30px with two buttons in each, those from 3 to 29 in group 1 and, of them, those
/// from 10 to 19 in group 2.
fn grouped(cx: &mut TestAppContext) -> ViewTest<Page> {
    let parts = Parts::new(40, 30.0);
    parts.acts.borrow_mut().extend(0..40);
    *parts.within.borrow_mut() = Box::new(|key| match key {
        10..20 => vec![1, 2],
        3..30 => vec![1],
        _ => Vec::new(),
    });
    page(cx, &parts)
}

/// The names of what assistive technology finds in what is called `name`.
fn inside(view: &mut ViewTest<Page>, name: &str) -> Vec<String> {
    let tree = view.update(|_, window, _| window.debug_a11y_tree_json());
    let tree = tree.expect("the window was drawn for assistive technology");
    let nodes: Vec<&str> = tree.split("\n    \"").collect();
    let label = |node: &str| {
        let label = node.split("\"label\": \"").nth(1)?;
        label.split('"').next().map(str::to_owned)
    };
    let node = nodes
        .iter()
        .find(|node| label(node).as_deref() == Some(name));
    let node = node.unwrap_or_else(|| panic!("nothing is called {name}: {tree}"));
    let children = node.split("\"children\": [").nth(1).unwrap_or_default();
    let children = children.split(']').next().unwrap_or_default();
    let ids = children.split('"').skip(1).step_by(2);
    ids.filter_map(|id| {
        let start = format!("{id}\": {{");
        label(nodes.iter().find(|node| node.starts_with(&start))?)
    })
    .collect()
}

fn go(keys: std::ops::Range<u64>) -> Vec<String> {
    keys.flat_map(|key| ["first", "last"].map(|which| format!("Go {which} {key}")))
        .collect()
}

#[gpui::test]
fn the_parts_of_a_group_are_in_its_element(cx: &mut TestAppContext) {
    let mut view = grouped(cx);
    view.cx().simulate_accessibility_activation();
    view.settle();
    assert_eq!(
        inside(&mut view, "Items"),
        [go(0..3), vec!["Group 1".into()]].concat()
    );
    assert_eq!(inside(&mut view, "Group 1"), go(3..7));
    // It goes from the first of its parts that is there to the last, wherever they are.
    wheel(&mut view, -240.0);
    assert_eq!(inside(&mut view, "Items"), ["Group 1"]);
    assert_eq!(
        inside(&mut view, "Group 1"),
        [go(8..10), vec!["Group 2".into()]].concat()
    );
    assert_eq!(inside(&mut view, "Group 2"), go(10..15));
    let place = view.bounds("items").top();
    assert_eq!(view.bounds("group-1").top(), place);
    assert_eq!(view.bounds("group-2").top(), place + px(60.0));
    assert_eq!(view.bounds("group-2").size.height, px(150.0));
    assert_eq!(top_of(&mut view, 12), px(120.0));
    // The one that is held is in its group too, with what stands for those between.
    let goes_to = |view: &mut ViewTest<Page>, index, to| {
        view.update(|page, _, cx| {
            page.held = Some(4);
            page.state.scroll_to(index, to);
            cx.notify();
        });
    };
    goes_to(&mut view, 22, ScrollTo::Top);
    assert_eq!(
        inside(&mut view, "Group 1"),
        [go(4..5), go(22..29)].concat()
    );
    goes_to(&mut view, 39, ScrollTo::Nearest);
    assert_eq!(inside(&mut view, "Group 1"), go(4..5));
    // Of the 40, 29 were built by now, of 30px; the others say 100px.
    assert_eq!(top_of(&mut view, 4), px(4.0 * 30.0 - (1970.0 - 200.0)));
}

#[gpui::test]
fn groups_change_no_stop_of_tab(cx: &mut TestAppContext) {
    let mut view = grouped(cx);
    view.click("before");
    view.press("tab");
    let on = walk(&mut view, "tab", "after");
    let all: Vec<_> = (0..40)
        .flat_map(|key| ["first", "last"].map(|which| format!("{which}-{key}")))
        .collect();
    assert_eq!(on[..80], all);
    let mut back = walk(&mut view, "shift-tab", "first-0");
    back.reverse();
    assert_eq!(back, all);
}
