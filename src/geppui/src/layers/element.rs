//! The elements of a layer: the layer, and the panel in it.
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, DispatchPhase, Element, ElementId, FocusHandle, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, MouseDownEvent, Pixels, SharedString, Window,
};

use super::guard::Veil;
use super::{Band, Handler, Says, Stack, look, stack_of};

/// An element above the rest of its window; build it with [`layer`].
pub struct Layer {
    id: SharedString,
    band: Band,
    /// The child, until it is handed over to be drawn after the rest of the window.
    child: Option<AnyElement>,
    /// Whether the layer is not of the guard ([`Veil::outside`]).
    outside: Rc<Cell<bool>>,
    says: Says,
}

/// `child` drawn above the rest of its window, at the height of `band`, and there also for the
/// pointer. The child is laid out where the layer stands, as if the layer were not there: an
/// absolute child of full size covers the element that the layer is in.
///
/// A layer that stands in another one belongs to it, whatever its own band: it is above that one
/// and above all that is open in the same layer of the window, and below the window's next layer. A
/// press in its [`panel`] is not outside the other's. A list or a cached view between the two
/// changes nothing. The framework's own `deferred` does: a layer in it belongs to none.
///
/// `id` names the layer in the window's stack. It is no automation id. Two layers of one id in one
/// element share a place there. With two bands they take it from each other at every frame, and the
/// window never rests: give each an id of its own.
pub fn layer(id: impl Into<SharedString>, band: Band, child: impl IntoElement) -> Layer {
    let id = id.into();
    let child = Veil::new(id.clone(), child);
    Layer {
        id,
        band,
        outside: child.outside.clone(),
        child: Some(child.into_any_element()),
        says: Says::default(),
    }
}

impl Layer {
    /// What [`escape`](super::escape) runs while no layer above this one hears Escape. One with a
    /// handler does, and an exclusive one also without.
    pub fn on_escape(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.says.escape = Some(Rc::new(handler));
        self
    }

    /// While the layer is open, the keyboard stays in it and in the layers opened in it:
    /// [`focus_next`](super::focus_next) and [`focus_previous`](super::focus_previous) go round its
    /// controls, wherever the focus was, and [`escape`](super::escape) reaches no layer behind it.
    /// `panel` is the handle that the element around those controls tracks; it takes the focus
    /// when none of them can.
    ///
    /// The pointer is not kept: what the layer draws over the window does that, as the backdrop of
    /// a dialog.
    pub fn exclusive(mut self, panel: &FocusHandle) -> Self {
        self.says.exclusive = Some(panel.clone());
        self
    }
}

/// An open layer's place in the stack. The layer's element keeps it from frame to frame, also in a
/// cached view that is not drawn again, and it goes with the first frame that has no such element.
struct Place {
    stack: Rc<RefCell<Stack>>,
    key: u64,
}

impl Place {
    fn open(stack: &Rc<RefCell<Stack>>, id: SharedString, band: Band, owner: Option<u64>) -> Self {
        let key = stack.borrow_mut().open(id, band, owner);
        Self {
            stack: stack.clone(),
            key,
        }
    }

    fn is(&self, band: Band, owner: Option<u64>) -> bool {
        self.stack.borrow().is_at(self.key, band, owner)
    }

    /// The layer is drawn, and says `says`.
    fn drawn(&self, says: Says) {
        let before = self.stack.borrow_mut().drawn(self.key, says);
        drop(before);
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let said = self.stack.borrow_mut().close(self.key);
        drop(said);
    }
}

impl Element for Layer {
    type RequestLayoutState = LayoutId;
    /// What is drawn in the layer's own place, when the framework has no round left for it.
    type PrepaintState = Option<AnyElement>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, LayoutId) {
        let child = self.child.as_mut();
        let child = child.expect("an element is laid out once, before it is prepainted");
        let layout = child.request_layout(window, cx);
        (layout, layout)
    }

    /// The layer opens here and not when it is laid out: a list lays a row out only to measure it.
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        layout: &mut LayoutId,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let child = self.child.take()?;
        let stack = stack_of(window, cx);
        let owner = stack.borrow().inside();
        let (name, band, says) = (self.id.clone(), self.band, std::mem::take(&mut self.says));
        let key = window.with_global_id(name.clone().into(), |global, window| {
            window.with_element_state(global, |before: Option<Place>, window| {
                let moves = before.as_ref().is_some_and(|place| !place.is(band, owner));
                if moves {
                    // What stands in the layer in a cached view still belongs to the place that
                    // goes. Drawn again, every view is.
                    window.on_next_frame(|window, _| window.refresh());
                }
                let place = before
                    .filter(|_| !moves)
                    .unwrap_or_else(|| Place::open(&stack, name, band, owner));
                place.drawn(says);
                (place.key, place)
            })
        });
        self.outside.set(!stack.borrow().is_guarded(key));
        let turn = Turn {
            child: Some(child),
            layout: *layout,
            stack,
            key,
        };
        let too_deep = turn.stack.borrow().too_deep(key);
        if !too_deep {
            turn.later(window, cx);
            return None;
        }
        let mut here = turn.laid_out(window, cx);
        here.prepaint(window, cx);
        Some(here)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut LayoutId,
        here: &mut Option<AnyElement>,
        window: &mut Window,
        cx: &mut App,
    ) {
        // The framework paints the child after the rest of the window.
        if let Some(here) = here {
            here.paint(window, cx);
        }
    }
}

/// What a layer draws, in the framework's round that is its own.
struct Turn {
    /// The child, unless a later round has it.
    child: Option<AnyElement>,
    /// Where the child was laid out, with the element that the layer stands in.
    layout: LayoutId,
    stack: Rc<RefCell<Stack>>,
    key: u64,
}

impl Turn {
    /// The element, ready to be prepainted: its child is laid out already.
    fn laid_out(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let mut turn = self.into_any_element();
        turn.request_layout(window, cx);
        turn
    }

    /// Hands the layer over to the framework's next round.
    fn later(self, window: &mut Window, cx: &mut App) {
        let priority = self.stack.borrow().priority(self.key);
        let turn = self.laid_out(window, cx);
        window.defer_draw(turn, window.element_offset(), priority, None);
    }
}

impl Element for Turn {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: &mut Window,
        _: &mut App,
    ) -> (LayoutId, ()) {
        (self.layout, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(mut child) = self.child.take() else {
            return;
        };
        let waits = self.stack.borrow_mut().waits(self.key);
        if waits {
            let turn = Self {
                child: Some(child),
                layout: self.layout,
                stack: self.stack.clone(),
                key: self.key,
            };
            turn.later(window, cx);
            return;
        }
        let around = self.stack.borrow_mut().enter(Some(self.key));
        child.prepaint(window, cx);
        self.stack.borrow_mut().enter(around);
        self.child = Some(child);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(child) = &mut self.child else {
            return;
        };
        child.paint(window, cx);
        if self.stack.borrow().crossed() {
            // Drawn again, every view is, and the layer that came too early waits.
            window.on_next_frame(|window, _| window.refresh());
        }
    }
}

/// The part of a layer that a press can be outside of; build it with [`panel`].
pub struct Panel {
    child: AnyElement,
    outside: Option<Handler>,
    /// The layer that the panel is in, once it is placed.
    layer: Option<(Rc<RefCell<Stack>>, u64)>,
}

/// A panel's place in its layer. The panel's element keeps it as [`Layer`]'s keeps the layer's own,
/// so a panel in a cached view stays, and one that is not drawn again leaves its layer without.
struct Held {
    stack: Rc<RefCell<Stack>>,
    layer: u64,
    key: u64,
}

impl Held {
    fn new(stack: &Rc<RefCell<Stack>>, layer: u64) -> Self {
        let key = stack.borrow_mut().key();
        Self {
            stack: stack.clone(),
            layer,
            key,
        }
    }

    fn drawn(&self, at: Bounds<Pixels>) {
        self.stack.borrow_mut().set_panel(self.layer, self.key, at);
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        self.stack.borrow_mut().drop_panel(self.layer, self.key);
    }
}

/// `child` as the panel of the layer it is in, which may draw more than its panel: a backdrop, or
/// the box that places it. The child is laid out as if the panel were not there. A layer has one
/// panel; of two, the one drawn last is its.
pub fn panel(child: impl IntoElement) -> Panel {
    Panel {
        child: child.into_any_element(),
        outside: None,
        layer: None,
    }
}

impl Panel {
    /// What a press outside does. A press in the panel of a layer that opened in this one is not
    /// outside: the option of a list that reaches past the edge of the dialog it is in. While a
    /// [`crate::question`](mod@crate::question) shows, no press is outside a layer behind it.
    pub fn on_press_outside(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.outside = Some(Rc::new(handler));
        self
    }
}

impl Element for Panel {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let stack = stack_of(window, cx);
        let layer = stack.borrow().inside();
        if let Some(layer) = layer {
            // The panels of two layers can stand in one element, so the id has the layer's key.
            window.with_global_id(("layer-panel", layer).into(), |global, window| {
                window.with_element_state(global, |held: Option<Held>, _| {
                    let held = held.unwrap_or_else(|| Held::new(&stack, layer));
                    held.drawn(bounds);
                    ((), held)
                })
            });
        }
        self.child.prepaint(window, cx);
        self.layer = layer.map(|key| (stack, key));
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(outside) = self.outside.take() {
            let layer = self.layer.take();
            window.on_mouse_event(move |press: &MouseDownEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture || window.has_active_prompt() {
                    return;
                }
                let own = layer.as_ref().map(|(_, key)| *key);
                if look(window, cx, |stack| stack.is_behind_guard(own)) == Some(true) {
                    return;
                }
                let at = press.position;
                let within = layer.as_ref();
                let within = within.is_some_and(|(stack, key)| stack.borrow().holds(*key, at));
                if !within && !bounds.contains(&at) {
                    outside(window, cx);
                }
            });
        }
        self.child.paint(window, cx);
    }
}
