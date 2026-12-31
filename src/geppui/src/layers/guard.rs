//! Who has the guard band of a window ([`super::Band::GUARD`]), one at a time, and the ground of a
//! window, which assistive technology does not find meanwhile.
use std::cell::{Cell, RefCell};
use std::panic::Location;
use std::rc::Rc;

use gpui::{
    AnyElement, AnyWeakEntity, App, Bounds, Context, Element, ElementId, Entity, GlobalElementId,
    InspectorElementId, IntoElement, KeyDownEvent, KeyUpEvent, LayoutId, Pixels, Role,
    SharedString, Window, accesskit::Node,
};

use crate::per_window::{installed, per_window};

/// What the holder of the band does with a key that goes up, wherever the focus is.
type GoesUp = Rc<dyn Fn(&KeyUpEvent, &mut App)>;

/// The guard band of one window.
#[derive(Default)]
pub(super) struct Guard {
    /// The state of what is drawn there. It is gone in the frame that no longer has it.
    holder: Option<AnyWeakEntity>,
    goes_up: Option<GoesUp>,
    /// The key that is being heard is one that is held down.
    repeats: bool,
    /// It goes on, to the system or to the framework's own prompt.
    passes: bool,
}

impl Guard {
    fn is_held(&self) -> bool {
        self.holder
            .as_ref()
            .is_some_and(AnyWeakEntity::is_upgradable)
    }

    /// Whether the key that is being heard ends at the ground.
    fn ends_key(&self) -> bool {
        self.is_held() && !self.passes
    }
}

type Shared = Rc<RefCell<Guard>>;

fn guard_of(window: &Window, cx: &mut App) -> Shared {
    let mut windows = per_window::<Shared>(cx).borrow_mut();
    let own = windows.entry(window.window_handle().window_id());
    own.or_default().clone()
}

/// Gives the guard band of `window` to what has the state `own`, while no other has it. It is asked
/// in each frame, before the layer is drawn, and has the band until its state goes.
///
/// What was drawn before the band was taken is drawn once more, and so is the window when the band
/// is free again: what waits for it comes then. While it has the band `goes_up` hears each key that
/// goes up, where the window has a [`ground`].
pub(crate) fn claim<T: 'static>(
    own: &Entity<T>,
    goes_up: fn(&mut T, &KeyUpEvent, &mut Context<T>),
    window: &mut Window,
    cx: &mut App,
) -> bool {
    let guard = guard_of(window, cx);
    let mut guard = guard.borrow_mut();
    if guard.is_held() {
        let holder = guard.holder.as_ref().map(AnyWeakEntity::entity_id);
        return holder == Some(own.entity_id());
    }
    let holder = own.downgrade();
    guard.holder = Some(holder.clone().into());
    guard.goes_up = Some(Rc::new(move |event, cx| {
        let _ = holder.update(cx, |own, cx| goes_up(own, event, cx));
    }));
    (guard.repeats, guard.passes) = (false, false);
    window.on_next_frame(|window, _| window.refresh());
    let left = |_: &mut T, window: &mut Window, _: &mut App| window.refresh();
    window.observe_release(own, cx, left).detach();
    true
}

/// Notes whether the key that is being heard is one that is held down.
pub(crate) fn set_repeats(repeats: bool, window: &Window, cx: &mut App) {
    guard_of(window, cx).borrow_mut().repeats = repeats;
}

/// While something has the guard band of `window`: whether the key that is being heard is one that
/// is held down.
pub(crate) fn repeats(window: &Window, cx: &App) -> Option<bool> {
    known(window, cx, |guard| guard.is_held().then_some(guard.repeats)).flatten()
}

/// What `reads` finds in the guard of `window`, if anything ever asked for that.
fn known<T>(window: &Window, cx: &App, reads: impl FnOnce(&Guard) -> T) -> Option<T> {
    let windows = installed::<Shared>(cx)?.borrow();
    let guard = windows.get(&window.window_handle().window_id())?.borrow();
    Some(reads(&guard))
}

/// Notes whether the key that is being heard goes on, past what has the guard band.
pub(crate) fn set_passes(passes: bool, window: &Window, cx: &mut App) {
    guard_of(window, cx).borrow_mut().passes = passes;
}

/// Whether the key that is being heard ends at what has the guard band of `window`, which nothing
/// outside of it hears then.
pub(crate) fn ends_key(window: &Window, cx: &App) -> bool {
    known(window, cx, Guard::ends_key).unwrap_or(false)
}

/// The ground hears each key before all that is in it, and ends it there while something has the
/// guard band: what is behind hears none, wherever the focus is.
fn hears_first(window: &mut Window) {
    window.on_key_event(|_: &KeyDownEvent, phase, window, cx| {
        // The framework still asks one listener of a key that was taken before any of them: the
        // first on the way to the focus, which is this one. A key that is only bound to what did
        // nothing with it comes here too.
        if phase.capture() && ends_key(window, cx) {
            cx.stop_propagation();
        }
    });
    window.on_key_event(|event: &KeyUpEvent, phase, window, cx| {
        let guard = guard_of(window, cx);
        let is_held = phase.capture() && guard.borrow().is_held();
        let goes_up = guard.borrow().goes_up.clone().filter(|_| is_held);
        if let Some(goes_up) = goes_up {
            goes_up(event, cx);
            if !window.has_active_prompt() {
                cx.stop_propagation();
            }
        }
    });
}

/// `child`, the whole content of a window, as the ground that its layers are over. It is laid out as
/// if the ground were not there. A program puts it around the root of each window that asks a
/// [`crate::question`](mod@crate::question): while one shows, assistive technology does not find
/// what is in the ground, nor hears what it announces, and no listener in it hears a key, but for
/// one that goes on to the system.
///
/// Without a ground the question still stands over all, and has the pointer and the keyboard. Then
/// a listener on the way to it hears a key before it does, and one behind hears those that come in
/// the frame in which the focus was taken from the question.
#[must_use = "it is the root of the window"]
pub fn ground(child: impl IntoElement) -> impl Element {
    let mut ground = Veil::new("layers-ground", child);
    ground.is_ground = true;
    ground
}

/// An element that assistive technology does not find while it is behind the guard. It has a name
/// in the tree of elements, and is no element of the accessibility tree at any other time.
pub(super) struct Veil {
    id: SharedString,
    child: AnyElement,
    /// Whether it is not of the guard: a layer says so once it is placed.
    pub(super) outside: Rc<Cell<bool>>,
    /// It is the ground of the window, and hears the keys first.
    is_ground: bool,
    guard: Option<Shared>,
}

impl Veil {
    pub(super) fn new(id: impl Into<SharedString>, child: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            child: child.into_any_element(),
            outside: Rc::new(Cell::new(true)),
            is_ground: false,
            guard: None,
        }
    }

    fn hides(&self) -> bool {
        let guard = self.guard.as_ref().filter(|_| self.outside.get());
        guard.is_some_and(|guard| guard.borrow().is_held())
    }
}

impl Element for Veil {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone().into())
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn a11y_role(&self) -> Option<Role> {
        self.hides().then_some(Role::Group)
    }

    fn write_a11y_info(&self, node: &mut Node) {
        node.set_hidden();
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        self.guard = Some(guard_of(window, cx));
        (self.child.request_layout(window, cx), ())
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
        self.child.prepaint(window, cx);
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
        if self.is_ground {
            hears_first(window);
        }
        self.child.paint(window, cx);
    }
}
