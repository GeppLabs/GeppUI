//! The lines of the area that are in view, with the selection and the caret.
use std::ops::Range;

use gpui::{
    App, AvailableSpace, Bounds, Element, ElementId, ElementInputHandler, Entity, GlobalElementId,
    InspectorElementId, LayoutId, MouseButton, MouseMoveEvent, MouseUpEvent, Pixels, Style, Window,
    fill, point, px, relative, size,
};

use super::TextArea;
use crate::placed_line::PlacedLine;
use crate::{appearance, field_look, metrics};

/// The text of an area, as high as its lines are; those in view are drawn.
pub(super) struct Lines {
    pub(super) area: Entity<TextArea>,
}

/// What is drawn in a frame.
#[derive(Default)]
pub(super) struct Drawn {
    lines: Vec<(PlacedLine, Pixels)>,
    selection: Vec<Bounds<Pixels>>,
    caret: Option<Bounds<Pixels>>,
}

/// The numbers of the lines in `bounds`, of `count` and each `height` high, that are in view.
fn in_view(bounds: Bounds<Pixels>, height: Pixels, count: usize, window: &Window) -> Range<usize> {
    let view = window.content_mask().bounds;
    let above = |y: Pixels| (y - bounds.top()) / height;
    let first = above(view.top()).floor().max(0.0) as usize;
    let end = above(view.bottom()).ceil().max(0.0) as usize;
    first.min(count)..end.min(count).max(first.min(count))
}

impl Lines {
    /// The lines in view, what is selected of them, and where the caret is.
    fn draw(&self, bounds: Bounds<Pixels>, window: &Window, cx: &App) -> Drawn {
        let area = self.area.read(cx);
        let (t, height) = (crate::theme(cx), area.row_height(window, cx));
        let mut drawn = Drawn::default();
        let Some(fit) = area.fit.as_ref().filter(|_| bounds.size.width > px(0.0)) else {
            return drawn;
        };
        let (selection, composed) = (area.state.selection(), area.state.marked());
        let selected = Some(selection.range()).filter(|of| area.focused && !of.is_empty());
        let caret_row = area.row_of(selection.head);
        // The caret is in its line, also after blanks that are out of view.
        let thick = metrics(window, cx).px(1.0).max(px(1.0));
        let right = (bounds.size.width - thick).max(px(0.0));
        let mut caret = (caret_row, px(0.0));
        let rows = in_view(bounds, height, area.rows.count(), window);
        for number in rows {
            let y = bounds.top() + height * number as f32;
            let row = area.row(number, fit, window, |len, place| {
                let (selected, composed) =
                    (selected.as_ref().map(place), composed.as_ref().map(place));
                let colors = (t.text, t.text);
                let (selected, composed) = (selected.as_ref(), composed.as_ref());
                field_look::runs(len, &fit.font, colors, selected, composed)
            });
            if let Some(selected) = &selected {
                let mut add = |from: Pixels, to: Pixels| {
                    let (from, to) = (from.min(right), to.min(bounds.size.width));
                    let place = point(bounds.left() + from, y);
                    drawn
                        .selection
                        .push(Bounds::new(place, size(to - from, height)));
                };
                row.each_place(selected, |place| add(place.start, place.end));
                // A line break that is selected is seen as a blank.
                let end = row.range.end;
                let breaks = area.text().as_bytes().get(end) == Some(&b'\n');
                if breaks && selected.start <= end && end < selected.end {
                    add(row.line.width, row.line.width + height * 0.25);
                }
            }
            if number == caret_row {
                caret.1 = row.x(selection.head).min(right);
            }
            drawn.lines.push((row.line, y));
        }
        if area.text().is_empty() {
            let text = area.placeholder.lines().next().unwrap_or_default();
            let text = crate::own_order(text.to_owned());
            let colors = (t.text_muted, t.text_muted);
            let runs = field_look::runs(text.len(), &fit.font, colors, None, None);
            let line = window.text_system().shape_line(text, fit.size, &runs, None);
            drawn.lines = vec![(PlacedLine::new(line, &runs), bounds.top())];
        }
        let place = bounds.origin + point(caret.1, height * caret.0 as f32);
        drawn.caret = Some(Bounds::new(place, size(thick, height)));
        drawn
    }

    /// What comes after this frame: the caret blinks, what scrolls shows it when it moved, and the text
    /// scrolls on while the pointer is past the lines in view.
    fn go_on(&self, drawn: &mut Drawn, window: &mut Window, cx: &mut App) {
        let now = appearance(cx).clock.now();
        let area = self.area.read(cx);
        let place = drawn.caret.filter(|_| area.focused);
        let caret = place.filter(|_| area.state.selection().is_empty());
        let blink = area.blink.caret(caret.as_slice(), now, window, cx);
        drawn.caret = caret.filter(|_| blink.shown());
        if area.scrolls_on() {
            let area = self.area.downgrade();
            window.on_next_frame(move |window, cx| {
                // Gone, it has nothing to scroll.
                let _ = area.update(cx, |area, cx| area.scroll_on(window, cx));
            });
        }
        let asks = self.area.update(cx, |area, _| {
            #[cfg(test)]
            {
                area.caret_shown = drawn.caret.is_some();
            }
            std::mem::take(&mut area.asks)
        });
        let view = window.content_mask().bounds;
        let is_out =
            |place: &Bounds<Pixels>| place.top() < view.top() || view.bottom() < place.bottom();
        if let Some(place) = place.filter(is_out).filter(|_| asks) {
            window.request_autoscroll(place);
        }
        blink.keep(&self.area, cx);
    }

    /// While the pointer selects, it is heard everywhere.
    fn hear_pointer(&self, window: &mut Window) {
        let area = self.area.clone();
        window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
            if phase.capture() {
                area.update(cx, |area, cx| area.dragged(e, window, cx));
            }
        });
        let area = self.area.clone();
        window.on_mouse_event(move |e: &MouseUpEvent, phase, _, cx| {
            if phase.capture() && e.button == MouseButton::Left {
                area.update(cx, |area, _| area.selecting = None);
            }
        });
    }
}

impl Element for Lines {
    type RequestLayoutState = ();
    type PrepaintState = Drawn;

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
        _: &mut App,
    ) -> (LayoutId, ()) {
        let area = self.area.clone();
        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        let layout = window.request_measured_layout(style, move |known, available, window, cx| {
            let given = match available.width {
                AvailableSpace::Definite(width) => Some(width),
                _ => None,
            };
            let width = known.width.or(given);
            area.update(cx, |area, cx| {
                if let Some(width) = width {
                    area.fit(width, window, cx);
                }
                let height = area.row_height(window, cx) * area.rows.count() as f32;
                size(width.unwrap_or_default(), height)
            })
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
    ) -> Drawn {
        self.area
            .update(cx, |area, cx| area.fit(bounds.size.width, window, cx));
        let mut drawn = self.draw(bounds, window, cx);
        self.go_on(&mut drawn, window, cx);
        drawn
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        drawn: &mut Drawn,
        window: &mut Window,
        cx: &mut App,
    ) {
        let area = self.area.read(cx);
        let (focus, disabled) = (area.focus.clone(), area.disabled);
        let (selects, height) = (area.selecting.is_some(), area.row_height(window, cx));
        if !disabled {
            let input = ElementInputHandler::new(bounds, self.area.clone());
            window.handle_input(&focus, input, cx);
        }
        if selects {
            self.hear_pointer(window);
        }
        field_look::paint_selection(&drawn.selection, window);
        for (line, y) in &drawn.lines {
            line.paint(point(bounds.left(), *y), height, window, cx);
        }
        if let Some(caret) = drawn.caret {
            window.paint_quad(fill(caret, crate::theme(cx).text));
        }
    }
}
