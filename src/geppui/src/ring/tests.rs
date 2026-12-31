//! The focus ring as it is painted: around every control of the library that has one, and with
//! nothing of it inside a control that would let it through.
use std::{cell::RefCell, panic::Location, rc::Rc};

use gpui::{
    App, AppContext, Bounds, Context, Div, Edges, Element, ElementId, Entity, Focusable,
    GlobalElementId, Hsla, InspectorElementId, InteractiveElement, IntoElement, KeyDownEvent,
    Keystroke, LayoutId, ParentElement, Pixels, Render, ScaledPixels, SharedString,
    StyleRefinement, Styled, TestAppContext, Window, div, hsla, linear_color_stop, linear_gradient,
    point, px,
};

use super::{Line, Ring, Shown, dress};
use crate::testing::ViewTest;
use crate::{
    AnchorHandle, Appearance, AutomationId, Checkbox, DialogButtonKind, Segment, Select, Switch,
    TextField, Theme, ThemeName, anchor_probe, button, checkbox, choices, dialog_button,
    disclosure, icon_button, input_frame, menu_item, one_of, popover, pressable, segmented, select,
    switch, text_action, titled,
};

/// A colour that nothing else has in these tests.
const RING: Hsla = Hsla {
    h: 0.83,
    s: 1.0,
    l: 0.5,
    a: 1.0,
};
/// The colour that a program gives to a ring.
const PAINT: Hsla = Hsla { h: 0.5, ..RING };
/// What the box of a test is filled with.
const GROUND: Hsla = Hsla {
    h: 0.33,
    s: 1.0,
    l: 0.5,
    a: 0.5,
};

/// The controls that have no ground of their own, with their corners.
const BARE: [(&str, f32); 12] = [
    ("secondary", 8.0),
    ("action", 6.0),
    ("icon", 8.0),
    ("cut", 0.0),
    ("choice", 4.0),
    ("more", 0.0),
    ("size", 0.0),
    ("second", 7.0),
    ("own", 5.0),
    ("waits", 8.0),
    ("told", 6.0),
    ("untold", 6.0),
];
/// Those that cover what is under them.
const COVERED: [&str; 7] = [
    "primary", "tool", "boxed", "switch", "check", "row", "field",
];

/// One of each control that shows the keyboard focus.
struct Controls {
    field: Entity<TextField>,
    disabled: bool,
}

impl Controls {
    fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            field: cx.new(|cx| TextField::new("field", cx)),
            disabled: false,
        }
    }
}

fn sizes(id: &'static str) -> Select {
    let small = (SharedString::from("s"), SharedString::from("Small"));
    select(id, vec![small], "s")
}

fn lamp() -> Switch {
    switch("switch", false).label("Lamp")
}

fn check() -> Checkbox {
    checkbox("check", true).label("Check")
}

/// One that a program draws itself, with a ring in the colour of the program.
fn painted(id: &'static str, window: &mut Window, cx: &mut App) -> impl IntoElement + use<> {
    let focus = crate::focus::handle(id, window, cx);
    let ring = Ring::of(&focus, px(2.0), window, cx).color(PAINT);
    ring.around(div().automation_id(id).track_focus(&focus).child(id))
}

/// An element that a program draws itself, with a tooltip or with none.
fn told(
    id: &'static str,
    text: Option<&'static str>,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let focus = crate::focus::handle(id, window, cx);
    let own = div().automation_id(id).track_focus(&focus).rounded(px(6.0));
    let ring = Ring::of(&focus, px(2.0), window, cx);
    titled(own.child(id), id, text.map(Into::into)).ring(ring)
}

impl Render for Controls {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let two = ["first", "second"].map(|id| Segment::new(id, id));
        let line = one_of("choice", "Every plugin", false).on_choose(|_, _, _| {});
        let waits = dialog_button("waits", "Allow", DialogButtonKind::Primary);
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(14.0))
            .p(px(20.0))
            .child(
                dialog_button("secondary", "Cancel", DialogButtonKind::Secondary)
                    .disabled(self.disabled),
            )
            .child(text_action("action", "Details").icon("information-circle"))
            .child(icon_button("icon", "x-mark").label("Close"))
            .child(button("cut").label("A long label").plain().max_width(40.0))
            .child(choices("who", "Who can see it?").child(line))
            .child(disclosure("more", "More", false))
            .child(div().w(px(120.0)).child(sizes("size").plain()))
            .child(segmented("two", two.to_vec()).selected(Some(0)))
            .child(pressable("own").rounded(px(5.0)).child("Own"))
            .child(waits.waits(true))
            .child(told("told", Some("More"), window, cx))
            .child(told("untold", None, window, cx))
            .child(painted("painted", window, cx))
            .child(dialog_button("primary", "Save", DialogButtonKind::Primary))
            .child(button("tool").label("Tool"))
            .child(div().w(px(120.0)).child(sizes("boxed")))
            .child(lamp())
            .child(check())
            .child(menu_item("row", "Rename"))
            .child(input_frame(&self.field))
    }
}

/// The controls in a window, with a ring of `color`.
fn open(cx: &mut TestAppContext, color: Hsla) -> ViewTest<Controls> {
    let mut view = ViewTest::open(cx, (500.0, 1200.0), Controls::new);
    view.update_appearance(|appearance| ringed_in(appearance, color));
    view
}

fn ringed_in(appearance: &mut Appearance, color: Hsla) {
    let theme = Theme {
        ring: color,
        ..Theme::light()
    };
    appearance.register_theme("ringed", theme);
    appearance.set_theme(ThemeName::custom("ringed"));
}

/// Puts the focus on the control `id` as the keyboard does.
fn come_to(view: &mut ViewTest<Controls>, id: &'static str) {
    view.update(|controls, window, cx| {
        let focus = match id {
            "field" => controls.field.focus_handle(cx),
            _ => crate::focus::handle(id, window, cx),
        };
        window.focus(&focus, cx);
    });
    view.press("f12");
    // The field keeps a handle of its own, not one of the window's.
    let focused = view.focused_control();
    assert_eq!(focused.as_deref(), Some(id).filter(|id| *id != "field"));
}

/// One box that is painted with the colour of the ring.
#[derive(Debug)]
struct Ink {
    /// Where it is, and the part of it that is seen.
    place: Bounds<ScaledPixels>,
    seen: Bounds<ScaledPixels>,
    /// It is filled, and not only its border.
    is_filled: bool,
    widths: Edges<ScaledPixels>,
    corner: f32,
}

impl Ink {
    /// What is inside its border.
    fn inside(&self) -> Bounds<ScaledPixels> {
        self.place.extend(self.widths.map(|width| -*width))
    }
}

/// Everything in the colour of the ring that the last frame painted, `color` as it is seen.
fn inked<V: Render>(view: &mut ViewTest<V>, color: Hsla) -> Vec<Ink> {
    view.update(|_, window, _| {
        let quads = window.painted_quads().into_iter();
        let quads = quads.filter(|own| own.border_color == color || own.background == color.into());
        let ink = quads.map(|own| Ink {
            place: own.bounds,
            seen: own.content_mask.bounds.intersect(&own.bounds),
            is_filled: own.background == color.into(),
            widths: own.border_widths,
            corner: own.corner_radii.top_left.as_f32(),
        });
        ink.collect()
    })
}

/// Where `control` ends on the pixels of a screen of `scale`, and where a line of `width` around it
/// ends: there the framework ends the shadow that a ring is elsewhere.
fn ends(control: Bounds<Pixels>, width: f32, scale: f32) -> [Bounds<ScaledPixels>; 2] {
    let shadow = control.dilate(px(width));
    // Half a pixel belongs to neither side: it goes to the one that is nearer to zero.
    let near = |at: ScaledPixels| ScaledPixels((at.0 - 0.5).ceil());
    [
        Bounds::from_corners(
            control.origin.scale(scale).map(near),
            control.bottom_right().scale(scale).map(near),
        ),
        Bounds::from_corners(
            shadow
                .origin
                .scale(scale)
                .map(|at| ScaledPixels(at.0.floor())),
            shadow
                .bottom_right()
                .scale(scale)
                .map(|at| ScaledPixels(at.0.ceil())),
        ),
    ]
}

/// Goes over each pixel in and around `control`, but for those that a round corner cuts, and says that
/// the line is there from its edge to that of `outer`, and nothing of it inside.
fn is_around(ink: &[Ink], [control, outer]: [Bounds<ScaledPixels>; 2], cut: f32) {
    let near = outer.dilate(ScaledPixels(3.0));
    let [across, down] = [near.size.width, near.size.height].map(|own| own.0 as i32);
    for (x, y) in (0..across).flat_map(|x| (0..down).map(move |y| (x, y))) {
        let step = |by: i32| ScaledPixels(by as f32 + 0.5);
        let at = near.origin + point(step(x), step(y));
        let from_side = (at.x - outer.left()).0.min((outer.right() - at.x).0);
        let from_top = (at.y - outer.top()).0.min((outer.bottom() - at.y).0);
        // The corners are compared by their radii.
        let is_corner = from_side < cut && from_top < cut;
        let is_line = outer.contains(&at) && !control.contains(&at);
        let is_inked = ink
            .iter()
            .any(|own| own.seen.contains(&at) && (own.is_filled || !own.inside().contains(&at)));
        if control.contains(&at) || !is_corner {
            assert_eq!(is_inked, is_line, "at {at:?} of {control:?}");
        }
    }
}

#[gpui::test]
fn a_control_without_a_ground_has_nothing_of_its_ring_inside(cx: &mut TestAppContext) {
    let mut view = open(cx, RING);
    for (id, corner) in BARE {
        come_to(&mut view, id);
        let scale = view.update(|_, window, _| window.scale_factor());
        let control = view.bounds(id);
        // What waits is dimmed, and its ring with it.
        let seen = if id == "waits" { 0.5 } else { 1.0 };
        let ink = inked(&mut view, RING.opacity(seen));
        assert!(!ink.is_empty(), "{id} shows no ring");
        is_around(&ink, ends(control, 2.0, scale), (corner + 2.0) * scale);
        // On its outside it has the corners of the control, as a ring always had. On its inside it has
        // them too, by a second one whose corners are wider by the line.
        let mut corners: Vec<_> = ink.iter().map(|own| own.corner / scale).collect();
        corners.sort_by(f32::total_cmp);
        corners.dedup();
        let own = match corner {
            0.0 => vec![0.0],
            // One that is not opaque is drawn once.
            _ if id == "waits" => vec![corner + 2.0],
            _ => vec![corner, corner + 2.0],
        };
        assert_eq!(corners, own, "{id}");
    }
}

#[gpui::test]
fn a_ring_takes_no_room_and_moves_nothing(cx: &mut TestAppContext) {
    let mut view = open(cx, RING);
    let ids: Vec<_> = BARE.iter().map(|(id, _)| *id).chain(COVERED).collect();
    let places = |view: &mut ViewTest<Controls>| -> Vec<_> {
        let each = ids.iter().map(|id| view.bounds(id));
        each.collect()
    };
    let before = places(&mut view);
    for id in ids.iter().copied() {
        come_to(&mut view, id);
        assert_eq!(places(&mut view), before, "{id}");
    }
}

#[gpui::test]
fn a_ring_is_there_only_while_the_keyboard_has_the_focus_there(cx: &mut TestAppContext) {
    let mut view = open(cx, RING);
    assert!(inked(&mut view, RING).is_empty(), "nothing has the focus");
    view.click("secondary");
    assert_eq!(view.focused_control().as_deref(), Some("secondary"));
    assert!(inked(&mut view, RING).is_empty(), "the pointer came");
    view.press("f12");
    assert!(!inked(&mut view, RING).is_empty(), "a key came");
    view.hover("primary");
    assert!(inked(&mut view, RING).is_empty(), "the pointer moved");
    view.press("f12");
    view.update(|controls, _, cx| {
        controls.disabled = true;
        cx.notify();
    });
    // It is dimmed then, and its ring would be too.
    for seen in [1.0, 0.5] {
        let shown = inked(&mut view, RING.opacity(seen));
        assert!(shown.is_empty(), "it is disabled where it had the focus");
    }
}

#[gpui::test]
fn a_ring_has_the_colour_that_the_program_gives_it(cx: &mut TestAppContext) {
    let mut view = open(cx, RING);
    assert!(inked(&mut view, PAINT).is_empty(), "nothing has the focus");
    come_to(&mut view, "painted");
    assert!(inked(&mut view, RING).is_empty());
    let scale = view.update(|_, window, _| window.scale_factor());
    let control = view.bounds("painted");
    is_around(&inked(&mut view, PAINT), ends(control, 2.0, scale), 0.0);
}

#[gpui::test]
fn a_ring_under_an_opaque_ground_stays_a_shadow(cx: &mut TestAppContext) {
    let mut view = open(cx, RING);
    for id in COVERED {
        come_to(&mut view, id);
        // A shadow is none of the boxes that a test sees.
        assert!(inked(&mut view, RING).is_empty(), "{id}");
    }
}

/// What a control of a look gets for a ring: the line, and the shadows that it has then.
fn dressed(mut control: Div) -> (Option<Line>, Option<Vec<gpui::BoxShadow>>) {
    let line = dress(&mut control, RING, px(2.0));
    (line, control.style().box_shadow.clone())
}

#[test]
fn the_ground_and_the_opacity_say_how_a_ring_is_drawn() {
    let shadow = || gpui::BoxShadow::new(px(0.0), px(0.0), RING).spread_radius(px(2.0));
    let solid = GROUND.alpha(1.0);
    let covered = [div().bg(solid), div().bg(solid).opacity(1.0)];
    for control in covered {
        let (line, shadows) = dressed(control);
        assert!(line.is_none());
        assert_eq!(shadows, Some(vec![shadow()]), "the look of always");
    }
    let stops = [0.0, 1.0].map(|at| linear_color_stop(solid, at));
    let open = [
        (div(), 1.0),
        (div().bg(GROUND), 1.0),
        (div().bg(linear_gradient(90.0, stops[0], stops[1])), 1.0),
        (div().bg(solid).opacity(0.5), 0.5),
    ];
    for (control, opacity) in open {
        let (line, shadows) = dressed(control.shadow(vec![shadow()]));
        let line = line.expect("a line");
        assert_eq!((line.color, line.width), (RING.opacity(opacity), px(2.0)));
        assert_eq!(shadows, Some(Vec::new()), "a ring stands for a shadow");
    }
}

/// A box that notes with how many shadows it is painted.
struct Notes {
    own: Div,
    shadows: Rc<RefCell<Vec<usize>>>,
}

impl Styled for Notes {
    fn style(&mut self) -> &mut StyleRefinement {
        self.own.style()
    }
}

impl Element for Notes {
    type RequestLayoutState = <Div as Element>::RequestLayoutState;
    type PrepaintState = <Div as Element>::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        Element::id(&self.own)
    }
    fn source_location(&self) -> Option<&'static Location<'static>> {
        self.own.source_location()
    }
    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.own.request_layout(id, inspector_id, window, cx)
    }
    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.own
            .prepaint(id, inspector_id, bounds, layout, window, cx)
    }
    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let shadows = self.own.style().box_shadow.as_ref().map_or(0, Vec::len);
        self.shadows.borrow_mut().push(shadows);
        self.own
            .paint(id, inspector_id, bounds, layout, prepaint, window, cx);
    }
}

/// A control with this ground that opens a menu, whose first line takes the focus as it is drawn.
struct Opens {
    ground: Hsla,
    is_open: bool,
    anchor: AnchorHandle,
    shadows: Rc<RefCell<Vec<usize>>>,
}

impl Render for Opens {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focus = crate::focus::handle("opens", window, cx);
        let opens = cx.listener(|own, _: &KeyDownEvent, _, cx| {
            own.is_open = true;
            cx.notify();
        });
        let shadow = |by: f32| gpui::BoxShadow::new(px(0.0), px(by), GROUND);
        let own = div().size(px(40.0)).bg(self.ground);
        let own = Notes {
            // Two shadows, where a ring is one.
            own: own.shadow(vec![shadow(1.0), shadow(2.0)]),
            shadows: self.shadows.clone(),
        };
        let menu = popover("menu", &self.anchor).menu(vec!["first".into()]);
        let menu = menu.child(menu_item("first", "Rename"));
        div()
            .size_full()
            .track_focus(&focus)
            .on_key_down(opens)
            .child(anchor_probe(&self.anchor))
            .child(Ring::of(&focus, px(2.0), window, cx).around(own))
            .children(self.is_open.then_some(menu))
    }
}

/// What was asked for while it had the focus is not painted once it has none, in that frame already.
#[gpui::test]
fn a_ring_goes_in_the_frame_that_takes_the_focus(cx: &mut TestAppContext) {
    // Around one of them the ring is a line, and of the other it is the only shadow.
    for (ground, of_a_ring) in [(GROUND, 0), (GROUND.alpha(1.0), 1)] {
        let mut view = ViewTest::open(cx, (300.0, 300.0), |_, _| Opens {
            ground,
            is_open: false,
            anchor: AnchorHandle::default(),
            shadows: Rc::default(),
        });
        view.update_appearance(|appearance| ringed_in(appearance, RING));
        let shadows = view.read(|own, _| own.shadows.clone());
        view.update(|_, window, cx| {
            let focus = crate::focus::handle("opens", window, cx);
            window.focus(&focus, cx);
        });
        view.press("tab");
        view.update(|own, _, cx| {
            own.is_open = false;
            cx.notify();
        });
        view.update(|_, window, cx| {
            let focus = crate::focus::handle("opens", window, cx);
            window.focus(&focus, cx);
        });
        assert_eq!(inked(&mut view, RING).is_empty(), of_a_ring == 1);
        assert_eq!(shadows.borrow().last(), Some(&of_a_ring));
        shadows.borrow_mut().clear();
        // The one frame that the window draws after the key.
        view.cx().update(|window, cx| {
            window.dispatch_keystroke(Keystroke::parse("enter").expect("a key"), cx);
        });
        let ink = view.cx().update(|window, _| {
            let quads = window.painted_quads().into_iter();
            quads.filter(|own| own.border_color == RING).count()
        });
        assert_eq!(ink, 0);
        assert_eq!(shadows.borrow().first(), Some(&2), "its own come back");
        assert_eq!(view.focused_control().as_deref(), Some("first"));
    }
}

/// A box at a place between two pixels, with a ring of this colour.
struct Between(Hsla);

impl Render for Between {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focus = crate::focus::handle("box", window, cx);
        window.focus(&focus, cx);
        let own = div()
            .automation_id("box")
            .absolute()
            .left(px(10.3))
            .top(px(7.7))
            .w(px(40.4))
            .h(px(20.2))
            .rounded(px(6.0))
            .bg(GROUND);
        let ring = Shown {
            color: self.0,
            width: px(2.2),
            focus,
        };
        div().size_full().child(Ring(Some(ring)).around(own))
    }
}

fn between(cx: &mut TestAppContext, color: Hsla) -> ViewTest<Between> {
    ViewTest::open(cx, (100.0, 60.0), |_, _| Between(color))
}

#[gpui::test]
fn a_line_begins_where_the_box_ends_at_any_scale(cx: &mut TestAppContext) {
    let mut view = between(cx, RING);
    for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 2.25] {
        view.cx().simulate_scale_factor_change(scale);
        view.settle();
        let ink = inked(&mut view, RING);
        let own = view.update(|_, window, _| {
            let mut quads = window.painted_quads().into_iter();
            let own = quads.find(|own| own.background == GROUND.into());
            own.expect("the box").bounds
        });
        assert!(!ink.is_empty());
        let ends = ends(view.bounds("box"), 2.2, scale);
        for line in ink {
            assert_eq!([line.inside(), line.place], ends, "at {scale}");
            assert_eq!(line.inside(), own, "at {scale}");
        }
    }
}

#[gpui::test]
fn a_colour_that_is_not_opaque_is_drawn_once(cx: &mut TestAppContext) {
    let faint = hsla(0.83, 1.0, 0.5, 0.5);
    for (color, lines) in [(RING, vec![6.0, 8.2]), (faint, vec![8.2])] {
        let mut view = between(cx, color);
        view.cx().simulate_scale_factor_change(1.0);
        view.settle();
        let ink = inked(&mut view, color);
        let mut corners: Vec<_> = ink.iter().map(|own| own.corner).collect();
        corners.sort_by(f32::total_cmp);
        corners.dedup();
        assert_eq!(corners, lines, "{color:?}");
    }
}

/// The colour of the ring goes around a control in one way. The editor has colours of its own, which
/// begin as those of the theme.
#[test]
fn only_this_module_draws_with_the_colour_of_the_ring() {
    let mut folders = vec![std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
    let mut found = Vec::new();
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if path.is_dir() {
                folders.push(path);
            } else if name.ends_with(".rs") && !name.starts_with("tests") {
                let text = std::fs::read_to_string(&path).unwrap();
                let uses = text.replace("self.ring", "").replace(".ring(", "");
                if uses.contains(".ring") {
                    found.push(name);
                }
            }
        }
    }
    found.sort();
    assert_eq!(found, ["ring.rs", "style.rs"]);
}
