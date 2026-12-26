//! What the pointer drags in the editor from a press to the release: a selection, a box selection or
//! a scrollbar's thumb. The press that begins it is in the view, with all that a press can mean.
use std::ops::Range;

use gpui::{Context, MouseMoveEvent, Pixels, Point};

use super::{CodeEditor, Frame, Reveal};
use crate::editor::column::{self, ColumnSelect};
use crate::editor::state::{Document, Selection};
use crate::scrollbar;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Granularity {
    Character,
    Word,
    Line,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Drag {
    Select {
        granularity: Granularity,
        origin: Range<usize>,
        /// The selection being dragged when others stay (Alt+drag), else all are replaced.
        index: Option<usize>,
    },
    /// A scrollbar thumb, grabbed this far from its start (window pixels).
    Thumb { vertical: bool, grab: Pixels },
    /// A box selection (Shift+Alt+drag) from a line and visible column.
    Column {
        from_line: usize,
        from_column: usize,
    },
}

impl CodeEditor {
    /// The line and pointer column under a window position (whole
    /// advances from the text origin, past the line end too) for a box selection.
    fn column_at(doc: &Document, frame: &Frame, position: Point<Pixels>) -> (usize, usize) {
        let b = doc.buffer();
        let line = if position.y < frame.origin.y {
            0
        } else {
            frame
                .line_at(position.y, b.line_count())
                .unwrap_or_else(|| frame.hidden.line(frame.hidden.rows(b.line_count()) - 1))
        };
        let x = position.x - frame.origin.x;
        (line, (x / frame.advance).round().max(0.0) as usize)
    }

    pub(super) fn drag_thumb(
        &mut self,
        frame: &Frame,
        vertical: bool,
        grab: Pixels,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let Some(bar) = frame.bars.iter().find(|b| b.vertical == vertical) else {
            return;
        };
        let (along, start, len, thumb) = if vertical {
            (
                position.y,
                bar.track.top(),
                bar.track.size.height,
                bar.thumb.size.height,
            )
        } else {
            (
                position.x,
                bar.track.left(),
                bar.track.size.width,
                bar.thumb.size.width,
            )
        };
        let f = f32::from;
        let to = scrollbar::drag_offset(f(along), f(grab), f(start), f(len), f(thumb), bar.max);
        let (x, y) = &mut self.scroll;
        *(if vertical { y } else { x }) = to;
        self.reveal = Reveal::None;
        cx.notify();
    }

    pub(super) fn select_to(
        &mut self,
        frame: &Frame,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        if let Some(Drag::Column {
            from_line,
            from_column,
        }) = self.drag
        {
            let (data, sels) = {
                let shared = self.model.borrow();
                let doc = &shared.doc;
                let (to_line, to_column) = Self::column_at(doc, frame, position);
                let data = ColumnSelect {
                    from_line,
                    from_column,
                    to_line,
                    to_column,
                };
                let b = doc.buffer();
                let hidden = self.cursors.folds().hidden(b);
                let sels = column::column_select(b, &hidden, doc.indent().size, data);
                (data, sels)
            };
            let reveal = sels.last().map(|s| s.head);
            if self.run(|c| c.set_selections(sels)) {
                self.moved(false, cx);
                if let Some(at) = reveal {
                    self.reveal = Reveal::Offset(at);
                }
            }
            self.column = Some(data);
            return;
        }
        let Some(Drag::Select {
            granularity,
            origin,
            index,
        }) = self.drag.clone()
        else {
            return;
        };
        let (anchor, head) = {
            let shared = self.model.borrow();
            let doc = &shared.doc;
            let at = self.offset_at(doc, frame, position);
            match granularity {
                Granularity::Character => (origin.start, at),
                Granularity::Word | Granularity::Line => {
                    let unit = if granularity == Granularity::Word {
                        doc.word_range(at)
                    } else {
                        doc.line_range(doc.buffer().line_of(at))
                    };
                    if unit.start < origin.start {
                        (origin.end, unit.start)
                    } else {
                        (origin.start, unit.end.max(origin.end))
                    }
                }
            }
        };
        let changed = match index {
            Some(i) if i < self.cursors.len() => {
                let mut sels = self.cursors.all().to_vec();
                sels[i] = Selection::new(anchor, head);
                self.run(|c| c.set_selections(sels))
            }
            Some(_) => false,
            None => self.run(|c| c.set_selection(anchor, head)),
        };
        if changed {
            self.moved(true, cx);
        }
    }

    pub(super) fn mouse_move(&mut self, e: &MouseMoveEvent, cx: &mut Context<Self>) {
        if !e.dragging() {
            // The button can go up where the editor does not hear it.
            return self.end_drag(cx);
        }
        let Some(frame) = self.frame.clone() else {
            return;
        };
        match self.drag.clone() {
            Some(Drag::Thumb { vertical, grab }) => {
                self.drag_thumb(&frame, vertical, grab, e.position, cx)
            }
            Some(Drag::Select { .. } | Drag::Column { .. }) => {
                self.pointer = Some(e.position);
                self.select_to(&frame, e.position, cx);
            }
            None => {}
        }
    }

    pub(super) fn end_drag(&mut self, cx: &mut Context<Self>) {
        if self.drag.take().is_some() {
            self.pointer = None;
            cx.notify();
        }
    }
}
