//! The row of a list and the tab of a strip that assistive technology is told has the focus: only
//! while the list or the strip has it, and not when something around them does.
use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, FocusHandle, InteractiveElement, IntoElement, ParentElement, Render,
    Role, SharedString, Styled, TestAppContext, Window, div, px,
};

use crate::testing::ViewTest;
use crate::{
    Accessible, AutomationId, ListRows, ListState, RowHeights, RowKey, RowState, SelectionMode,
    TabItems, TabKey, TabState, TabStripState, list, tab_strip,
};

/// Three rows, or three tabs.
struct Three;

fn content() -> AnyElement {
    div().w(px(40.0)).h(px(20.0)).into_any_element()
}

impl ListRows for Three {
    fn count(&self) -> usize {
        3
    }
    fn key(&self, index: usize) -> RowKey {
        index as RowKey
    }
    fn name(&self, index: usize) -> SharedString {
        format!("Row {index}").into()
    }
    fn render(&self, rows: &[RowState], _: &mut Window, _: &mut App) -> Vec<AnyElement> {
        rows.iter().map(|_| content()).collect()
    }
}

impl TabItems for Three {
    fn count(&self) -> usize {
        3
    }
    fn key(&self, index: usize) -> TabKey {
        index as TabKey
    }
    fn title(&self, index: usize) -> SharedString {
        format!("Tab {index}").into()
    }
    fn render(&self, tabs: &[TabState], _: &mut Window, _: &mut App) -> Vec<AnyElement> {
        tabs.iter().map(|_| content()).collect()
    }
}

/// Two of a kind in one element that can have the focus itself.
enum Two {
    Lists([ListState; 2]),
    Strips([TabStripState; 2]),
}

struct Page {
    around: FocusHandle,
    two: Two,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let ids = ["first", "second"];
        let inside: Vec<AnyElement> = match &self.two {
            Two::Lists(states) => ids
                .iter()
                .zip(states)
                .map(|(id, state)| {
                    list(*id, state, Rc::new(Three))
                        .size_full()
                        .into_any_element()
                })
                .collect(),
            Two::Strips(states) => ids
                .iter()
                .zip(states)
                .map(|(id, state)| tab_strip(*id, state, Rc::new(Three)).into_any_element())
                .collect(),
        };
        div()
            .automation_id("around")
            .accessible(Role::Group, "Around")
            .track_focus(&self.around)
            .size_full()
            .children(inside.into_iter().map(|el| div().h(px(80.0)).child(el)))
    }
}

/// A window drawn for assistive technology, with the focus on the element around `two`.
fn page(cx: &mut TestAppContext, two: Two) -> ViewTest<Page> {
    let mut view = ViewTest::open(cx, (300.0, 200.0), |_, cx| Page {
        around: cx.focus_handle(),
        two,
    });
    view.activate();
    view.cx().simulate_accessibility_activation();
    focus_around(&mut view);
    view
}

fn focus_around(view: &mut ViewTest<Page>) {
    view.update(|page, window, cx| {
        window.focus(&page.around, cx);
        cx.notify();
    });
    view.settle();
    assert_eq!(named(view, "gpui_focus").as_deref(), Some("Around"));
}

/// The name of the element that the framework gives assistive technology as `what`.
fn named(view: &mut ViewTest<Page>, what: &str) -> Option<String> {
    let tree = view.update(|_, window, _| window.debug_a11y_tree_json());
    let tree = tree.expect("the window was drawn for assistive technology");
    let after = |text: &str, from: &str| {
        let start = text.find(from)? + from.len();
        let end = start + text[start..].find('"')?;
        Some(text[start..end].to_owned())
    };
    let node = after(&tree, &format!("\"{what}\": \""))?;
    let at = tree.find(&format!("\"{node}\": {{"));
    let at = at.expect("the node is one of the tree's");
    Some(after(&tree[at..], "\"label\": \"").expect("it has a name"))
}

/// The name of the row or tab that assistive technology is told has the focus, and the ones that
/// the elements on screen are recorded as.
fn told(view: &mut ViewTest<Page>) -> (Option<String>, Vec<SharedString>) {
    let name = named(view, "active_descendant_focus");
    let shown = view.elements().into_iter();
    let recorded = shown.filter(|el| el.active_descendant).map(|el| el.id);
    (name, recorded.collect())
}

fn told_only(view: &mut ViewTest<Page>, name: &str, id: &str) {
    let own = (
        Some(name.to_owned()),
        vec![SharedString::from(id.to_owned())],
    );
    assert_eq!(told(view), own);
}

#[gpui::test]
fn a_row_is_told_while_its_list_has_the_focus(cx: &mut TestAppContext) {
    let states = [(); 2].map(|_| {
        let state = ListState::new(RowHeights::Uniform(20.0), SelectionMode::Single);
        state.set_cursor(1, 1);
        state
    });
    let mut view = page(cx, Two::Lists(states));
    assert_eq!(told(&mut view), (None, vec![]), "both have a chosen row");
    view.click("second-row-2");
    assert_eq!(view.focused_control().as_deref(), Some("second"));
    told_only(&mut view, "Row 2", "second-row-2");
    view.press("up");
    told_only(&mut view, "Row 1", "second-row-1");
    focus_around(&mut view);
    assert_eq!(told(&mut view), (None, vec![]));
}

#[gpui::test]
fn a_tab_is_told_while_its_strip_has_the_focus(cx: &mut TestAppContext) {
    let states = [(); 2].map(|_| {
        let state = TabStripState::new();
        state.set_active(Some(1));
        state
    });
    let mut view = page(cx, Two::Strips(states));
    assert_eq!(told(&mut view), (None, vec![]), "both have an active tab");
    view.click("second-tab-2");
    assert_eq!(view.focused_control().as_deref(), Some("second"));
    told_only(&mut view, "Tab 2", "second-tab-2");
    view.press("left");
    told_only(&mut view, "Tab 1", "second-tab-1");
    focus_around(&mut view);
    assert_eq!(told(&mut view), (None, vec![]));
}
