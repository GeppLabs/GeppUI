//! Layers in a window: what is above what, for the eye and for the pointer, how long a layer is
//! open, and Escape.
use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AppContext, Context, Div, Entity, InteractiveElement, IntoElement, MouseButton, ParentElement,
    Render, ScrollHandle, StatefulInteractiveElement, StyleRefinement, Styled, TestAppContext,
    UniformListScrollHandle, Window, canvas, deferred, div, point, prelude::FluentBuilder, px,
    uniform_list,
};

use super::{Band, Stack, escape, layer, top};
use crate::AutomationId;
use crate::per_window::installed;
use crate::testing::ViewTest;

pub(super) type Log = Rc<RefCell<Vec<&'static str>>>;

/// A window with layers of full size, each over all the rest.
#[derive(Default)]
struct Pile {
    /// The layers, in the order of the tree: the id, the band and what Escape notes, if anything.
    layers: Vec<(&'static str, Band, Option<&'static str>)>,
    pressed: Log,
    painted: Log,
    escaped: Log,
}

impl Render for Pile {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.painted.borrow_mut().clear();
        let layers = self.layers.clone().into_iter().map(|(id, band, says)| {
            let escaped = self.escaped.clone();
            let cover = cover(id, &self.pressed, &self.painted);
            layer(id, band, cover).when_some(says, |el, says| {
                el.on_escape(move |_, _| escaped.borrow_mut().push(says))
            })
        });
        let ground = div().automation_id("ground").relative().size_full();
        ground.children(layers)
    }
}

/// Covers the element it is in, and notes when it is pressed and when it is painted.
pub(super) fn cover(id: &'static str, pressed: &Log, painted: &Log) -> Div {
    let (pressed, painted) = (pressed.clone(), painted.clone());
    let paint = canvas(
        |_, _, _| {},
        move |_, (), _, _| painted.borrow_mut().push(id),
    );
    let cover = div().absolute().top_0().left_0().size_full().occlude();
    cover.child(paint).on_mouse_down(MouseButton::Left, {
        move |_, _, _| pressed.borrow_mut().push(id)
    })
}

fn open(cx: &mut TestAppContext) -> ViewTest<Pile> {
    ViewTest::open(cx, (320.0, 200.0), |_, _| Pile::default())
}

fn show(view: &mut ViewTest<Pile>, layers: &[(&'static str, Band, Option<&'static str>)]) {
    view.update(|pile, _, cx| {
        pile.layers = layers.to_vec();
        cx.notify();
    });
}

/// The open layers, from back to front.
pub(super) fn stack<V: 'static>(view: &mut ViewTest<V>) -> Vec<String> {
    let layers = view.layers().into_iter();
    layers.map(|(id, _)| id.to_string()).collect()
}

pub(super) fn take(log: &Log) -> Vec<&'static str> {
    std::mem::take(&mut log.borrow_mut())
}

/// What a press on the window reaches, and the order in which the layers were painted.
fn pressed_and_painted(view: &mut ViewTest<Pile>) -> (Vec<&'static str>, Vec<&'static str>) {
    view.click("ground");
    view.read(|pile, _| (take(&pile.pressed), pile.painted.borrow().clone()))
}

fn escapes<V: 'static>(view: &mut ViewTest<V>) -> bool {
    let some = view.cx().update(escape);
    view.settle();
    some
}

#[gpui::test]
fn a_higher_band_is_painted_and_hit_above_a_lower_one(cx: &mut TestAppContext) {
    let mut view = open(cx);
    let (high, low) = (("high", Band::LIST, None), ("low", Band::MENU, None));
    for opened in [[high, low], [low, high]] {
        for tree in [[high, low], [low, high]] {
            show(&mut view, &[]);
            show(&mut view, &opened[..1]);
            show(&mut view, &tree);
            assert_eq!(stack(&mut view), ["low", "high"]);
            let seen = pressed_and_painted(&mut view);
            assert_eq!(seen, (vec!["high"], vec!["low", "high"]));
        }
    }
}

#[gpui::test]
fn in_a_band_the_layer_that_opened_later_is_above(cx: &mut TestAppContext) {
    let mut view = open(cx);
    let (a, b) = (("a", Band::MENU, None), ("b", Band::MENU, None));
    show(&mut view, &[b]);
    show(&mut view, &[a, b]);
    let seen = pressed_and_painted(&mut view);
    assert_eq!(seen, (vec!["a"], vec!["b", "a"]));
    // It opens again, above the one that stayed.
    show(&mut view, &[a]);
    show(&mut view, &[a, b]);
    let seen = pressed_and_painted(&mut view);
    assert_eq!(seen, (vec!["b"], vec!["a", "b"]));
}

#[gpui::test]
fn a_layer_is_open_for_as_long_as_it_is_drawn(cx: &mut TestAppContext) {
    let mut view = open(cx);
    assert_eq!(view.cx().update(|window, cx| top(window, cx)), None);
    let (menu, list) = (("menu", Band::MENU, None), ("list", Band::LIST, None));
    show(&mut view, &[menu, list]);
    let layers = view.layers();
    let names = [("menu".into(), Band::MENU), ("list".into(), Band::LIST)];
    assert_eq!(layers, names);
    let innermost = view.cx().update(|window, cx| top(window, cx));
    assert_eq!(innermost.as_deref(), Some("list"));
    assert_eq!(view.ids(), ["ground"], "a layer's id is no automation id");
    show(&mut view, &[menu]);
    assert_eq!(stack(&mut view), ["menu"]);
    show(&mut view, &[]);
    assert_eq!(stack(&mut view), [""; 0]);
}

/// Two bubbles under one field, whose id is not the program's.
#[gpui::test]
fn two_layers_of_one_id_in_one_place_share_an_entry(cx: &mut TestAppContext) {
    let mut view = open(cx);
    let (note, menu) = (("note", Band::DIALOG, None), ("menu", Band::MENU, None));
    show(&mut view, &[note, note, menu]);
    assert_eq!(stack(&mut view), ["menu", "note"]);
    let seen = pressed_and_painted(&mut view);
    assert_eq!(seen, (vec!["note"], vec!["menu", "note", "note"]));
    show(&mut view, &[note, menu]);
    assert_eq!(stack(&mut view), ["menu", "note"]);
}

/// The framework's own element with a small priority, last in the tree.
#[gpui::test]
fn an_element_with_a_small_priority_is_under_the_lowest_band_of_the_components(
    cx: &mut TestAppContext,
) {
    struct Raw(Log, Log);
    impl Render for Raw {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.1.borrow_mut().clear();
            let notice = layer("notice", Band::NOTICE, cover("notice", &self.0, &self.1));
            let raw = deferred(cover("raw", &self.0, &self.1)).with_priority(3);
            let ground = div().automation_id("ground").relative().size_full();
            ground.child(notice).child(raw)
        }
    }
    let mut view = ViewTest::open(cx, (320.0, 200.0), |_, _| {
        Raw(Log::default(), Log::default())
    });
    view.click("ground");
    let seen = view.read(|raw, _| (take(&raw.0), raw.1.borrow().clone()));
    assert_eq!(seen, (vec!["notice"], vec!["raw", "notice"]));
}

#[gpui::test]
fn a_layer_given_another_band_opens_again_in_it(cx: &mut TestAppContext) {
    let mut view = open(cx);
    show(
        &mut view,
        &[("a", Band::MENU, None), ("b", Band::DIALOG, None)],
    );
    assert_eq!(stack(&mut view), ["a", "b"]);
    show(
        &mut view,
        &[("a", Band::LIST, None), ("b", Band::DIALOG, None)],
    );
    assert_eq!(pressed_and_painted(&mut view).0, ["a"]);
    assert_eq!(stack(&mut view), ["b", "a"]);
}

#[gpui::test]
fn escape_reaches_only_the_innermost_layer(cx: &mut TestAppContext) {
    let mut view = open(cx);
    assert!(!escapes(&mut view), "no layer is open");
    let (menu, list) = (
        ("menu", Band::MENU, Some("menu")),
        ("list", Band::LIST, None),
    );
    let dialog = ("dialog", Band::DIALOG, Some("dialog"));
    let escaped = view.read(|pile, _| pile.escaped.clone());
    show(&mut view, &[menu, dialog, list]);
    assert!(escapes(&mut view));
    assert_eq!(take(&escaped), ["dialog"]);
    // The layer drawn again does what it says now.
    show(
        &mut view,
        &[menu, ("dialog", Band::DIALOG, Some("ask first")), list],
    );
    assert!(escapes(&mut view));
    assert_eq!(take(&escaped), ["ask first"]);
    show(&mut view, &[menu, ("dialog", Band::DIALOG, None), list]);
    assert!(escapes(&mut view));
    assert_eq!(take(&escaped), ["menu"]);
    show(&mut view, &[list]);
    assert!(!escapes(&mut view), "no open layer has a handler");
    assert_eq!(take(&escaped), [""; 0]);
}

/// A view hears Escape while it is updated, and its own layer changes it.
#[gpui::test]
fn a_view_may_ask_for_escape_and_answer_it(cx: &mut TestAppContext) {
    struct Asks(bool);
    impl Render for Asks {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let view = cx.entity();
            let asks = layer("asks", Band::MENU, div()).on_escape(move |window, cx| {
                assert_eq!(top(window, cx).as_deref(), Some("asks"));
                view.update(cx, |asks, cx| {
                    asks.0 = false;
                    cx.notify();
                });
            });
            div().size_full().children(self.0.then_some(asks))
        }
    }
    let mut view = ViewTest::open(cx, (320.0, 200.0), |_, _| Asks(true));
    assert!(view.update(|_, window, cx| escape(window, cx)));
    assert_eq!(stack(&mut view), [""; 0]);
    assert!(!view.update(|_, window, cx| escape(window, cx)));
}

/// A box with a cover in it, given by the framework's own element and by a layer.
#[gpui::test]
fn a_layer_keeps_its_childs_place(cx: &mut TestAppContext) {
    struct Boxed(bool);
    impl Render for Boxed {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let cover = div().automation_id("cover").absolute().size_full();
            let frame = div().automation_id("frame").relative();
            let frame = frame.ml(px(30.0)).mt(px(20.0)).w(px(100.0)).h(px(50.0));
            div().size_full().child(if self.0 {
                frame.child(layer("cover", Band::MENU, cover))
            } else {
                frame.child(deferred(cover))
            })
        }
    }
    for layered in [true, false] {
        let mut view = ViewTest::open(cx, (320.0, 200.0), |_, _| Boxed(layered));
        let frame = view.bounds("frame");
        assert_eq!(view.bounds("cover"), frame);
    }
}

/// In a box that is scrolled: the layer drawn in its first round, and one that waits for what is
/// open in a lower one.
#[gpui::test]
fn a_layer_in_scrolled_content_keeps_its_childs_place(cx: &mut TestAppContext) {
    struct Scrolled {
        waits: bool,
        scroll: ScrollHandle,
    }
    impl Render for Scrolled {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let cover = div().automation_id("cover").absolute().size_full();
            let frame = div().automation_id("frame").relative().flex_none();
            let frame = frame.ml(px(30.0)).mt(px(90.0)).w(px(100.0)).h(px(50.0));
            let frame = frame.child(layer("cover", Band::DIALOG, cover));
            let rows = div().flex().flex_col().h(px(600.0)).child(frame);
            let list = layer("list", Band::LIST, div());
            let below = layer("below", Band::MENU, div().child(list));
            let scrolled = div().id("scrolled").size_full().overflow_y_scroll();
            let scrolled = scrolled.track_scroll(&self.scroll).child(rows);
            let below = self.waits.then_some(below);
            div().size_full().children(below).child(scrolled)
        }
    }
    for waits in [false, true] {
        let mut view = ViewTest::open(cx, (320.0, 200.0), |_, _| Scrolled {
            waits,
            scroll: ScrollHandle::new(),
        });
        let before = view.bounds("frame");
        assert_eq!(view.bounds("cover"), before);
        view.update(|scrolled, _, cx| {
            scrolled.scroll.set_offset(point(px(0.0), px(-40.0)));
            cx.notify();
        });
        let frame = view.bounds("frame");
        assert_eq!(frame.top(), before.top() - px(40.0));
        assert_eq!(view.bounds("cover"), frame, "waits: {waits}");
    }
}

/// A view that holds a layer and is not drawn again while only its parent is.
#[gpui::test]
fn a_layer_in_a_cached_view_stays_in_the_stack(cx: &mut TestAppContext) {
    struct Inner {
        renders: usize,
        escaped: Log,
    }
    impl Render for Inner {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.renders += 1;
            let escaped = self.escaped.clone();
            div().size_full().child(
                layer("inner", Band::MENU, div())
                    .on_escape(move |_, _| escaped.borrow_mut().push("inner")),
            )
        }
    }
    struct Outer(Entity<Inner>, bool);
    impl Render for Outer {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let inner = gpui::AnyView::from(self.0.clone());
            let inner = inner.cached(StyleRefinement::default().size_full());
            let later = self.1.then(|| layer("later", Band::MENU, div()));
            div().size_full().children(later).child(inner)
        }
    }
    let escaped = Log::default();
    let mut view = ViewTest::open(cx, (320.0, 200.0), |_, cx| {
        let escaped = escaped.clone();
        Outer(
            cx.new(|_| Inner {
                renders: 0,
                escaped,
            }),
            false,
        )
    });
    let renders = |view: &ViewTest<Outer>| view.read(|outer, cx| outer.0.read(cx).renders);
    let before = renders(&view);
    for later in [true, false, true] {
        view.update(|outer, _, cx| {
            outer.1 = later;
            cx.notify();
        });
        // It keeps its place: what opens later in its band is above it.
        let open: &[&str] = if later {
            &["inner", "later"]
        } else {
            &["inner"]
        };
        assert_eq!(stack(&mut view), open);
    }
    assert_eq!(renders(&view), before, "the inner view was drawn again");
    assert!(escapes(&mut view));
    assert_eq!(take(&escaped), ["inner"]);
}

/// A list lays its first row out to know the height of all, also when the row is out of view.
#[gpui::test]
fn a_row_that_is_only_measured_opens_no_layer(cx: &mut TestAppContext) {
    struct Rows(UniformListScrollHandle);
    impl Render for Rows {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let rows = uniform_list("rows", 100, |range, _, _| {
                let row = |at| {
                    let note = (at == 0).then(|| layer("note", Band::MENU, div()));
                    div().h(px(20.0)).children(note)
                };
                range.map(row).collect::<Vec<_>>()
            });
            rows.track_scroll(&self.0).size_full()
        }
    }
    let mut view = ViewTest::open(cx, (320.0, 200.0), |_, _| {
        Rows(UniformListScrollHandle::new())
    });
    for (row, there) in [(0, true), (50, false), (0, true)] {
        view.update(|rows, _, cx| {
            rows.0.scroll_to_item(row, gpui::ScrollStrategy::Top);
            cx.notify();
        });
        assert_eq!(stack(&mut view) == ["note"], there, "row {row}");
    }
}

#[gpui::test]
fn each_window_has_its_own_stack(cx: &mut TestAppContext) {
    let mut first = open(cx);
    let mut second = open(cx);
    show(&mut first, &[("menu", Band::MENU, Some("menu"))]);
    assert_eq!(stack(&mut first), ["menu"]);
    assert_eq!(stack(&mut second), [""; 0]);
    assert!(!escapes(&mut second));
    show(&mut second, &[("list", Band::LIST, None)]);
    let windows = |cx: &mut TestAppContext| {
        cx.update(|cx| installed::<Rc<RefCell<Stack>>>(cx).map_or(0, |all| all.borrow().len()))
    };
    assert_eq!(windows(cx), 2);
    second.cx().update(|window, _| window.remove_window());
    cx.run_until_parked();
    assert_eq!(windows(cx), 1);
    assert_eq!(stack(&mut first), ["menu"]);
}

#[gpui::test]
fn an_open_layer_at_rest_requests_no_frame(cx: &mut TestAppContext) {
    let mut view = open(cx);
    show(
        &mut view,
        &[("menu", Band::MENU, None), ("list", Band::LIST, None)],
    );
    view.assert_quiet();
}
