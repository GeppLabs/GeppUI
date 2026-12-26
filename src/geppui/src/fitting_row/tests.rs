//! The row's items as its width changes: which are shown, that none is cut, what the keyboard and
//! assistive technology find, and the room of the elements beside it.
use gpui::{
    Context, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Render,
    SharedString, Styled, TestAppContext, Window, div, prelude::FluentBuilder, px,
};

use super::fitting_row;
use crate::testing::{RenderProbe, ViewTest};
use crate::{AutomationId, button};

/// A bar of a fixed element, the row of items and one that can shrink, as wide as the test says.
struct Bar {
    focus: FocusHandle,
    width: f32,
    items: Vec<f32>,
    /// The row has two buttons instead.
    buttons: bool,
    gap: f32,
    /// The width of the last element; without one, the row ends with the bar.
    last: Option<f32>,
    /// The last element grows as the row does.
    grows: bool,
}

impl Render for Bar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::focus::keep(&self.focus, window, cx);
        let block = |id: SharedString, width: f32, height: f32| {
            div().automation_id(id).w(px(width)).h(px(height))
        };
        let items = self.items.iter().enumerate().map(|(at, width)| {
            // Each one is higher than the one before it, and would shrink in a narrow place.
            block(format!("item-{at}").into(), *width, 10.0 + at as f32).min_w_0()
        });
        div()
            .id("bar")
            .track_focus(&self.focus)
            .flex()
            .items_start()
            .w(px(self.width))
            .child(block("first".into(), 50.0, 8.0).flex_none())
            .child(
                fitting_row()
                    .gap(self.gap)
                    .children(items)
                    .when(self.buttons, |row| {
                        let action = |id: &'static str| button(id).label("Go").width(60.0);
                        row.child(action("one")).child(action("two"))
                    }),
            )
            .children(self.last.map(|width| {
                let last = block("last".into(), width, 8.0);
                let last = last.min_w_0().overflow_hidden();
                last.when(self.grows, |last| last.flex_1())
            }))
            .on_key_down(|e: &KeyDownEvent, window, cx| {
                if e.keystroke.key == "tab" {
                    crate::layers::focus_next(window, cx);
                }
            })
    }
}

fn open(cx: &mut TestAppContext, width: f32, items: &[f32], last: Option<f32>) -> ViewTest<Bar> {
    let items = items.to_vec();
    ViewTest::open(cx, (640.0, 80.0), move |window, cx| {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Bar {
            focus,
            width,
            buttons: items.is_empty(),
            items,
            gap: 10.0,
            last,
            grows: false,
        }
    })
}

/// The numbers of the items that are shown.
fn shown(view: &mut ViewTest<Bar>) -> Vec<usize> {
    let drawn = view.ids();
    (0..9)
        .filter(|at| drawn.contains(&format!("item-{at}").as_str()))
        .collect()
}

/// An item is shown when all of it fits, at its own width, and the next one waits for the gap too.
#[gpui::test]
fn an_item_is_shown_whole_or_not_at_all(cx: &mut TestAppContext) {
    let mut view = open(cx, 50.0, &[40.0, 60.0, 20.0], None);
    // The first element takes 50 of these; the items end at 40, 110 and 140.
    let steps: [(f32, &[usize]); 8] = [
        (50.0, &[]),
        (89.0, &[]),
        (90.0, &[0]),
        (159.0, &[0]),
        (160.0, &[0, 1]),
        (189.0, &[0, 1]),
        (190.0, &[0, 1, 2]),
        (600.0, &[0, 1, 2]),
    ];
    for (width, expected) in steps {
        view.update(|bar, _, cx| {
            bar.width = width;
            cx.notify();
        });
        assert_eq!(shown(&mut view), expected, "in {width}");
        for (at, own) in [40.0, 60.0, 20.0].iter().enumerate().take(expected.len()) {
            let item = view.bounds(&format!("item-{at}"));
            assert_eq!(f32::from(item.size.width), *own, "item {at} in {width}");
            assert!(f32::from(item.right()) <= width, "item {at} in {width}");
        }
    }
}

/// The items keep their order: a narrow one never takes the place of a wide one that is left out.
#[gpui::test]
fn the_row_stops_at_the_first_item_that_does_not_fit(cx: &mut TestAppContext) {
    let mut view = open(cx, 200.0, &[40.0, 300.0, 10.0], None);
    assert_eq!(shown(&mut view), [0]);
    view.update(|bar, _, cx| {
        bar.items = vec![300.0, 40.0, 10.0];
        cx.notify();
    });
    assert_eq!(shown(&mut view), [0; 0]);
}

/// The elements beside the row have their room first, also one that could shrink.
#[gpui::test]
fn the_row_takes_only_the_room_that_is_left(cx: &mut TestAppContext) {
    let mut view = open(cx, 250.0, &[40.0, 40.0], Some(150.0));
    let steps: [(f32, &[usize], f32); 5] = [
        (290.0, &[0, 1], 150.0),
        (250.0, &[0], 150.0),
        (239.0, &[], 150.0),
        (200.0, &[], 150.0),
        (180.0, &[], 130.0),
    ];
    for (width, expected, last) in steps {
        view.update(|bar, _, cx| {
            bar.width = width;
            cx.notify();
        });
        assert_eq!(shown(&mut view), expected, "in {width}");
        let end = view.bounds("last");
        assert_eq!(f32::from(end.size.width), last, "in {width}");
        assert_eq!(f32::from(end.right()), width, "in {width}");
    }
}

/// Beside an element that grows too, the row has half of what is left, and its items stand at its
/// start.
#[gpui::test]
fn the_row_shares_the_room_with_what_grows(cx: &mut TestAppContext) {
    // The first element takes 50 of these, and the three items take 140.
    let mut view = open(cx, 250.0, &[40.0, 40.0, 40.0], Some(0.0));
    assert_eq!(shown(&mut view), [0, 1, 2]);
    view.update(|bar, _, cx| {
        bar.grows = true;
        cx.notify();
    });
    assert_eq!(shown(&mut view), [0, 1]);
    assert_eq!(f32::from(view.bounds("item-0").origin.x), 50.0);
    assert_eq!(f32::from(view.bounds("last").origin.x), 150.0);
}

/// A row without items has the room that is left and shows nothing in it.
#[gpui::test]
fn a_row_without_items_is_only_room(cx: &mut TestAppContext) {
    let mut view = open(cx, 250.0, &[], Some(50.0));
    view.update(|bar, _, cx| {
        bar.buttons = false;
        cx.notify();
    });
    let mut drawn = view.ids();
    drawn.sort_unstable();
    assert_eq!(drawn, ["first", "last"]);
    assert_eq!(f32::from(view.bounds("last").origin.x), 200.0);
    view.assert_quiet();
}

/// The bar is as high with an item that is left out as with it.
#[gpui::test]
fn what_is_left_out_keeps_the_height(cx: &mut TestAppContext) {
    let mut view = open(cx, 600.0, &[40.0, 40.0, 40.0], None);
    let at = view.bounds("item-0").origin.y;
    assert_eq!(f32::from(at), 1.0, "in the middle beside one of 12");
    view.update(|bar, _, cx| {
        bar.width = 100.0;
        cx.notify();
    });
    assert_eq!(shown(&mut view), [0]);
    assert_eq!(view.bounds("item-0").origin.y, at);
}

/// Neither Tab nor assistive technology finds a control that is left out.
#[gpui::test]
fn a_control_that_is_left_out_is_not_there(cx: &mut TestAppContext) {
    let mut view = open(cx, 600.0, &[], None);
    let tabs = |view: &mut ViewTest<Bar>| {
        let mut found = Vec::new();
        for _ in 0..3 {
            view.press("tab");
            found.extend(view.focused_control());
        }
        found
    };
    assert_eq!(tabs(&mut view), ["one", "two", "one"]);
    view.update(|bar, window, cx| {
        bar.width = 150.0;
        window.focus(&bar.focus, cx);
        cx.notify();
    });
    let drawn: Vec<_> = view.elements().into_iter().map(|own| own.id).collect();
    assert!(drawn.iter().any(|id| *id == "one"), "{drawn:?}");
    assert!(!drawn.iter().any(|id| *id == "two"), "{drawn:?}");
    assert_eq!(tabs(&mut view), ["one", "one", "one"]);
}

/// What is around the row has the keyboard while the focused item is left out.
#[gpui::test]
fn the_focus_comes_back_with_its_item(cx: &mut TestAppContext) {
    let mut view = open(cx, 600.0, &[], None);
    view.press("tab");
    view.press("tab");
    assert_eq!(view.focused_control().as_deref(), Some("two"));
    for (width, focused) in [(150.0, None), (600.0, Some("two"))] {
        let around = view.update(|bar, _, cx| {
            bar.width = width;
            cx.notify();
            bar.focus.clone()
        });
        assert_eq!(view.focused_control().as_deref(), focused, "in {width}");
        let kept = view.update(|_, window, _| around.is_focused(window));
        assert_eq!(kept, focused.is_none(), "in {width}");
    }
}

/// An item that counts each time that it is prepared.
struct Counted {
    prepared: RenderProbe,
    width: f32,
}

impl Render for Counted {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let probe = self.prepared.clone();
        let item = gpui::canvas(move |_, _, _| probe.bump(), |_, (), _, _| {});
        div()
            .flex()
            .w(px(self.width))
            .child(fitting_row().child(item.w(px(100.0)).h(px(10.0))))
    }
}

/// What is left out is laid out and goes no further, and the row asks for no frame of its own.
#[gpui::test]
fn what_is_left_out_is_not_prepared(cx: &mut TestAppContext) {
    let prepared = RenderProbe::new();
    let probe = prepared.clone();
    let mut view = ViewTest::open(cx, (640.0, 80.0), move |_, _| Counted {
        prepared: probe,
        width: 99.0,
    });
    assert_eq!(prepared.take(), 0);
    view.update(|row, _, cx| {
        row.width = 100.0;
        cx.notify();
    });
    assert_eq!(prepared.take(), 1);
    view.assert_quiet();
}

/// With the zoom, the gap grows as the items do.
#[gpui::test]
fn the_gap_follows_the_zoom(cx: &mut TestAppContext) {
    let mut view = open(cx, 600.0, &[40.0, 40.0], None);
    let gap = |view: &mut ViewTest<Bar>| {
        f32::from(view.bounds("item-1").origin.x - view.bounds("item-0").right())
    };
    assert_eq!(gap(&mut view), 10.0);
    view.update_appearance(|look| look.zoom = 2.0);
    assert_eq!(gap(&mut view), 20.0);
}

/// Two items that end where their row does, in parts of a pixel at most scales, or `past` it.
struct Exact {
    second: f32,
    past: f32,
}

impl Render for Exact {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let block = |id: &'static str, width: f32| div().automation_id(id).w(px(width)).h(px(10.0));
        let width = 40.0 + self.second - self.past;
        div().ml(px(8.0)).flex().w(px(width)).child(
            fitting_row()
                .child(block("one", 40.0))
                .child(block("two", self.second)),
        )
    }
}

/// At every scale of the screen an item that ends where the row ends is shown, and one that ends a
/// pixel of the screen after it is not.
#[gpui::test]
fn an_item_fits_to_the_pixel_at_every_scale(cx: &mut TestAppContext) {
    let mut view = ViewTest::open(cx, (640.0, 80.0), |_, _| Exact {
        second: 1.0,
        past: 0.0,
    });
    for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
        view.cx().simulate_scale_factor_change(scale);
        for second in 1..=60_u8 {
            for (past, there) in [(0.0, true), (1.0 / scale, false)] {
                view.update(|row, _, cx| {
                    row.second = f32::from(second);
                    row.past = past;
                    cx.notify();
                });
                assert_eq!(view.exists("two"), there, "{second} past {past} at {scale}");
            }
        }
    }
}

/// A row with one text of several words.
struct Words {
    width: f32,
}

impl Render for Words {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let text = div().automation_id("words").child("several words in it");
        let row = div().flex().w(px(self.width));
        row.child(fitting_row().child(text))
    }
}

/// A text that does not fit in one line is left out; it does not go on in a second one.
#[gpui::test]
fn a_text_is_left_out_before_it_is_broken(cx: &mut TestAppContext) {
    let mut view = ViewTest::open(cx, (640.0, 80.0), |_, _| Words { width: 600.0 });
    let whole = view.bounds("words");
    let own = f32::from(whole.size.width);
    for (width, there) in [(own, true), (own - 1.0, false)] {
        view.update(|row, _, cx| {
            row.width = width;
            cx.notify();
        });
        assert_eq!(view.exists("words"), there, "in {width} of {own}");
    }
    assert!(own < 600.0, "it takes its own width");
}
