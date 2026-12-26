//! An area of the program that can show a view, and what every place of a view does: it draws the
//! view while it has it, and something else while it has not.
use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, SharedString, Style, StyleRefinement, Styled, Window, relative, size,
};

use super::{Place, View};

type Elsewhere = Box<dyn FnOnce(&Place, &mut Window, &mut App) -> AnyElement>;

/// A place for a view in an area of the program; build it with [`in_place()`].
pub struct InPlace {
    view: View,
    place: Place,
    elsewhere: Option<Elsewhere>,
    /// This place has the view in the frame that is being drawn.
    turn: Option<Turn>,
}

/// The place of `view` in `area`: the view while it is there, else what
/// [`elsewhere`](InPlace::elsewhere) gives, or nothing. It fills the element it is in, whichever it
/// shows, and takes no room by itself: in an element without a width or a height of its own nothing
/// of it is seen. A program that wants no room for a view that is elsewhere draws no place for it.
///
/// Each area has a name of its own. Of two places of one name that are drawn in a frame, the first
/// has the view. That fails in three cases:
///
/// - The first is in a cached part of the window that is not drawn again. Both show the view then,
///   and the framework knows of one of them only: a change of the content can miss the other, which
///   stays as it was and still hears the pointer.
/// - A program draws the content of something twice in a frame. A board does so with a widget that
///   is dragged: its hidden frame comes first and has the view, and the picture under the pointer
///   has not. Draw no place in what is hidden.
/// - A row of the framework's `list` asks to be scrolled to. The list prepares its rows twice in
///   that frame, and the place in the second ones shows what `elsewhere` gives, until the window is
///   drawn again.
pub fn in_place(view: &View, area: impl Into<SharedString>) -> InPlace {
    InPlace::new(view, Place::Area(area.into()))
}

impl InPlace {
    pub(super) fn new(view: &View, place: Place) -> Self {
        Self {
            view: view.clone(),
            place,
            elsewhere: None,
            turn: None,
        }
    }

    /// What the place shows while the view is elsewhere, given where that is.
    pub fn elsewhere<E: IntoElement>(
        mut self,
        shows: impl FnOnce(&Place, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.elsewhere = Some(Box::new(move |place, window, cx| {
            shows(place, window, cx).into_any_element()
        }));
        self
    }

    /// What this place shows in the frame that is being drawn.
    fn shown(&mut self, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
        let state = self.view.0.read(cx);
        let place = state.place();
        if place == self.place {
            self.turn = Turn::take(&state.taken);
        }
        if self.turn.is_none() {
            let elsewhere = self.elsewhere.take()?;
            return Some(elsewhere(&place, window, cx));
        }
        let view = self.view.0.clone();
        // What the framework repeats is not in the tree that it gives assistive technology.
        Some(if window.is_a11y_active() {
            view.into_any_element()
        } else {
            let fills = StyleRefinement::default().size_full();
            view.cached(fills).into_any_element()
        })
    }
}

/// That a place has the view, for as long as the elements of the frame live.
struct Turn(Rc<Cell<bool>>);

impl Turn {
    fn take(taken: &Rc<Cell<bool>>) -> Option<Self> {
        let free = !taken.replace(true);
        free.then(|| Self(taken.clone()))
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        self.0.set(false);
    }
}

impl Element for InPlace {
    type RequestLayoutState = ();
    /// What the place shows.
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
    ) -> (LayoutId, ()) {
        let style = Style {
            size: size(relative(1.0).into(), relative(1.0).into()),
            ..Style::default()
        };
        (window.request_layout(style, None, cx), ())
    }

    /// The place has its turn here and not when it is laid out: a list lays a row out only to
    /// measure it.
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let mut shown = self.shown(window, cx)?;
        shown.layout_as_root(bounds.size.into(), window, cx);
        shown.prepaint_at(bounds.origin, window, cx);
        Some(shown)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        shown: &mut Option<AnyElement>,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.view.settle(window, cx);
        if let Some(shown) = shown {
            shown.paint(window, cx);
        }
    }
}
