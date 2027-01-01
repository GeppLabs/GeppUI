//! The element that lays out and paints the parts of a flow: it builds them at prepaint, when it
//! knows its place, and takes the wheel.
use std::collections::BTreeMap;
use std::rc::Rc;

use gpui::{
    AnyElement, App, AvailableSpace, Bounds, ContentMask, DispatchPhase, Element, ElementId,
    EntityId, GlobalElementId, Hitbox, HitboxBehavior, InspectorElementId, InteractiveElement,
    IntoElement, LayoutId, ParentElement, Pixels, ScrollEvent, Style, Styled, Window, div, point,
    px, relative, size,
};

use super::fill::{Column, fill, go_past};
use super::follow::{End, to_the_end};
use super::groups::{self, Groups, Placed, within};
use super::marks::Gap;
use super::{FlowPart, FlowParts, FlowState, GroupKey, PartKey, TabWay};
use crate::scroll::into_view::nearest;
use crate::{focus, metrics};

/// The parts of a flow, and the marks that stand for those that are not built.
pub(super) struct FlowBody {
    pub state: FlowState,
    pub parts: Rc<dyn FlowParts>,
    /// The part that is built also out of view.
    pub held: Option<usize>,
    /// How much is built past each edge of the view, CSS pixels.
    pub overscan: f64,
    /// The room that the bar has in this frame, when the flow gives it some only as it needs it.
    pub bar: Option<Pixels>,
    /// The flow stays at its end.
    pub end: Option<End>,
    pub view: EntityId,
}

/// What prepaint hands to paint: what the frame has, in the order of the parts, and the hitbox.
pub(super) struct Laid {
    each: Vec<Placed>,
    hitbox: Hitbox,
    /// The control that goes to the end, over the others.
    to_end: Option<AnyElement>,
}

/// The parts that a frame has built so far.
struct Building<'a> {
    state: &'a FlowState,
    parts: &'a dyn FlowParts,
    width: Pixels,
    /// By index, with those that the host left for later.
    built: BTreeMap<usize, Built>,
    groups: Groups,
    window: &'a mut Window,
    cx: &'a mut App,
}

struct Built {
    key: PartKey,
    /// What it is in, from the outermost in.
    groups: Vec<GroupKey>,
    /// None when it was left for later.
    element: Option<AnyElement>,
}

impl Building<'_> {
    /// Asks the host for part `index`, and gives its height in CSS pixels, or none when it is left
    /// for later.
    fn ask(&mut self, index: usize, in_view: bool) -> Option<f64> {
        let (window, cx) = (&mut *self.window, &mut *self.cx);
        let key = self.parts.key(index);
        let part = FlowPart {
            index,
            key,
            in_view,
        };
        let groups = self.parts.groups(index);
        let ids = self.groups.ids(self.parts, (&groups, key), window, cx);
        let width = AvailableSpace::Definite(self.width);
        let mut laid = None;
        within(&ids, window, &mut |window| {
            laid = self.parts.render(&part, window, cx).map(|content| {
                let mut element = div().w_full().child(content).into_any_element();
                let room = size(width, AvailableSpace::MinContent);
                let height = element.layout_as_root(room, window, cx).height;
                (element, height)
            });
        });
        let element = laid.map(|(element, height)| {
            let mut own = self.state.0.borrow_mut();
            let height = own.css(height);
            own.measure(index, key, height as f32);
            element
        });
        let is_there = element.is_some();
        let built = Built {
            key,
            groups,
            element,
        };
        self.built.insert(index, built);
        is_there.then(|| self.height(index))
    }

    fn height(&self, index: usize) -> f64 {
        self.state.0.borrow().heights.height(index)
    }

    /// The parts from `from` on up to `end` that are not there, when Tab would stop in one.
    fn gap(&self, from: usize, end: usize) -> Option<Gap> {
        if from >= end {
            return None;
        }
        self.parts.stop(from..end, TabWay::Forward)?;
        let part = |index| (self.parts.key(index), index);
        Some(Gap {
            first: part(from),
            last: part(end - 1),
        })
    }
}

impl Column for Building<'_> {
    fn build(&mut self, index: usize) -> f64 {
        let height = self.ask(index, true);
        height.unwrap_or_else(|| self.height(index))
    }
    fn build_past(&mut self, index: usize) -> Option<f64> {
        // The one that is held may be there already.
        if let Some(built) = self.built.get(&index) {
            return built.element.is_some().then(|| self.height(index));
        }
        self.ask(index, false)
    }
    fn below(&self, from: usize) -> Option<usize> {
        self.state.0.borrow().heights.next_high(from)
    }
    fn above(&self, end: usize) -> Option<usize> {
        self.state.0.borrow().heights.last_high(end)
    }
}

impl Element for FlowBody {
    type RequestLayoutState = ();
    type PrepaintState = Laid;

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
        _: &mut App,
    ) -> (LayoutId, ()) {
        // All of its place; where that has no height of its own, as much as the parts take.
        let style = Style {
            size: size(relative(1.0).into(), relative(1.0).into()),
            ..Style::default()
        };
        let (state, parts) = (self.state.clone(), self.parts.clone());
        let layout = window.request_measured_layout(style, move |known, room, window, cx| {
            let width = known.width.or(match room.width {
                AvailableSpace::Definite(width) => Some(width),
                AvailableSpace::MinContent | AvailableSpace::MaxContent => None,
            });
            // Asked how wide it would like to be, it takes what there is.
            let Some(width) = width else {
                return size(px(0.0), known.height.unwrap_or_default());
            };
            let height = known.height.unwrap_or_else(|| {
                let scale = metrics(window, cx).px(1.0);
                let css = f32::from(width) / f32::from(scale).max(f32::EPSILON);
                scale * state.0.borrow_mut().height_at(parts.as_ref(), css) as f32
            });
            size(width, height)
        });
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Laid {
        focus::look(window, cx);
        let around = self.state.0.borrow().follow.around();
        if let Some(around) = around {
            window.set_focus_handle(&around, cx);
        }
        // What was asked before the parts was not asked inside the flow.
        let before = window.take_autoscroll();
        let mask = Some(ContentMask { bounds });
        let each = window.with_content_mask(mask, |window| self.place(bounds, window, cx));
        let asked = window.take_autoscroll();
        let asked = asked.map(|asked| self.show(asked, bounds, window));
        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        let end = self.end.as_ref().filter(|_| !each.is_empty());
        let end = end.filter(|end| {
            end.goes_on.is_some() || !self.state.0.borrow_mut().sees_the_end(end.news)
        });
        let to_end = end.map(|end| to_the_end(end, &self.state, bounds, window, cx));
        if let Some(asked) = asked.or(before) {
            window.request_autoscroll(asked);
        }
        Laid {
            each,
            hitbox,
            to_end,
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        laid: &mut Laid,
        window: &mut Window,
        cx: &mut App,
    ) {
        // Registered before the parts paint, so what scrolls in one of them has the wheel first.
        self.listen(&laid.hitbox, window);
        if self.end.is_some() {
            self.state.hear_presses(&laid.hitbox, window);
        }
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            groups::paint(&mut laid.each, window, cx);
            if let Some(to_end) = &mut laid.to_end {
                to_end.paint(window, cx);
            }
        });
    }
}

/// `top`, CSS pixels from that of a view at `view`, moved to the next whole pixel of the screen.
fn on_a_pixel(top: f64, (view, scale): (Pixels, f32), window: &Window) -> f64 {
    let there = window.pixel_snap(view + px(top as f32 * scale));
    f64::from(f32::from(there - view) / scale)
}

impl FlowBody {
    /// Builds what is in view of the flow at `bounds`, with the rest that it is to build, puts each
    /// in its place and gives them in the order of the parts, with the marks between them.
    fn place(&self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) -> Vec<Placed> {
        let scale = f32::from(metrics(window, cx).px(1.0)).max(f32::EPSILON);
        let parts = self.parts.as_ref();
        if bounds.size.width <= px(0.0) || bounds.size.height <= px(0.0) {
            // Nobody sees it, and what it showed is there when it has its place again.
            self.state.0.borrow_mut().marks.begin();
            return Vec::new();
        }
        // The frame has the parts that there are now, whatever the host does while it draws them.
        let (view, laid_out_for, count, start) = {
            let mut own = self.state.0.borrow_mut();
            (own.bounds, own.scale) = (bounds, scale);
            let view = own.css(bounds.size.height);
            let start = own.begin(parts, f32::from(bounds.size.width) / scale, view);
            (view, own.heights.total(), own.heights.count(), start)
        };
        let mut building = Building {
            state: &self.state,
            parts,
            width: bounds.size.width,
            built: BTreeMap::new(),
            groups: Groups::default(),
            window: &mut *window,
            cx: &mut *cx,
        };
        let filled = start.map(|start| {
            let mut filled = fill(&mut building, view, start);
            if let Some(held) = self.held.filter(|held| *held < count)
                && !building.built.contains_key(&held)
            {
                building.ask(held, false);
            }
            if filled.whole {
                go_past(&mut building, &mut filled, view, self.overscan);
            }
            filled
        });
        let mut waits = false;
        let (placed, top, whole) = match filled {
            Some(filled) => {
                let there = building.built.range(filled.parts);
                let placed = there.map(|(index, built)| {
                    waits |= built.element.is_none();
                    (built.key, *index)
                });
                (placed.collect(), filled.top, filled.whole)
            }
            None => (Vec::new(), 0.0, true),
        };
        self.state.0.borrow_mut().end(placed, top);
        let each = self.with_marks(&mut building, count, (bounds.top(), scale));
        let mut each = building.groups.gather(each, 0, scale);
        self.ask_for_another(bounds, laid_out_for, (whole, waits), window);
        groups::prepaint(&mut each, (bounds, 0.0, scale), window, cx);
        each
    }

    /// The parts that were built, in their order, with two marks wherever some are left out in which
    /// Tab would stop. `view` is where the top of the view is, and the scale.
    ///
    /// A part begins where the one before it ends, and on a whole pixel of the screen where that one is
    /// left out. One without a height, which is not built, is as if it were not there. One that was built
    /// is as high as whole pixels, so two that touch have one edge. By itself each would go to the pixel
    /// next to it, and a scroll of half a pixel would part some of them. What is left out is as high as the
    /// program says, which may be no whole pixels.
    fn with_marks(
        &self,
        building: &mut Building<'_>,
        count: usize,
        view: (Pixels, f32),
    ) -> Vec<Placed> {
        let built = std::mem::take(&mut building.built);
        let own = &mut *self.state.0.borrow_mut();
        own.marks.begin();
        let mut each: Vec<Placed> = Vec::with_capacity(built.len() + 2);
        let (mut next, mut end) = (0, None);
        let there = built.into_iter().filter_map(|(index, built)| {
            let element = built.element?;
            Some((index, Some((built.key, built.groups, element))))
        });
        for (index, part) in there.chain([(count, None)]) {
            let touches = index == next || own.heights.next_high(next) == Some(index);
            let top = end.filter(|_| touches).unwrap_or_else(|| {
                on_a_pixel(own.heights.top(index) - own.scroll, view, building.window)
            });
            if let Some(gap) = building.gap(next, index) {
                // What the parts at both of its sides are in, it is in too.
                let sides = each.last().zip(part.as_ref());
                let both = sides.map_or_else(Vec::new, |(before, (_, after, _))| {
                    let both = std::iter::zip(&before.groups, after);
                    both.take_while(|(a, b)| a == b).map(|(a, _)| *a).collect()
                });
                for mark in own.marks.stand_for(gap, building.cx) {
                    each.push(Placed {
                        key: None,
                        groups: both.clone(),
                        top,
                        height: 0.0,
                        element: div().track_focus(&mark).into_any_element(),
                    });
                }
            }
            each.extend(part.map(|(key, groups, element)| {
                let height = own.heights.height(index);
                end = Some(top + height);
                Placed {
                    key: Some(key),
                    groups,
                    top,
                    height,
                    element,
                }
            }));
            next = index + 1;
        }
        each
    }

    /// Asks for another frame when this one shows that its layout was not the last: its place was as
    /// high as parts that turned out to be higher or lower, the bar is to have its room or to give it
    /// back, or the frame had built as many parts as it may (it is not `whole`) and learned from that
    /// where the next one goes on. A part in view that was left for later (`waits`) asks for none by
    /// itself.
    fn ask_for_another(
        &self,
        bounds: Bounds<Pixels>,
        laid_out_for: f64,
        (whole, waits): (bool, bool),
        window: &Window,
    ) {
        let mut own = self.state.0.borrow_mut();
        let (place, total) = (own.css(bounds.size.height), own.heights.total());
        let pixel = 1.0 / f64::from(own.scale);
        let went_by_them = (place - laid_out_for).abs() < pixel;
        let has_room_left = place + pixel < laid_out_for && total + pixel < place;
        let follows = went_by_them && (total - laid_out_for).abs() >= pixel;
        let goes_on = !whole && own.has_learned;
        // Whether the parts have room is known once their place is as high as they are, and once the
        // frames that go on by themselves are through.
        let bar = self.bar.filter(|_| !follows && !goes_on);
        let another_bar = bar.is_some_and(|bar| {
            let place = bounds.size + size(bar, px(0.0));
            own.settle_bar(place, went_by_them, waits)
        });
        if follows || has_room_left || another_bar || goes_on {
            window.request_animation_frame();
        }
    }

    /// Scrolls so that `asked` is seen in `bounds`, the flow's own, and gives the place where it is
    /// seen then. What is in the frame has its place by now, so the next one shows it.
    fn show(
        &self,
        asked: Bounds<Pixels>,
        bounds: Bounds<Pixels>,
        window: &Window,
    ) -> Bounds<Pixels> {
        let by = nearest(
            (asked.top(), asked.bottom()),
            (bounds.top(), bounds.bottom()),
        );
        let was = self.state.0.borrow().scroll;
        if self.state.scroll_by(-by) {
            window.request_animation_frame();
        }
        let mut own = self.state.0.borrow_mut();
        own.follow.leave();
        let moved = px((was - own.scroll) as f32 * own.scale);
        Bounds::new(asked.origin + point(px(0.0), moved), asked.size).intersect(&bounds)
    }

    /// The wheel scrolls; one that moves nothing goes on to what is around the flow.
    fn listen(&self, hitbox: &Hitbox, window: &mut Window) {
        let line = window.line_height();
        let (state, wheel, view) = (self.state.clone(), hitbox.clone(), self.view);
        window.on_mouse_event(move |e: &ScrollEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble || !wheel.should_handle_scroll(window) {
                return;
            }
            if state.scroll_by(-e.delta.pixel_delta(line).y) {
                cx.stop_propagation();
                cx.notify(view);
            }
        });
    }
}
