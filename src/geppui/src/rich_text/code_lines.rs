//! Lines of code as they are drawn: each as long as it is, scrolled to the side with the others of its
//! code, with a sign in a margin of its own where it goes on past an edge.
//!
//! The lines are held while they are drawn, so a step to the side lays out nothing. Of what is held a
//! frame paints what is in view.
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    App, Bounds, ContentMask, Div, Font, FontWeight, Hsla, InteractiveElement, ParentElement,
    Pixels, ScrollEvent, SharedString, Styled, TextRun, Window, canvas, div, point, px,
};

use super::block::fainter;
use super::characters::{MARK, joiner, over};
use super::code_row::{Colored, Row};
use super::colors::Colors;
use super::limits::looked_at;
use super::parts::{Lines, TAB};
use super::sideways::Sideways;
use crate::editor::syntax::{Language, LineState, Token, TokenKind, tokenize_line};
use crate::editor::words::{next_visible, turns};
use crate::placed_line::PlacedLine;
use crate::{Theme, fonts, metrics, theme};

/// The height of a line of code, the size of its letters and the margin at each side, which only the
/// signs are drawn in.
pub(super) const ROW: f32 = 18.0;
const SIZE: f32 = 12.0;
pub(super) const MARGIN: f32 = 12.0;

/// What is not drawn and keeps what is beside it from the left to the right.
pub(super) const LEFT_TO_RIGHT: char = '\u{200e}';
/// The signs of a line that goes on past the left edge and past the right one.
const PAST: [char; 2] = ['\u{2039}', '\u{203a}'];

/// Lines of a block whose whole text is `text`, and how it is read for their colours.
pub(super) struct Source<'a> {
    pub(super) lines: &'a Lines,
    pub(super) text: &'a Arc<str>,
    pub(super) language: Language,
    pub(super) start: LineState,
}

/// The lines as they were laid out, and what they were laid out from.
struct Laid {
    source: Arc<str>,
    /// What is shown of it.
    shown: SharedString,
    look: Look,
    rows: Vec<Row>,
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
    language: Language,
    start: LineState,
    theme: Theme,
    font: Font,
    size: Pixels,
}

/// What is shown of `source`, and the element of it. `side` says how far it is scrolled, and
/// `says_scrolls` is whether this frame says that it can be.
pub(super) fn code_lines(
    id: SharedString,
    source: &Source<'_>,
    side: &Rc<Sideways>,
    says_scrolls: bool,
    window: &mut Window,
    cx: &mut App,
) -> (SharedString, Div) {
    let (m, lines) = (metrics(window, cx), source.lines);
    let look = Look {
        rows: lines.rows,
        runs_on: lines.runs_on,
        language: source.language,
        start: source.start,
        theme: theme(cx),
        font: fonts(cx).mono.font(FontWeight::NORMAL),
        size: m.px(SIZE),
    };
    let size = look.size;
    let laid = window.with_global_id(id.into(), |id, window| {
        window.with_element_state(id, |laid: Option<Rc<Laid>>, window| {
            let same =
                |laid: &Rc<Laid>| Arc::ptr_eq(&laid.source, source.text) && laid.look == look;
            let laid = laid.filter(same);
            let laid = laid.unwrap_or_else(|| Rc::new(lay_out(source, look, window)));
            (laid.clone(), laid)
        })
    });
    // The lines that are not built count by their columns.
    let width = laid.width.max(laid.column * lines.whole.columns as f32);
    let (row, gap, is_last) = (m.px(ROW), m.px(3.0), lines.is_last);
    let (view, shown) = (window.current_view(), laid.shown.clone());
    let (seen, placed, moved) = (side.clone(), side.clone(), side.clone());
    let drawn = canvas(
        move |room, window, _| {
            seen.shows(room, size, width);
            if is_last && seen.overflows() != says_scrolls {
                // Tab stops at what scrolls, which was said before the width was known.
                window.on_next_frame(move |_, cx| cx.notify(view));
            }
        },
        move |room, (), window, cx| laid.paint(room, placed.at(), (row, gap), window, cx),
    );
    let element = div()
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
        .child(drawn.size_full());
    (shown, element)
}

fn lay_out(source: &Source<'_>, look: Look, window: &Window) -> Laid {
    let shown = &source.text[source.lines.shown.clone()];
    looked_at(shown.len());
    let system = window.text_system();
    let shape = |text: String, color: Hsla| {
        let run = TextRun {
            len: text.len(),
            font: look.font.clone(),
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let run = std::slice::from_ref(&run);
        let run = if text.is_empty() { &[] } else { run };
        system.shape_line(text.into(), look.size, run, None)
    };
    let sign = |sign: char, color| shape(sign.into(), color);
    let mut colors = Colors::of(look.language, &look.theme);
    let (mut state, mut tokens) = (look.start, Vec::new());
    let rows = shown.split('\n').map(|line| {
        tokens.clear();
        state = tokenize_line(look.language, line, state, &mut tokens);
        let (line, parts) = drawn(line, &tokens);
        let len = line.len();
        let row = shape(line, look.theme.text);
        // The system gives an empty line for one that it cannot lay out. It is copied all the same.
        if row.len < len {
            let mark = (MARK.len_utf8(), look.theme.text);
            return Row::of(sign(MARK, look.theme.text), Colored::of([mark]));
        }
        let parts = parts.into_iter();
        let parts = parts.map(|(len, kind)| (len, colors.color(kind)));
        Row::of(row, Colored::of(parts))
    });
    let rows: Vec<Row> = rows.collect();
    let font = system.resolve_font(&look.font);
    Laid {
        source: source.text.clone(),
        shown: if shown.len() == source.text.len() {
            source.text.clone().into()
        } else {
            SharedString::new(shown)
        },
        width: rows.iter().fold(px(0.0), |most, row| most.max(row.width)),
        rows,
        signs: PAST.map(|past| PlacedLine::new(sign(past, fainter(&look.theme)), &[])),
        column: system.ch_advance(font, look.size).unwrap_or(look.size),
        look,
    }
}

/// A line as it is drawn: with spaces for its tabs, and its words [`in_order`]; and the length of each
/// part of that with what it is, by the `tokens` of the line.
pub(super) fn drawn(line: &str, tokens: &[Token]) -> (String, Vec<(usize, Option<TokenKind>)>) {
    let mut text = String::with_capacity(line.len());
    let mut parts: Vec<(usize, Option<TokenKind>)> = Vec::new();
    let mut tokens = tokens.iter().peekable();
    let (mut order, mut column) = (Order::default(), 0);
    for (at, c) in line.char_indices() {
        while tokens.next_if(|token| token.range().end <= at).is_some() {}
        let kind = tokens.peek().filter(|token| token.range().start <= at);
        let kind = kind.map(|token| token.kind);
        let (before, next) = (text.len(), next_visible(c, column, TAB));
        if c == '\t' {
            for _ in column..next {
                order.push(' ', &mut text);
            }
        } else {
            order.push(c, &mut text);
        }
        column = next;
        let added = text.len() - before;
        match parts.last_mut() {
            Some((len, last)) if *last == kind => *len += added,
            _ => parts.push((added, kind)),
        }
    }
    (text, parts)
}

/// `code` with its words from the left to the right, in the order in which they are copied. A word that
/// is written from the right would take the numbers and signs beside it to its other side, so it stands
/// between two marks of the direction that draw nothing.
pub(super) fn in_order(code: &str) -> String {
    let mut text = String::with_capacity(code.len());
    let mut order = Order::default();
    for c in code.chars() {
        order.push(c, &mut text);
    }
    text
}

/// Whether the word before is one that is written from the right.
#[derive(Default)]
struct Order(bool);

impl Order {
    /// Adds `c` to `text`, with the mark that is to stand before it.
    fn push(&mut self, c: char, text: &mut String) {
        // The marks over a letter, and what joins it to the next, are a part of the word.
        let turns = turns(c) || (self.0 && (over(c) || joiner(c)));
        if turns != std::mem::replace(&mut self.0, turns) {
            text.push(LEFT_TO_RIGHT);
        }
        text.push(c);
    }
}

impl Laid {
    /// Draws the lines in `room`, with `at` of them out of view at the left, and the signs beside it:
    /// those that are in view, and one more at each end.
    fn paint(
        &self,
        room: Bounds<Pixels>,
        at: Pixels,
        (row, gap): (Pixels, Pixels),
        window: &mut Window,
        cx: &mut App,
    ) {
        let top = |index: usize| room.top() + row * index as f32;
        let seen = window.content_mask().bounds;
        let rows_to = |edge: Pixels| ((edge - room.top()) / row).max(0.0);
        let first = (rows_to(seen.top()) as usize).saturating_sub(1);
        let end = rows_to(seen.bottom()).ceil() as usize + 1;
        let rows = self.rows.iter().enumerate();
        let rows = rows.take(end).skip(first);
        window.with_content_mask(Some(ContentMask { bounds: room }), |window| {
            for (index, line) in rows.clone() {
                let origin = point(room.left() - at, top(index));
                line.paint(origin, row, room, window, cx);
            }
        });
        let [before, after] = &self.signs;
        for (index, line) in rows {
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
