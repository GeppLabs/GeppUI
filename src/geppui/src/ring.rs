//! The keyboard focus ring of a control: a line of one colour right outside its box, which takes no
//! room, moves nothing and leaves what is in the control as it is.
//!
//! A control that draws itself asks for its [`Ring`] at each frame and puts it on last:
//!
//! ```text
//! let ring = Ring::of(&focus, m.px(2.0), window, cx);
//! ring.around(control.rounded(m.px(8.0)).child("Save"))
//! ```
//!
//! The ring follows the look that the control has by then. An opaque ground covers what is under it, so
//! there the ring is a shadow without blur. Through a control without one, or with one that is not
//! opaque, that shadow would be seen as a fill behind the words, so there the ring is a line with
//! nothing inside. Both have the same place, width and corners.
use std::panic::Location;

use gpui::{
    A11ySubtreeBuilder, AbsoluteLength, App, BorderStyle, Bounds, BoxShadow, Corners, Edges,
    Element, ElementId, Fill, FocusHandle, GlobalElementId, Hsla, InspectorElementId, LayoutId,
    Pixels, Role, Style, Styled, Window, accesskit::Node, point, prelude::Refineable, px, quad,
    transparent_black,
};

#[cfg(test)]
mod tests;

/// The focus ring of one control at this frame, or none; ask for it with [`Ring::of`].
#[must_use = "it is seen once it goes around the control"]
#[derive(Clone, Debug, Default)]
pub struct Ring(Option<Shown>);

/// What a ring looks like, and whose it is.
#[derive(Clone, Debug)]
struct Shown {
    color: Hsla,
    width: Pixels,
    focus: FocusHandle,
}

impl Ring {
    /// The ring of the control that `focus` is the handle of, `width` wide in the theme's colour: there
    /// is one while that control has the focus and the last input came from the keyboard. One that
    /// loses the focus to something that is drawn after it, as to a menu that opens, has none in that
    /// frame already.
    pub fn of(focus: &FocusHandle, width: Pixels, window: &Window, cx: &App) -> Self {
        Self::whatever_came(focus, width, window, cx).enabled(window.last_input_was_keyboard())
    }

    /// The same, whatever the last input was: for the frame around something that shows by itself that
    /// it has the focus, as a text field does by its caret.
    pub fn whatever_came(focus: &FocusHandle, width: Pixels, window: &Window, cx: &App) -> Self {
        let shown = focus.is_focused(window).then(|| Shown {
            color: crate::theme(cx).ring,
            width,
            focus: focus.clone(),
        });
        Self(shown)
    }

    /// None for a control that takes no input now: it can have the focus from before.
    pub fn enabled(self, enabled: bool) -> Self {
        if enabled { self } else { Self::default() }
    }

    /// The same in `color`, for a control on a ground of which the theme's colour does not stand out.
    pub fn color(mut self, color: Hsla) -> Self {
        if let Some(own) = &mut self.0 {
            own.color = color;
        }
        self
    }

    /// Whether there is one.
    #[cfg(test)]
    pub(crate) fn is_on(&self) -> bool {
        self.0.is_some()
    }

    /// Puts the ring around `control`, whose look must be whole: its ground, corners and opacity say
    /// how the ring is drawn. It stands in the place of any shadow that the control has.
    pub fn around<E: Element + Styled>(self, mut control: E) -> impl Element + use<E> {
        let ring = self.0.map(|own| {
            let before = control.style().box_shadow.clone();
            Worn {
                line: dress(&mut control, own.color, own.width),
                focus: own.focus,
                before,
            }
        });
        Ringed { control, ring }
    }
}

/// Gives `control` the shadow of a ring, or says which line goes around it instead.
fn dress(control: &mut impl Styled, color: Hsla, width: Pixels) -> Option<Line> {
    let mut look = Style::default();
    look.refine(control.style());
    let covers = is_opaque(&look);
    let shadow = BoxShadow::new(px(0.0), px(0.0), color).spread_radius(width);
    control.style().box_shadow = Some(if covers { vec![shadow] } else { Vec::new() });
    (!covers).then(|| Line {
        color: color.opacity(look.opacity.unwrap_or(1.0)),
        width,
        corners: look.corner_radii,
    })
}

/// Whether nothing is seen through a box of this look.
fn is_opaque(look: &Style) -> bool {
    let ground = look.background.as_ref().and_then(Fill::color);
    let solid = ground.and_then(|ground| ground.as_solid());
    solid.is_some_and(|color| color.is_opaque())
        && look.opacity.is_none_or(|opacity| opacity >= 1.0)
}

/// A ring with nothing inside.
struct Line {
    color: Hsla,
    width: Pixels,
    /// Those of the control.
    corners: Corners<AbsoluteLength>,
}

impl Line {
    /// Draws the line around a box at `bounds`.
    fn paint(&self, bounds: Bounds<Pixels>, window: &mut Window) {
        let corners = self.corners.to_pixels(window.rem_size());
        let corners = corners.clamp_radii_for_quad_size(bounds.size);
        let (outer, widths) = outside(bounds, self.width, window);
        let mut line = |corners: Corners<Pixels>| {
            let nothing = transparent_black();
            let solid = BorderStyle::Solid;
            window.paint_quad(quad(outer, corners, nothing, widths, self.color, solid));
        };
        // With corners that are wider by the line, those on its inside are the control's own.
        let around = corners.map(|own| {
            if *own > px(0.0) {
                *own + self.width
            } else {
                *own
            }
        });
        line(around);
        // On its outside a ring has the control's own corners too, so this fills what is between. Over
        // the same line a colour that is not opaque would be seen twice.
        if around != corners && self.color.is_opaque() {
            line(corners);
        }
    }
}

/// Where a line around `bounds` ends, and its width at each side, on the pixels of the screen: it
/// begins where the framework ends the box, and ends where it would end a shadow that is wider than
/// the box by `width`.
fn outside(
    bounds: Bounds<Pixels>,
    width: Pixels,
    window: &Window,
) -> (Bounds<Pixels>, Edges<Pixels>) {
    let scale = window.scale_factor();
    let before = |at: Pixels| px((f32::from(at) * scale).floor() / scale);
    let after = |at: Pixels| px((f32::from(at) * scale).ceil() / scale);
    let shadow = bounds.dilate(width);
    let outer = Bounds::from_corners(
        point(before(shadow.left()), before(shadow.top())),
        point(after(shadow.right()), after(shadow.bottom())),
    );
    let widths = Edges {
        top: window.pixel_snap(bounds.top()) - outer.top(),
        right: outer.right() - window.pixel_snap(bounds.right()),
        bottom: outer.bottom() - window.pixel_snap(bounds.bottom()),
        left: window.pixel_snap(bounds.left()) - outer.left(),
    };
    (outer, widths)
}

/// `control` with its line, which is not one of its children: a control that hides what goes over its
/// edge does not hide its ring. All else is the control's own: each method of [`Element`] is handed on,
/// also those the trait gives a body, so one that the trait gains belongs here too. Only `into_any` is
/// not, since the tree must hold this wrapper.
struct Ringed<E> {
    control: E,
    ring: Option<Worn>,
}

/// The ring that a control has on.
struct Worn {
    /// None where it is the shadow of the control.
    line: Option<Line>,
    focus: FocusHandle,
    /// The shadow in whose place it stands.
    before: Option<Vec<BoxShadow>>,
}

impl<E: Element + Styled> Element for Ringed<E> {
    type RequestLayoutState = E::RequestLayoutState;
    type PrepaintState = E::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        self.control.id()
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        self.control.source_location()
    }

    fn a11y_role(&self) -> Option<Role> {
        self.control.a11y_role()
    }

    fn write_a11y_info(&self, node: &mut Node) {
        self.control.write_a11y_info(node);
    }

    fn a11y_synthetic_children(
        &mut self,
        prepaint: &mut Self::PrepaintState,
        builder: &mut A11ySubtreeBuilder,
    ) {
        self.control.a11y_synthetic_children(prepaint, builder);
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.control.request_layout(id, inspector_id, window, cx)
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
        self.control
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
        if let Some(ring) = &mut self.ring {
            if !ring.focus.is_focused(window) {
                self.control.style().box_shadow = ring.before.take();
            } else if let Some(line) = &ring.line {
                // Before the control, as its shadow would be.
                line.paint(bounds, window);
            }
        }
        self.control
            .paint(id, inspector_id, bounds, layout, prepaint, window, cx);
    }
}
