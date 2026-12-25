//! Layers in one another, in a window: what is above what, for the eye and for the pointer, and
//! what a press outside is.
use gpui::{
    AnyView, App, AppContext, Context, Div, Entity, IntoElement, Modifiers, ParentElement, Render,
    StyleRefinement, Styled, TestAppContext, Window, deferred, div, point, prelude::FluentBuilder,
    px, uniform_list,
};

use super::tests::{Log, cover, stack, take};
use super::{Band, Layer, layer};
use crate::testing::ViewTest;
use crate::{
    AnchorHandle, AutomationId, anchor_probe, button, dialog, popover, select, validation_bubble,
};

/// Layers of full size: those of each row stand in one another, from the window inwards.
#[derive(Default)]
struct Rows {
    rows: Vec<Vec<(&'static str, Band)>>,
    pressed: Log,
    painted: Log,
}

fn nested(row: &[(&'static str, Band)], pressed: &Log, painted: &Log) -> Option<Layer> {
    let ((id, band), inner) = row.split_first()?;
    let cover = cover(id, pressed, painted).children(nested(inner, pressed, painted));
    Some(layer(*id, *band, cover))
}

impl Render for Rows {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.painted.borrow_mut().clear();
        let rows = self.rows.iter();
        let layers = rows.filter_map(|row| nested(row, &self.pressed, &self.painted));
        let ground = div().automation_id("ground").relative().size_full();
        ground.children(layers)
    }
}

fn show(view: &mut ViewTest<Rows>, rows: &[&[(&'static str, Band)]]) {
    view.update(|view, _, cx| {
        view.rows = rows.iter().map(|row| row.to_vec()).collect();
        cx.notify();
    });
}

/// What a press on the window reaches, and the order in which the layers were painted.
fn pressed_and_painted(view: &mut ViewTest<Rows>) -> (Vec<&'static str>, Vec<&'static str>) {
    view.click("ground");
    view.read(|rows, _| (take(&rows.pressed), rows.painted.borrow().clone()))
}

const LOW: (&str, Band) = ("low", Band::MENU);
const LIST: (&str, Band) = ("list", Band::LIST);
const DEEPER: (&str, Band) = ("deeper", Band::NOTICE);
const HIGH: (&str, Band) = ("high", Band::DIALOG);

/// The framework hears a press on what it prepared last, and it prepares a layer in another one
/// after the window's own.
#[gpui::test]
fn a_high_layer_is_hit_above_a_list_nested_in_a_lower_one(cx: &mut TestAppContext) {
    let mut view = ViewTest::open(cx, (320.0, 200.0), |_, _| Rows::default());
    let painted = vec!["low", "list", "deeper", "high"];
    let whole: &[&[_]] = &[&[LOW, LIST, DEEPER], &[HIGH]];
    let turned: &[&[_]] = &[&[HIGH], &[LOW, LIST, DEEPER]];
    // The lower ones open after the high one, before it and with it.
    let firsts: [&[&[_]]; 3] = [&[&[HIGH]], &[&[LOW, LIST]], &[]];
    for first in firsts {
        for then in [whole, turned] {
            show(&mut view, &[]);
            show(&mut view, first);
            show(&mut view, then);
            let seen = pressed_and_painted(&mut view);
            assert_eq!(seen, (vec!["high"], painted.clone()), "after {first:?}");
        }
    }
    // Without the high one, the innermost has the press.
    show(&mut view, &whole[..1]);
    let seen = pressed_and_painted(&mut view);
    assert_eq!(seen, (vec!["deeper"], vec!["low", "list", "deeper"]));
}

/// The high layer is in a view that is not drawn again when a list opens below it.
#[gpui::test]
fn a_layer_in_a_cached_view_is_hit_above_what_opens_below_it(cx: &mut TestAppContext) {
    struct Outer(Entity<Rows>, bool, Log);
    impl Render for Outer {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let row: &[_] = if self.1 { &[LOW, LIST] } else { &[LOW] };
            let inner = AnyView::from(self.0.clone());
            let inner = inner.cached(StyleRefinement::default().absolute().size_full());
            let low = nested(row, &self.2, &Log::default());
            div().size_full().relative().children(low).child(inner)
        }
    }
    let pressed = Log::default();
    let mut view = ViewTest::open(cx, (320.0, 200.0), |_, cx| {
        let rows = Rows {
            rows: vec![vec![HIGH]],
            pressed: pressed.clone(),
            painted: Log::default(),
        };
        Outer(cx.new(|_| rows), false, pressed.clone())
    });
    for open in [true, false, true] {
        view.update(|outer, _, cx| {
            outer.1 = open;
            cx.notify();
        });
        view.click("ground");
        assert_eq!(take(&pressed), ["high"], "with the list open: {open}");
    }
    view.assert_quiet();
}

/// The framework fails on the eleventh, so it is drawn where it stands.
#[gpui::test]
fn a_layer_in_too_many_others_is_drawn_in_its_place(cx: &mut TestAppContext) {
    let names = [
        "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12",
    ];
    let row = names.map(|name| (name, Band::MENU));
    let mut view = ViewTest::open(cx, (320.0, 200.0), |_, _| Rows::default());
    show(&mut view, &[&row]);
    assert_eq!(stack(&mut view), names);
    let seen = pressed_and_painted(&mut view);
    assert_eq!(seen, (vec!["12"], names.to_vec()));
    // What opens above them all waits as long as there is a round, and is painted above.
    show(&mut view, &[&row, &[HIGH]]);
    assert_eq!(pressed_and_painted(&mut view).1.last(), Some(&"high"));
    view.assert_quiet();
}

/// A band below the owner's tells whether the layer knows it.
#[gpui::test]
fn a_layer_opened_from_a_virtual_list_knows_its_owner(cx: &mut TestAppContext) {
    struct Listed;
    impl Render for Listed {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let rows = uniform_list("rows", 3, |range, _, _| {
                let row = |at| {
                    let note = (at == 1).then(|| layer("note", Band::NOTICE, div()));
                    div().h(px(20.0)).children(note)
                };
                range.map(row).collect::<Vec<_>>()
            });
            let menu = div().absolute().size_full().child(rows.size_full());
            div().size_full().child(layer("menu", Band::MENU, menu))
        }
    }
    let mut view = ViewTest::open(cx, (320.0, 200.0), |_, _| Listed);
    assert_eq!(stack(&mut view), ["menu", "note"]);
}

#[gpui::test]
fn a_layer_opened_from_a_cached_view_knows_its_owner(cx: &mut TestAppContext) {
    struct Outer(Entity<Rows>, bool);
    impl Render for Outer {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let inner = AnyView::from(self.0.clone());
            let inner = inner.cached(StyleRefinement::default().size_full());
            let menu = div().absolute().size_full().child(inner);
            let later = self.1.then(|| layer("later", Band::MENU, div()));
            let menu = layer("menu", Band::MENU, menu);
            div().size_full().relative().children(later).child(menu)
        }
    }
    let mut view = ViewTest::open(cx, (320.0, 200.0), |_, cx| {
        let rows = Rows {
            rows: vec![vec![DEEPER]],
            ..Rows::default()
        };
        Outer(cx.new(|_| rows), false)
    });
    assert_eq!(stack(&mut view), ["menu", "deeper"]);
    let pressed = view.read(|outer, cx| outer.0.read(cx).pressed.clone());
    for later in [true, false] {
        view.update(|outer, _, cx| {
            outer.1 = later;
            cx.notify();
        });
        let open: &[&str] = if later {
            &["menu", "deeper", "later"]
        } else {
            &["menu", "deeper"]
        };
        assert_eq!(stack(&mut view), open);
        view.click("ground");
        assert_eq!(take(&pressed), ["deeper"]);
    }
}

/// What the framework's own element holds is prepared when the layer around it is done.
#[gpui::test]
fn a_layer_in_the_frameworks_own_element_belongs_to_none(cx: &mut TestAppContext) {
    struct Raw(bool);
    impl Render for Raw {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let note = layer("note", Band::NOTICE, div());
            let menu = if self.0 {
                div().child(deferred(note))
            } else {
                div().child(note)
            };
            div().size_full().child(layer("menu", Band::MENU, menu))
        }
    }
    for (raw, open) in [(false, ["menu", "note"]), (true, ["note", "menu"])] {
        let mut view = ViewTest::open(cx, (320.0, 200.0), |_, _| Raw(raw));
        assert_eq!(stack(&mut view), open);
    }
}

/// It opens again, and what is open in it opens again in it.
#[gpui::test]
fn a_layer_follows_its_owner_to_another_band(cx: &mut TestAppContext) {
    let mut view = ViewTest::open(cx, (320.0, 200.0), |_, _| Rows::default());
    for band in [Band::MENU, Band::DIALOG, Band::NOTICE] {
        show(&mut view, &[&[("owner", band), LIST]]);
        assert_eq!(stack(&mut view), ["owner", "list"], "in {band:?}");
        let seen = pressed_and_painted(&mut view);
        assert_eq!(seen, (vec!["list"], vec!["owner", "list"]), "in {band:?}");
    }
}

/// The list is in a view that nothing else draws again.
#[gpui::test]
fn a_layer_in_a_cached_view_follows_its_owner_to_another_band(cx: &mut TestAppContext) {
    struct Outer(Entity<Rows>, Band, Log);
    impl Render for Outer {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let inner = AnyView::from(self.0.clone());
            let inner = inner.cached(StyleRefinement::default().absolute().size_full());
            let owner = cover("owner", &self.2, &Log::default()).child(inner);
            let owner = layer("owner", self.1, owner);
            div().size_full().relative().child(owner)
        }
    }
    let (pressed, painted) = (Log::default(), Log::default());
    let mut view = ViewTest::open(cx, (320.0, 200.0), |_, cx| {
        let rows = Rows {
            rows: vec![vec![LIST]],
            pressed: pressed.clone(),
            painted: painted.clone(),
        };
        Outer(cx.new(|_| rows), Band::NOTICE, pressed.clone())
    });
    for band in [Band::MENU, Band::DIALOG, Band::NOTICE] {
        view.update(|outer, _, cx| {
            outer.1 = band;
            cx.notify();
        });
        assert_eq!(stack(&mut view), ["owner", "list"], "in {band:?}");
        view.click("ground");
        assert_eq!(take(&pressed), ["list"], "in {band:?}");
    }
    view.assert_quiet();
}

/// A window with a dialog, or a popover, and in it a select whose list is long.
#[derive(Default)]
struct Page {
    dialog: bool,
    popover: bool,
    /// Another dialog, of the window's own.
    later: bool,
    /// A popover in the dialog.
    menu: bool,
    /// The message under the field.
    bubble: bool,
    chosen: String,
    log: Vec<&'static str>,
    anchor: AnchorHandle,
}

impl Page {
    /// Notes `what` in the log.
    fn notes(
        &self,
        what: &'static str,
        cx: &Context<Self>,
    ) -> impl Fn(&mut Window, &mut App) + use<> {
        let view = cx.weak_entity();
        move |_, cx| {
            let _ = view.update(cx, |page, _| page.log.push(what));
        }
    }

    fn field(&self, cx: &Context<Self>) -> Div {
        let view = cx.weak_entity();
        let options = (0..12).map(|at| (format!("{at}").into(), format!("Option {at}").into()));
        let choice = select("choice", options.collect(), self.chosen.clone());
        let choice = choice.on_change(move |value, _, cx| {
            let _ = view.update(cx, |page, cx| {
                page.chosen = value.to_string();
                cx.notify();
            });
        });
        let field = div().relative().w_full().child(choice);
        field.when(self.bubble, |el| el.child(validation_bubble("Choose one")))
    }
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let item = |id: &'static str, page: &Self| {
            let pressed = page.notes("item", cx);
            button(id)
                .label("Item")
                .on_click(move |_, window, cx| pressed(window, cx))
        };
        let page = div()
            .automation_id("page")
            .size_full()
            .child(anchor_probe(&self.anchor));
        page.when(self.dialog, |el| {
            let menu = self.menu.then(|| {
                popover("menu", &self.anchor)
                    .on_dismiss(self.notes("menu left", cx))
                    .child(item("menu-item", self))
            });
            let ask = dialog("ask", "Ask").on_dismiss(self.notes("dialog left", cx));
            el.child(ask.child(self.field(cx)).children(menu))
        })
        .when(self.popover, |el| {
            let form = popover("form", &self.anchor).on_dismiss(self.notes("form left", cx));
            el.child(form.child(self.field(cx)))
        })
        .when(self.later, |el| {
            el.child(dialog("later", "Later").child(item("later-item", self)))
        })
    }
}

fn page(cx: &mut TestAppContext) -> ViewTest<Page> {
    ViewTest::open(cx, (800.0, 600.0), |_, _| Page {
        chosen: "0".into(),
        ..Page::default()
    })
}

fn set(view: &mut ViewTest<Page>, change: impl FnOnce(&mut Page)) {
    view.update(|page, _, cx| {
        change(page);
        cx.notify();
    });
}

fn log(view: &mut ViewTest<Page>) -> Vec<&'static str> {
    view.update(|page, _, _| std::mem::take(&mut page.log))
}

#[gpui::test]
fn a_list_opened_in_a_dialog_is_above_it_and_below_a_later_dialog(cx: &mut TestAppContext) {
    let mut view = page(cx);
    set(&mut view, |page| page.dialog = true);
    view.click("choice");
    assert_eq!(stack(&mut view), ["ask", "choice::list"]);
    set(&mut view, |page| page.later = true);
    assert_eq!(stack(&mut view), ["ask", "choice::list", "later"]);
    // Both dialogs are in the middle of the window, and the list hangs over it.
    view.click("later-item");
    let pressed = log(&mut view);
    assert!(pressed.contains(&"item"), "the press reached {pressed:?}");
}

#[gpui::test]
fn a_popover_opened_in_a_dialog_is_above_it(cx: &mut TestAppContext) {
    let mut view = page(cx);
    set(&mut view, |page| (page.dialog, page.menu) = (true, true));
    assert_eq!(stack(&mut view), ["ask", "menu"]);
    // A press in the menu is not outside the dialog, and one in the dialog is outside the menu.
    view.click("menu-item");
    assert_eq!(log(&mut view), ["item"]);
    view.click("choice");
    assert_eq!(log(&mut view), ["menu left"]);
}

#[gpui::test]
fn a_bubble_shown_in_a_popover_is_above_it(cx: &mut TestAppContext) {
    let mut view = page(cx);
    // It belongs to the popover: a dialog that was there before is above it, though the message
    // has the dialog's own band and opens later.
    set(&mut view, |page| page.later = true);
    set(&mut view, |page| (page.popover, page.bubble) = (true, true));
    assert_eq!(stack(&mut view), ["form", "validation-bubble", "later"]);
}

/// Chooses an option of the open list that is past the edge of `owner`, the panel it is in.
fn choose_past_the_edge(view: &mut ViewTest<Page>, owner: &'static str) {
    let (window, panel) = (view.bounds("page"), view.bounds(owner));
    let past = (0..12).find(|option| {
        let at = view.bounds(&format!("choice-option-{option}")).center();
        window.contains(&at) && !panel.contains(&at)
    });
    let past = past.expect("the list reaches past the edge");
    view.click(&format!("choice-option-{past}"));
    let chosen = view.read(|page, _| page.chosen.clone());
    assert_eq!(chosen, past.to_string());
    assert_eq!(log(view), [""; 0], "{owner} was left");
    assert_eq!(stack(view), [owner], "only the list is closed");
}

#[gpui::test]
fn a_press_on_a_list_option_past_the_dialogs_edge_keeps_the_dialog(cx: &mut TestAppContext) {
    let mut view = page(cx);
    set(&mut view, |page| page.dialog = true);
    view.click("choice");
    choose_past_the_edge(&mut view, "ask");
}

#[gpui::test]
fn a_press_on_a_list_option_past_a_popovers_edge_keeps_the_popover(cx: &mut TestAppContext) {
    let mut view = page(cx);
    set(&mut view, |page| page.popover = true);
    view.click("choice");
    choose_past_the_edge(&mut view, "form");
}

#[gpui::test]
fn a_press_outside_every_layer_still_closes_the_dialog(cx: &mut TestAppContext) {
    let mut view = page(cx);
    set(&mut view, |page| {
        page.dialog = true;
        page.chosen = "5".into();
    });
    let press = |view: &mut ViewTest<Page>, at| {
        view.cx().simulate_click(at, Modifiers::default());
        view.settle();
    };
    view.click("choice");
    assert_eq!(stack(&mut view), ["ask", "choice::list"]);
    let corner = view.bounds("page").bottom_right() - point(px(10.0), px(10.0));
    press(&mut view, corner);
    assert_eq!(log(&mut view), ["dialog left"]);
    assert_eq!(stack(&mut view), ["ask"], "the list is closed");
    // In the dialog and outside its list: the list closes and the dialog stays. The list is as
    // wide as the field and may hide all of its height, so the place is beside them.
    view.click("choice");
    assert_eq!(stack(&mut view), ["ask", "choice::list"]);
    let (panel, field) = (view.bounds("ask"), view.bounds("choice"));
    let beside = point((panel.left() + field.left()) * 0.5, panel.center().y);
    for option in 0..12 {
        let option = format!("choice-option-{option}");
        assert!(!view.exists(&option) || !view.bounds(&option).contains(&beside));
    }
    press(&mut view, beside);
    assert_eq!(log(&mut view), [""; 0]);
    assert_eq!(stack(&mut view), ["ask"]);
    assert_eq!(view.read(|page, _| page.chosen.clone()), "5");
}

#[gpui::test]
fn closing_an_owner_closes_its_layers(cx: &mut TestAppContext) {
    let mut view = page(cx);
    set(&mut view, |page| (page.dialog, page.menu) = (true, true));
    assert_eq!(stack(&mut view), ["ask", "menu"]);
    set(&mut view, |page| page.dialog = false);
    assert_eq!(stack(&mut view), [""; 0]);
}

#[gpui::test]
fn an_open_dialog_at_rest_requests_no_frame(cx: &mut TestAppContext) {
    let mut view = page(cx);
    set(&mut view, |page| page.dialog = true);
    view.click("choice");
    assert_eq!(stack(&mut view), ["ask", "choice::list"]);
    view.assert_quiet();
}
