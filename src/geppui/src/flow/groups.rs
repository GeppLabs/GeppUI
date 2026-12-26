//! What a frame of a flow has in its places: parts, marks, and the groups that parts are in
//! ([`FlowParts::groups`]).
//!
//! A group is an element of the host's around those of its parts that were built, one inside another
//! as the groups are. It is there for who does not see the screen: the framework gives assistive
//! technology what is laid out inside an element as what is in it.
use std::collections::BTreeMap;

use gpui::{
    AnyElement, App, AvailableSpace, Bounds, Div, Element, ElementId, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, ParentElement, Pixels, Stateful, Style, Styled,
    Window, point, px, relative, size,
};

use super::{FlowParts, GroupKey, PartKey};

/// Something of a frame in its place. Lengths are CSS pixels from the top of the view.
pub(super) struct Placed {
    /// The key of a part, which was laid out as it was built; none for a mark or a group.
    pub key: Option<PartKey>,
    /// The groups that it is in, from the outermost in.
    pub groups: Vec<GroupKey>,
    pub top: f64,
    pub height: f64,
    pub element: AnyElement,
}

/// The groups of the parts that a frame built, by their numbers.
#[derive(Default)]
pub(super) struct Groups(BTreeMap<GroupKey, Group>);

struct Group {
    id: ElementId,
    /// None once its parts are in it.
    element: Option<Stateful<Div>>,
}

impl Groups {
    /// The ids that the elements of the part `key` are in, from the flow's in.
    pub fn ids(
        &mut self,
        parts: &dyn FlowParts,
        (groups, key): (&[GroupKey], PartKey),
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<ElementId> {
        let of = |group: &GroupKey| {
            let group = self.0.entry(*group).or_insert_with(|| {
                let element = parts.group(*group, window, cx);
                let id = element.id();
                Group {
                    id: id.unwrap_or(ElementId::Integer(*group)),
                    element: Some(element),
                }
            });
            group.id.clone()
        };
        let mut ids: Vec<_> = groups.iter().map(of).collect();
        ids.push(ElementId::Integer(key));
        ids
    }

    /// `placed`, in the order of the parts, with those that are in one group in its element: from
    /// the `depth`th of the groups that each is in.
    pub fn gather(&mut self, placed: Vec<Placed>, depth: usize, scale: f32) -> Vec<Placed> {
        let mut all = Vec::with_capacity(placed.len());
        let mut left = placed.into_iter().peekable();
        while let Some(first) = left.next() {
            let own = first.groups.get(depth).copied();
            let element = own.and_then(|own| self.0.get_mut(&own)?.element.take());
            let Some(element) = element else {
                all.push(first);
                continue;
            };
            let (top, mut inside) = (first.top, vec![first]);
            while let Some(next) = left.next_if(|next| next.groups.get(depth).copied() == own) {
                inside.push(next);
            }
            let height = inside
                .last()
                .map_or(0.0, |last| last.top + last.height - top);
            let placed = self.gather(inside, depth + 1, scale);
            let inside = Inside { placed, top, scale };
            let element = element.w_full().h(px(height as f32 * scale)).child(inside);
            all.push(Placed {
                key: None,
                groups: Vec::new(),
                top,
                height,
                element: element.into_any_element(),
            });
        }
        all
    }
}

/// Runs `f` where `ids` are around the ids of its elements.
pub(super) fn within(ids: &[ElementId], window: &mut Window, f: &mut dyn FnMut(&mut Window)) {
    match ids.split_first() {
        Some((first, rest)) => {
            window.with_element_namespace(first.clone(), |window| within(rest, window, f));
        }
        None => f(window),
    }
}

/// Puts each of `placed` in its place, where `top` is at that of `bounds`.
pub(super) fn prepaint(
    placed: &mut [Placed],
    (bounds, top, scale): (Bounds<Pixels>, f64, f32),
    window: &mut Window,
    cx: &mut App,
) {
    for own in placed {
        let origin = bounds.origin + point(px(0.0), px((own.top - top) as f32 * scale));
        let laid = own.key.is_some();
        in_part(own.key, window, |window| {
            if !laid {
                let width = AvailableSpace::Definite(bounds.size.width);
                let room = size(width, AvailableSpace::MinContent);
                own.element.layout_as_root(room, window, cx);
            }
            own.element.prepaint_at(origin, window, cx);
        });
    }
}

/// Paints them. Tab goes through a frame in the order that it is painted.
pub(super) fn paint(placed: &mut [Placed], window: &mut Window, cx: &mut App) {
    for own in placed {
        in_part(own.key, window, |window| own.element.paint(window, cx));
    }
}

/// Runs `f` where the elements of the part `key` have their ids, in those of the groups around, so
/// that one id in two parts names two elements, and a part that leaves takes nothing from the
/// others.
fn in_part<R>(key: Option<PartKey>, window: &mut Window, f: impl FnOnce(&mut Window) -> R) -> R {
    match key {
        Some(key) => window.with_element_namespace(ElementId::Integer(key), f),
        None => f(window),
    }
}

/// What is in a group.
struct Inside {
    placed: Vec<Placed>,
    /// Where the top of the group is, CSS pixels from the top of the view.
    top: f64,
    scale: f32,
}

impl Element for Inside {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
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
        (window.request_layout(style, [], cx), ())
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
        prepaint(&mut self.placed, (bounds, self.top, self.scale), window, cx);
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
        paint(&mut self.placed, window, cx);
    }
}
