//! The band that only a question has, and the ground that assistive technology does not find while
//! it is taken.
use gpui::{
    AppContext, Context, Element, Empty, Entity, IntoElement, ParentElement, Render, Role, Styled,
    TestAppContext, Window, accesskit::Node, div,
};

use super::guard::Veil;
use super::{Band, claim, ground, layer, repeats, set_repeats};
use crate::testing::{RenderProbe, ViewTest};
use crate::{AutomationId, button};

/// What has the band, or waits for it.
struct Own;

struct Page {
    own: Vec<Entity<Own>>,
    /// Whether each of them had the band in the last frame.
    has: Vec<bool>,
    renders: RenderProbe,
}

impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.renders.bump();
        let has = self
            .own
            .iter()
            .map(|own| claim(own, |_, _, _| {}, window, cx));
        self.has = has.collect();
        let taken = self.has.contains(&true);
        let guard = taken.then(|| layer("guard", Band::GUARD, div().size_full()));
        ground(
            div()
                .automation_id("page")
                .size_full()
                .child(button("behind").label("Behind"))
                .children(guard),
        )
    }
}

fn page(cx: &mut TestAppContext) -> ViewTest<Page> {
    ViewTest::open(cx, (320.0, 200.0), |_, _| Page {
        own: Vec::new(),
        has: Vec::new(),
        renders: RenderProbe::new(),
    })
}

/// The number of `own` that ask for the band from now on.
fn asks(view: &mut ViewTest<Page>, count: usize) {
    view.update(|page, _, cx| {
        page.own.truncate(count);
        page.own.resize_with(count, || cx.new(|_| Own));
        cx.notify();
    });
}

#[test]
fn a_program_has_no_band_as_high_as_the_guard() {
    assert!(Band::new(u8::MAX) < Band::GUARD);
    assert_eq!(Band::new(200), Band::new(199));
    assert!(Band::new(199) > Band::new(198));
    assert!(Band::LIST < Band::new(198));
}

#[gpui::test]
fn one_has_the_band_until_it_is_gone(cx: &mut TestAppContext) {
    let mut view = page(cx);
    asks(&mut view, 2);
    assert_eq!(view.read(|page, _| page.has.clone()), [true, false]);
    // The first one goes, and the window is drawn again for the one that waits.
    let first = view.update(|page, _, _| page.own.remove(0));
    assert_eq!(view.read(|page, _| page.has.clone()), [true, false]);
    view.cx().update(|_, _| drop(first));
    view.settle();
    assert_eq!(view.read(|page, _| page.has.clone()), [true]);
    view.assert_quiet();
}

/// What was drawn before the band was taken is drawn once more, and then no more.
#[gpui::test]
fn the_window_is_drawn_twice_when_it_is_taken(cx: &mut TestAppContext) {
    let mut view = page(cx);
    let renders = view.read(|page, _| page.renders.clone());
    view.update(|page, _, cx| {
        page.own.push(cx.new(|_| Own));
        renders.take();
        cx.notify();
    });
    assert_eq!(renders.take(), 2);
    view.update(|_, _, cx| cx.notify());
    assert_eq!(renders.take(), 1);
    view.assert_quiet();
}

/// Each window has its own, and a button in it hears whether the key is held while it is taken.
#[gpui::test]
fn a_held_key_is_known_while_the_band_is_taken(cx: &mut TestAppContext) {
    let mut view = page(cx);
    let known = |view: &mut ViewTest<Page>| view.cx().update(|window, cx| repeats(window, cx));
    let set = |view: &mut ViewTest<Page>| {
        view.cx().update(|window, cx| set_repeats(true, window, cx));
    };
    set(&mut view);
    assert_eq!(known(&mut view), None);
    asks(&mut view, 1);
    assert_eq!(known(&mut view), Some(false));
    set(&mut view);
    assert_eq!(known(&mut view), Some(true));
    view.update(|page, _, _| page.own.clear());
    assert_eq!(known(&mut view), None);
}

/// The ids and the roles of the elements that the window gives assistive technology.
fn told(view: &mut ViewTest<Page>) -> String {
    let tree = view.update(|_, window, _| window.debug_a11y_tree_json());
    tree.expect("the window was drawn for assistive technology")
}

#[gpui::test]
fn the_ground_is_an_element_only_while_it_is_hidden(cx: &mut TestAppContext) {
    let mut view = page(cx);
    view.cx().simulate_accessibility_activation();
    asks(&mut view, 0);
    let is_ground = |tree: &str| tree.contains("layers-ground");
    let tree = told(&mut view);
    assert!(tree.contains("\"Behind\""), "{tree}");
    assert!(!is_ground(&tree), "{tree}");
    asks(&mut view, 1);
    assert!(is_ground(&told(&mut view)));
    asks(&mut view, 0);
    assert!(!is_ground(&told(&mut view)));
}

/// The tree that the framework writes for a test does not say this.
#[test]
fn a_veil_that_is_an_element_is_a_hidden_one() {
    let veil = Veil::new("veil", Empty);
    assert_eq!(veil.a11y_role(), None, "nothing has the band");
    let mut node = Node::new(Role::Group);
    veil.write_a11y_info(&mut node);
    assert!(node.is_hidden());
}
