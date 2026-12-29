//! Lines of code as they are drawn: each as long as it is, scrolled to the side with the others of its
//! code, with a sign in a margin of its own where it goes on past an edge.
//!
//! The lines are held while they are drawn, so a step to the side lays out nothing.
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    App, Bounds, ContentMask, Div, Font, FontWeight, Hsla, InteractiveElement, ParentElement,
    Pixels, ScrollEvent, SharedString, Styled, TextRun, Window, canvas, div, point, px,
};

use super::block::fainter;
use super::characters::{MARK, joiner, over};
use super::limits::looked_at;
use super::parts::{Lines, TAB};
use super::sideways::Sideways;
use crate::editor::words::{next_visible, turns};
use crate::placed_line::PlacedLine;
use crate::{fonts, metrics, theme};

/// The height of a line of code, the size of its letters and the margin at each side, which only the
/// signs are drawn in.
pub(super) const ROW: f32 = 18.0;
const SIZE: f32 = 12.0;
pub(super) const MARGIN: f32 = 12.0;

/// What is not drawn and keeps what is beside it from the left to the right.
pub(super) const LEFT_TO_RIGHT: char = '\u{200e}';
/// The signs of a line that goes on past the left edge and past the right one.
const PAST: [char; 2] = ['\u{2039}', '\u{203a}'];

/// The lines as they were laid out, and what they were laid out from.
struct Laid {
    source: Arc<str>,
    look: Look,
    rows: Vec<PlacedLine>,
    signs: [PlacedLine; 2],
    /// The width of the longest line, and that of a column.
    width: Pixels,
    column: Pixels,
}

/// How lines look. The same lines in the same look need no laying out again.
#[derive(PartialEq)]
struct Look {
    rows: usize,
    runs_on: [bool; 2],
    text: Hsla,
    sign: Hsla,
    font: Font,
    size: Pixels,
}

/// The element of `lines` of a block whose whole text is `source`, which `side` says how far it is
/// scrolled. `says_scrolls` is whether this frame says that it can be.
pub(super) fn code_lines(
    id: SharedString,
    lines: &Lines,
    source: &Arc<str>,
    side: &Rc<Sideways>,
    says_scrolls: bool,
    window: &mut Window,
    cx: &mut App,
) -> Div {
    let (m, t) = (metrics(window, cx), theme(cx));
    let look = Look {
        rows: lines.rows,
        runs_on: lines.runs_on,
        text: t.text,
        sign: fainter(&t),
        font: fonts(cx).mono.font(FontWeight::NORMAL),
        size: m.px(SIZE),
    };
    let size = look.size;
    let laid = window.with_global_id(id.into(), |id, window| {
        window.with_element_state(id, |laid: Option<Rc<Laid>>, window| {
            let same = |laid: &Rc<Laid>| Arc::ptr_eq(&laid.source, source) && laid.look == look;
            let laid = laid.filter(same);
            let laid = laid.unwrap_or_else(|| {
                let shown = &source[lines.shown.clone()];
                Rc::new(lay_out(source, shown, look, window))
            });
            (laid.clone(), laid)
        })
    });
    // The lines that are not built count by their columns.
    let width = laid.width.max(laid.column * lines.whole.columns as f32);
    let (row, gap, is_last) = (m.px(ROW), m.px(3.0), lines.is_last);
    let view = window.current_view();
    let (seen, placed, moved) = (side.clone(), side.clone(), side.clone());
    let drawn = canvas(
        move |room, window, _| {
            seen.shows(room, size, width);
            if is_last && seen.overflows() != says_scrolls {
                // Tab stops at what scrolls, which was said before the width was known.
                window.on_next_frame(move |_, cx| cx.notify(view));
            }
        },
        move |room, (), window, cx| laid.paint(room, placed.at(), row, gap, window, cx),
    );
    div()
        .w_full()
        .h(row * lines.rows as f32)
        .px(m.px(MARGIN))
        // The wheel moves the code when it goes to the side more than up or down.
        .on_scroll(move |event: &ScrollEvent, window, cx| {
            let by = event.delta.pixel_delta(window.line_height());
            if by.x.abs() > by.y.abs() && moved.go(-by.x) {
                cx.stop_propagation();
                cx.notify(view);
            }
        })
        .child(drawn.size_full())
}

fn lay_out(source: &Arc<str>, shown: &str, look: Look, window: &Window) -> Laid {
    looked_at(shown.len());
    let system = window.text_system();
    let shape = |text: String, color| {
        let run = [TextRun {
            len: text.len(),
            font: look.font.clone(),
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        }];
        let run = &run[..usize::from(!text.is_empty())];
        PlacedLine::new(system.shape_line(text.into(), look.size, run, None), run)
    };
    let rows = shown.split('\n').map(|line| {
        let line = drawn(line);
        let len = line.len();
        let row = shape(line, look.text);
        // The system gives an empty line for one that it cannot lay out. It is copied all the same.
        if row.len < len {
            shape(MARK.into(), look.text)
        } else {
            row
        }
    });
    let rows: Vec<PlacedLine> = rows.collect();
    let font = system.resolve_font(&look.font);
    Laid {
        source: source.clone(),
        width: rows.iter().fold(px(0.0), |most, row| most.max(row.width)),
        rows,
        signs: PAST.map(|sign| shape(sign.into(), look.sign)),
        column: system.ch_advance(font, look.size).unwrap_or(look.size),
        look,
    }
}

/// A line as it is drawn: with spaces for its tabs, and its words [`in_order`].
pub(super) fn drawn(line: &str) -> String {
    let mut text = String::with_capacity(line.len());
    let mut column = 0;
    for c in line.chars() {
        let next = next_visible(c, column, TAB);
        if c == '\t' {
            text.extend(std::iter::repeat_n(' ', next - column));
        } else {
            text.push(c);
        }
        column = next;
    }
    in_order(&text)
}

/// `code` with its words from the left to the right, in the order in which they are copied. A word that
/// is written from the right would take the numbers and signs beside it to its other side, so it stands
/// between two marks of the direction that draw nothing.
pub(super) fn in_order(code: &str) -> String {
    let mut text = String::with_capacity(code.len());
    let mut turned = false;
    for c in code.chars() {
        // The marks over a letter, and what joins it to the next, are a part of the word.
        let turns = turns(c) || (turned && (over(c) || joiner(c)));
        if turns != std::mem::replace(&mut turned, turns) {
            text.push(LEFT_TO_RIGHT);
        }
        text.push(c);
    }
    text
}

impl Laid {
    /// Draws the lines in `room`, with `at` of them out of view at the left, and the signs beside it.
    fn paint(
        &self,
        room: Bounds<Pixels>,
        at: Pixels,
        row: Pixels,
        gap: Pixels,
        window: &mut Window,
        cx: &mut App,
    ) {
        let top = |index: usize| room.top() + row * index as f32;
        window.with_content_mask(Some(ContentMask { bounds: room }), |window| {
            for (index, line) in self.rows.iter().enumerate() {
                line.paint(point(room.left() - at, top(index)), row, window, cx);
            }
        });
        let [before, after] = &self.signs;
        for (index, line) in self.rows.iter().enumerate() {
            let past = goes_on(line.width, at, room.size.width);
            let [left, right] = signs(past, self.look.runs_on, index, self.rows.len());
            if left {
                let left = room.left() - gap - before.width;
                before.paint(point(left, top(index)), row, window, cx);
            }
            if right {
                after.paint(point(room.right() + gap, top(index)), row, window, cx);
            }
        }
    }
}

/// Which signs the line at `index` of `rows` has. One that is the rest of a line of the block before, or
/// that goes on in the next, says so wherever it is scrolled: its rest is no line of the code.
pub(super) fn signs(past: [bool; 2], runs_on: [bool; 2], index: usize, rows: usize) -> [bool; 2] {
    let ends = [index == 0, index + 1 == rows];
    [0, 1].map(|side| past[side] || (runs_on[side] && ends[side]))
}

/// Whether a line of `width` goes on past the left edge and past the right one of a place of `room`,
/// when `at` of it is out of view at the left.
pub(super) fn goes_on(width: Pixels, at: Pixels, room: Pixels) -> [bool; 2] {
    let least = px(0.5);
    [at > least && width > least, width - at > room + least]
}
