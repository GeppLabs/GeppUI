//! The element that lays out and paints the shown rows: it picks them at prepaint from the
//! scroll position and the row index, builds them through the provider in one call, and
//! takes the wheel and the pointer.
use gpui::{
    AnyElement, App, AvailableSpace, Bounds, ContentMask, DispatchPhase, Element, ElementId,
    GlobalElementId, Hitbox, HitboxBehavior, InspectorElementId, IntoElement, LayoutId,
    MouseButton, MouseDownEvent, ParentElement, Pixels, Role, ScrollEvent, SharedString, Style,
    Styled, Window, div, point, prelude::FluentBuilder, px, relative, size,
};

use super::keys::{Move, Shared};
use super::state::Pending;
use super::{Input, OVERSCAN, RowHeights, RowState, ScrollTo};
use crate::scroll::into_view::nearest;
use crate::{Accessible, AutomationId, focus, metrics};

/// The shown rows of a list.
pub(crate) struct ListBody {
    pub list: SharedString,
    pub shared: Shared,
    pub row_role: Role,
    pub activate_on_click: bool,
    pub input: Input,
    /// The cursor's row stays in view when the viewport shrinks
    /// ([`super::List::keep_cursor_in_view`]).
    pub keep_cursor: bool,
    /// It is as high as its rows, as far as there is room ([`super::List::fits_rows`]).
    pub fits: bool,
}

/// The rows of a frame.
struct Picked {
    /// The first one in view.
    first: usize,
    /// The one that stays in place while those above it are measured.
    still: usize,
    /// Those to lay out.
    states: Vec<RowState>,
    /// The scroll to one of them that what is around the list hears of.
    asked: Option<Pending>,
}

/// What prepaint hands to paint: the rows laid out, and the hitbox.
pub(crate) struct Laid {
    rows: Vec<AnyElement>,
    hitbox: Hitbox,
}

impl Element for ListBody {
    /// The row that holds the view, when the rows' changes were taken for the layout already.
    type RequestLayoutState = Option<usize>;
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
        cx: &mut App,
    ) -> (LayoutId, Option<usize>) {
        let mut style = Style {
            flex_grow: 1.0,
            flex_shrink: 1.0,
            ..Style::default()
        };
        style.flex_basis = relative(0.0).into();
        style.min_size.width = px(0.0).into();
        style.size.height = relative(1.0).into();
        let mut held = None;
        if self.fits {
            let mut state = self.shared.state.0.borrow_mut();
            held = state.sync(self.shared.rows.as_ref());
            let rows = state.heights.total() as f32;
            style.size.height = metrics(window, cx).px(rows).into();
            style.max_size.height = relative(1.0).into();
        }
        (window.request_layout(style, [], cx), held)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        held: &mut Option<usize>,
        window: &mut Window,
        cx: &mut App,
    ) -> Laid {
        let m = metrics(window, cx);
        let scale = f32::from(m.px(1.0)).max(f32::EPSILON);
        let rows = self.shared.rows.clone();
        // What was asked before the rows was not asked inside the list.
        let before = window.take_autoscroll();
        let arrived = focus::arrived(&self.shared.focus, window, cx);
        let picked = self.pick(bounds, scale, *held, window);
        let Picked {
            first,
            still,
            states,
            asked,
        } = picked;
        let mode = self.shared.state.0.borrow().mode;
        let contents = if states.is_empty() {
            Vec::new()
        } else {
            rows.render(&states, window, cx)
        };
        let total = rows.count();
        let width = AvailableSpace::Definite(bounds.size.width);
        let mut laid = Vec::with_capacity(states.len());
        let mut changed = false;
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            // Every row's height, then every row's place: a measured row may move those above it.
            for (row, content) in states.iter().zip(contents) {
                let mut element = self.row(row, total, content, mode, m).into_any_element();
                let height = match mode {
                    RowHeights::Measured(_) => AvailableSpace::MinContent,
                    _ => {
                        let s = self.shared.state.0.borrow();
                        AvailableSpace::Definite(px(s.heights.height(row.index) as f32 * scale))
                    }
                };
                let measured = element.layout_as_root(size(width, height), window, cx);
                if let RowHeights::Measured(estimate) = mode {
                    let mut s = self.shared.state.0.borrow_mut();
                    let css = f32::from(measured.height) / scale;
                    let delta = s.measure(row.index, row.key, css, estimate);
                    changed |= delta != 0.0;
                    if row.index < still {
                        s.scroll += delta;
                    }
                }
                laid.push(element);
            }
            for (row, element) in states.iter().zip(&mut laid) {
                let top = {
                    let s = self.shared.state.0.borrow();
                    s.heights.top(row.index) - s.scroll
                };
                let origin = point(bounds.origin.x, bounds.origin.y + px(top as f32 * scale));
                element.prepaint_at(origin, window, cx);
            }
        });
        let top = states.iter().find(|row| row.index == first);
        self.shared.state.0.borrow_mut().anchor = top.map(|row| (row.key, first));
        if changed {
            // Measured rows moved the ones after them: lay them out again at the next frame.
            window.request_animation_frame();
        }
        let asks = self.ask_around(bounds, asked, arrived, changed, window);
        if let Some(asks) = asks.or(before) {
            window.request_autoscroll(asks);
        }
        Laid {
            rows: laid,
            hitbox: window.insert_hitbox(bounds, HitboxBehavior::Normal),
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Option<usize>,
        laid: &mut Laid,
        window: &mut Window,
        cx: &mut App,
    ) {
        // Registered before the rows paint, so a control inside a row sees the pointer first.
        if self.input != Input::None {
            self.listen(bounds, &laid.hitbox, window);
        }
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            for row in &mut laid.rows {
                row.paint(window, cx);
            }
        });
    }
}

impl ListBody {
    /// Takes the rows' changes and the viewport `bounds` into the list's state and picks the
    /// rows of this frame. `held` is the row that holds the view when the changes were taken
    /// before.
    fn pick(
        &self,
        bounds: Bounds<Pixels>,
        scale: f32,
        held: Option<usize>,
        window: &Window,
    ) -> Picked {
        let rows = &self.shared.rows;
        let focused = self.shared.focus.is_focused(window);
        let mut s = self.shared.state.0.borrow_mut();
        let held = s.sync(rows.as_ref()).or(held);
        s.bounds = bounds;
        s.scale = scale;
        let before = s.viewport;
        s.viewport = f64::from(f32::from(bounds.size.height) / scale);
        let hidden = self.hidden(bounds, scale, window);
        let hidden_before = std::mem::replace(&mut s.hidden, hidden);
        if self.keep_cursor && s.viewport < before {
            s.keep_cursor(before, hidden_before);
        }
        let count = s.heights.count();
        let asked = s.pending.filter(|scroll| scroll.index < count);
        let asked = asked.filter(|scroll| !scroll.by_press);
        let placed = s.settle_scroll();
        let (top, bottom) = (s.scroll + hidden.0, s.scroll + s.viewport - hidden.1);
        let outside = self.fits && top >= bottom;
        let (first, end) = match s.heights.at(top) {
            // Nothing of the list is seen.
            Some(first) if outside => (first, first),
            Some(first) => {
                let last = s.heights.at((bottom - 0.01).max(top)).unwrap_or(first);
                (first, last + 1)
            }
            None => (0, 0),
        };
        // The one a scroll placed, or the one that held the view through a change.
        let still = placed
            .or(held)
            .filter(|row| (first..=end).contains(row))
            .unwrap_or(first);
        let rendered = if outside {
            first..first
        } else {
            first.saturating_sub(OVERSCAN)..(end + OVERSCAN).min(count)
        };
        let cursor = s.cursor.map(|(_, i)| i);
        let states: Vec<RowState> = rendered
            .clone()
            .map(|index| {
                let key = rows.key(index);
                RowState {
                    index,
                    key,
                    selected: s.selected.contains(&key),
                    cursor: cursor == Some(index),
                    focused,
                }
            })
            .collect();
        s.visible = first..end;
        s.rendered = rendered;
        s.drawn.clear();
        s.drawn.extend(states.iter().map(|row| row.key));
        Picked {
            first,
            still,
            states,
            asked,
        }
    }

    /// What the list asks of what scrolls around it, once its rows have their places: to show the
    /// control in a row that asks for it, for which the list scrolls first, or the row that a
    /// scroll went to (`asked`), or the list when the keyboard comes to it (`arrived`). A list with
    /// room for all its rows shows its cursor's row for that. While rows are still being measured
    /// (`changed`) a row in such a list may yet move, so it is asked for again, and so is one that
    /// was not built yet, whose neighbours are measured once it comes into view.
    fn ask_around(
        &self,
        bounds: Bounds<Pixels>,
        asked: Option<Pending>,
        arrived: bool,
        changed: bool,
        window: &mut Window,
    ) -> Option<Bounds<Pixels>> {
        let inside = window.take_autoscroll();
        if self.input == Input::None {
            return inside;
        }
        let mut s = self.shared.state.0.borrow_mut();
        let scale = f64::from(s.scale.max(f32::EPSILON));
        if let Some(inside) = inside {
            let by = nearest(
                (inside.top(), inside.bottom()),
                (bounds.top(), bounds.bottom()),
            );
            let was = s.scroll;
            s.scroll = (was - f64::from(f32::from(by)) / scale).clamp(0.0, s.max_scroll());
            if s.scroll != was {
                window.request_animation_frame();
            }
            let moved = px(((was - s.scroll) * scale) as f32);
            let shown = Bounds::new(inside.origin + point(px(0.0), moved), inside.size);
            return Some(shown.intersect(&bounds));
        }
        let scrolls = s.max_scroll() > 0.0;
        let cursor = s.cursor.filter(|(_, index)| *index < s.heights.count());
        let cursor = cursor.filter(|_| arrived && self.fits && !scrolls);
        let asked = asked.or(cursor.map(|(key, index)| Pending::nearest(index, key)));
        let Some(asked) = asked else {
            return arrived.then_some(bounds);
        };
        let Pending { index, to, .. } = asked;
        let unbuilt = matches!(s.mode, RowHeights::Measured(_)) && !s.rendered.contains(&index);
        let unbuilt = unbuilt && !asked.again;
        if self.fits && (changed || unbuilt) {
            let again = unbuilt || asked.again;
            let key = Some(self.shared.rows.key(index));
            s.pending.get_or_insert(Pending {
                key,
                again,
                ..asked
            });
        }
        let top = bounds.top() + px(((s.heights.top(index) - s.scroll) * scale) as f32);
        let height = px((s.heights.height(index) * scale) as f32);
        let row =
            |top, height| Bounds::new(point(bounds.left(), top), size(bounds.size.width, height));
        if scrolls {
            return Some(row(top, height).intersect(&bounds));
        }
        // Around a list that does not scroll, a row is at the top or in the middle when as much as
        // is seen at a time is asked for, from the row on or around it.
        let seen = window.content_mask().bounds.size.height.max(height);
        Some(match to {
            ScrollTo::Nearest => row(top, height),
            ScrollTo::Top => row(top, seen),
            ScrollTo::Center => row(top - (seen - height) / 2.0, seen),
        })
    }

    /// How much of the viewport `bounds` nobody can see, at its top and at its bottom, in CSS
    /// pixels: what a list that is as high as its rows has outside of what it scrolls in.
    fn hidden(&self, bounds: Bounds<Pixels>, scale: f32, window: &Window) -> (f64, f64) {
        if !self.fits {
            return (0.0, 0.0);
        }
        let mask = window.content_mask().bounds;
        let hidden = |length: Pixels| f64::from(f32::from(length.max(px(0.0))) / scale);
        (
            hidden(mask.top() - bounds.top()),
            hidden(bounds.bottom() - mask.bottom()),
        )
    }

    /// The row's element around the provider's content: its id from its key, its role, name,
    /// description, selected state and place, and its height unless it is measured.
    fn row(
        &self,
        row: &RowState,
        total: usize,
        content: AnyElement,
        mode: RowHeights,
        m: crate::Metrics,
    ) -> impl IntoElement {
        let rows = &self.shared.rows;
        let a11y = rows.accessibility(row.index);
        let (position, size_of_set) = a11y.position.unwrap_or((row.index + 1, total));
        let height = match mode {
            RowHeights::Measured(_) => None,
            _ => Some(self.shared.state.0.borrow().heights.height(row.index) as f32),
        };
        div()
            .automation_id(SharedString::from(format!("{}-row-{}", self.list, row.key)))
            .accessible(self.row_role, rows.name(row.index))
            .when_some(rows.description(row.index), |el, description| {
                el.accessible_description(description)
            })
            .when(row.selected, |el| el.accessible_selected(true))
            // The focus is the list's own, not that of something around it.
            .when(row.cursor && row.focused, |el| {
                el.accessible_active_descendant()
            })
            .when_some(a11y.expanded, |el, expanded| {
                el.accessible_expanded(expanded)
            })
            .when_some(a11y.level, |el, level| el.accessible_level(level))
            .accessible_position(position, size_of_set)
            .w_full()
            // A row of a fixed height clips what its content would show past it.
            .when_some(height, |el, h| el.h(m.px(h)).overflow_hidden())
            .child(content)
    }

    /// The wheel scrolls; a press selects the row under the pointer (with Ctrl or Shift as
    /// the keys do), a double click whose two presses are on it (or a click, when asked) activates
    /// it, and the list takes the focus. When the rows changed since the last frame (a host change not drawn yet),
    /// the press acts on the row that frame drew under the pointer, found again by its key,
    /// and on none when that row went. A press on a row the cursor skips only takes the
    /// focus, and one that a control in the row took, with the focus or because it is turned off, is
    /// that control's alone. An inert list takes the wheel alone.
    fn listen(&self, bounds: Bounds<Pixels>, hitbox: &Hitbox, window: &mut Window) {
        let line = window.line_height();
        let (shared, wheel) = (self.shared.clone(), hitbox.clone());
        window.on_mouse_event(move |e: &ScrollEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble || !wheel.should_handle_scroll(window) {
                return;
            }
            let delta = f32::from(e.delta.pixel_delta(line).y);
            let moved = {
                let mut s = shared.state.0.borrow_mut();
                let before = s.scroll;
                let scale = f64::from(s.scale.max(f32::EPSILON));
                s.scroll = (s.scroll - f64::from(delta) / scale).clamp(0.0, s.max_scroll());
                s.scroll != before
            };
            if moved {
                cx.stop_propagation();
                shared.redraw(window, cx);
            }
        });
        if self.input != Input::All {
            return;
        }
        let (shared, press) = (self.shared.clone(), hitbox.clone());
        let on_click = self.activate_on_click;
        window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
            if e.button != MouseButton::Left {
                return;
            }
            if phase == DispatchPhase::Capture {
                // A first press starts anew, also one that something in a row takes for itself.
                if e.click_count < 2 {
                    shared.state.0.borrow_mut().pressed = None;
                }
                return;
            }
            if !press.is_hovered(window) || window.default_prevented() {
                return;
            }
            let hit = {
                let s = shared.state.0.borrow();
                let y = f64::from(f32::from(e.position.y - bounds.origin.y) / s.scale) + s.scroll;
                let index = (y < s.heights.total()).then(|| s.heights.at(y)).flatten();
                index.map(|index| {
                    let drawn = index.checked_sub(s.rendered.start);
                    (
                        index,
                        drawn.and_then(|i| s.drawn.get(i).copied()),
                        s.revision,
                    )
                })
            };
            window.focus(&shared.focus, cx);
            let Some((index, drawn, synced)) = hit else {
                return;
            };
            let index = match drawn {
                Some(key) if synced != Some(shared.rows.revision()) => {
                    match shared.rows.index_of(key, index) {
                        Some(index) => index,
                        None => return,
                    }
                }
                _ => index,
            };
            if shared.rows.skips(index) {
                return;
            }
            let how = if e.modifiers.shift {
                Move::Extend
            } else if e.modifiers.control {
                Move::Toggle
            } else {
                Move::Select
            };
            let key = shared.rows.key(index);
            let before = shared.state.0.borrow_mut().pressed.replace(key);
            shared.go(index, how, window, cx);
            if let Some(scroll) = &mut shared.state.0.borrow_mut().pending {
                scroll.by_press = true;
            }
            // One click activates in that mode, a double click otherwise: never both. Rows may have
            // moved under the pointer between the two presses of a double click.
            let activates = if on_click {
                e.click_count == 1
            } else {
                e.click_count == 2 && before == Some(key)
            };
            if activates {
                shared.activate(index, window, cx);
            }
        });
    }
}
