//! A control in a row of a tree: a press on it is its own, and the row is as it was.
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, IntoElement, ParentElement, Render, SharedString, Styled,
    TestAppContext, Window, div, px,
};

use super::{TreeHierarchy, TreeNodes, TreeRow, TreeState, tree};
use crate::button;
use crate::list::RowKey;
use crate::testing::ViewTest;

/// Three nodes of the top level, each with a button.
#[derive(Default)]
struct Nodes {
    off: Cell<bool>,
    pressed: Rc<Cell<usize>>,
}

impl TreeHierarchy for Nodes {
    fn children(&self, parent: Option<RowKey>) -> usize {
        if parent.is_none() { 3 } else { 0 }
    }
    fn child(&self, _: Option<RowKey>, index: usize) -> RowKey {
        index as RowKey
    }
    fn has_children(&self, _: RowKey) -> bool {
        false
    }
}

impl TreeNodes for Nodes {
    fn name(&self, node: RowKey) -> SharedString {
        format!("Node {node}").into()
    }
    fn render(&self, rows: &[TreeRow], _: &mut Window, _: &mut App) -> Vec<AnyElement> {
        let row = |row: &TreeRow| {
            let pressed = self.pressed.clone();
            let own = button(format!("button-{}", row.node))
                .label("Go")
                .height(20.0, 5.0)
                .disabled(self.off.get())
                .on_click(move |_, _, _| pressed.set(pressed.get() + 1));
            div().flex().child(own).into_any_element()
        };
        rows.iter().map(row).collect()
    }
}

struct Page {
    state: TreeState,
    nodes: Rc<Nodes>,
    told: Rc<RefCell<Vec<String>>>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (selected, activated) = (self.told.clone(), self.told.clone());
        let files = tree("files", &self.state, self.nodes.clone())
            .on_select(move |key, _, _, _| selected.borrow_mut().push(format!("select {key}")))
            .on_activate(move |key, _, _, _| {
                activated.borrow_mut().push(format!("activate {key}"))
            });
        div().child(files.w(px(300.0)).h(px(200.0)))
    }
}

#[gpui::test]
fn a_press_on_a_control_in_a_row_leaves_the_row(cx: &mut TestAppContext) {
    let mut view = ViewTest::open(cx, (400.0, 300.0), |_, _| Page {
        state: TreeState::new(24.0),
        nodes: Rc::default(),
        told: Rc::default(),
    });
    let nodes = view.read(|page, _| page.nodes.clone());
    let told = view.read(|page, _| page.told.clone());
    view.click("files-row-0");
    assert_eq!(told.take(), ["select 0"]);
    view.click("button-1");
    assert_eq!((nodes.pressed.take(), told.take()), (1, vec![]));
    nodes.off.set(true);
    view.update(|_, _, cx| cx.notify());
    for _ in 0..2 {
        view.click("button-2");
    }
    assert_eq!((nodes.pressed.take(), told.take()), (0, vec![]));
}
