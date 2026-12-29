//! How a block whose lines wrap is drawn, and where any block stands: under what is before it, beside
//! the lines of its quotations and the marks of its items.
use std::borrow::Cow;

use gpui::{
    AnyElement, App, Div, Font, FontStyle, FontWeight, Hsla, IntoElement, ParentElement, Role,
    SharedString, Styled, TextRun, Window, div, prelude::FluentBuilder,
};

use super::code_lines::{LEFT_TO_RIGHT, in_order};
use super::{Block, BlockKind, Level, Look, Mark, Span};
use crate::editor::words::turns;
use crate::{Accessible, AutomationId, Metrics, Theme, fonts, labels, metrics, wrapped_text};

/// The height of the line that says that the text goes on, with the space above it.
pub(super) const END: f32 = 8.0 + 20.0;

/// The space between two blocks, and between two of a list.
const APART: f32 = 8.0;
const APART_IN_LIST: f32 = 4.0;
/// The room of a quotation's line, and the least of an item's mark.
const QUOTE: f32 = 12.0;
const ITEM: f32 = 24.0;

/// The size of the letters of a block and the height of its lines.
fn sizes(kind: &BlockKind) -> (f32, f32) {
    match kind {
        BlockKind::Heading(1) => (17.0, 24.0),
        BlockKind::Heading(2) => (15.0, 22.0),
        _ => (13.0, 20.0),
    }
}

/// The space above the block at `index`.
pub(super) fn above(blocks: &[Block], index: usize) -> f32 {
    let before = index.checked_sub(1).and_then(|before| blocks.get(before));
    let (Some(before), Some(block)) = (before, blocks.get(index)) else {
        return 0.0;
    };
    if block.goes_on.is_some() {
        return 0.0;
    }
    let in_list = |block: &Block| block.inside.iter().any(|level| *level != Level::Quote);
    if in_list(before) && in_list(block) {
        APART_IN_LIST
    } else {
        APART
    }
}

/// About how high the block at `index` is in a place this wide.
pub(super) fn height(blocks: &[Block], index: usize, width: f32) -> f32 {
    let Some(block) = blocks.get(index) else {
        return 0.0;
    };
    let above = above(blocks, index);
    if block.kind == BlockKind::Rule {
        return above + 1.0;
    }
    let (size, line) = sizes(&block.kind);
    let room = |level: &Level| if *level == Level::Quote { QUOTE } else { ITEM };
    let width = width - block.inside.iter().map(room).sum::<f32>();
    // A letter is about half as wide as it is high.
    let rows = block.text.len() as f32 * size * 0.5 / width.max(size);
    above + rows.ceil().max(1.0) * line
}

/// The colour of a text that stands back: that of a quotation, of an address and of what is said beside
/// the text.
pub(super) fn fainter(theme: &Theme) -> Hsla {
    theme.text_muted
}

/// The fill behind code that is in a line of text.
pub(super) fn behind_code(theme: &Theme) -> Hsla {
    theme.control_hover
}

/// Whether `block` is in a quotation.
pub(super) fn is_quoted(block: &Block) -> bool {
    block.inside.contains(&Level::Quote)
}

/// Whether the block at `index` is in the same quotation or item as the one before it, at `depth`.
fn goes_on_inside(blocks: &[Block], index: usize, depth: usize) -> bool {
    let levels = |block: usize| blocks.get(block)?.inside.get(..=depth);
    let before = index.checked_sub(1).and_then(levels);
    let (Some(own), Some(before)) = (levels(index), before) else {
        return false;
    };
    let same = |(own, before): (&Level, &Level)| match own {
        Level::Quote => *before == Level::Quote,
        // One with a mark is another item.
        Level::Item(mark) => mark.is_none() && *before != Level::Quote,
    };
    own.iter().zip(before).all(same)
}

/// `content`, the block at `index`, where it stands: under the space above it, beside the lines of its
/// quotations and the marks of its items.
pub(super) fn placed(
    blocks: &[Block],
    index: usize,
    content: impl IntoElement,
    window: &Window,
    cx: &App,
) -> Div {
    let (m, t) = (metrics(window, cx), crate::theme(cx));
    let above = m.px(above(blocks, index));
    let levels = blocks.get(index).map_or(&[][..], |block| &block.inside);
    let levels = levels.iter().enumerate().map(|(depth, level)| {
        let goes_on = goes_on_inside(blocks, index, depth);
        match level {
            Level::Quote => div()
                .flex_none()
                .w(m.px(QUOTE))
                .border_l(m.px(2.0))
                .border_color(t.input_border)
                .when(!goes_on, |el| el.mt(above)),
            Level::Item(mark) => item(*mark, m, &t, cx).pt(above),
        }
    });
    let content = div().flex_1().min_w_0().pt(above).child(content);
    div().flex().w_full().children(levels).child(content)
}

/// The room before an item, with its mark at the right end if the item begins here.
fn item(mark: Option<Mark>, m: Metrics, t: &Theme, cx: &App) -> Div {
    let mark = mark.map(|mark| match mark {
        Mark::Bullet => SharedString::new_static("\u{2022}"),
        Mark::Number(number) => format!("{number}.").into(),
    });
    let (size, line) = sizes(&BlockKind::Paragraph);
    words(size, line, m, t, cx)
        .flex()
        .flex_none()
        .justify_end()
        .min_w(m.px(ITEM))
        .pr(m.px(6.0))
        .children(mark)
}

/// The element of the block at `index`, which is no code and no table.
pub(super) fn element(
    id: SharedString,
    blocks: &[Block],
    index: usize,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let (m, t) = (metrics(window, cx), crate::theme(cx));
    let Some(block) = blocks.get(index) else {
        return div().into_any_element();
    };
    if block.kind == BlockKind::Rule {
        let line = div().w_full().h(m.px(1.0)).bg(t.border);
        return placed(blocks, index, line.automation_id(id), window, cx).into_any_element();
    }
    let (size, line) = sizes(&block.kind);
    let text: SharedString = block.text.clone().into();
    let said = is_quoted(block).then(|| labels(cx).rich_text.quotation.clone());
    // The mark of the item that it is the first block of, if it is.
    let mut items = block.inside.iter().filter_map(|level| match level {
        Level::Item(mark) => Some(*mark),
        Level::Quote => None,
    });
    let (depth, mark) = (items.clone().count(), items.next_back().flatten());
    let content = div()
        .automation_id(id)
        .w_full()
        // A mark over a letter of its first line covers nothing of what is above.
        .overflow_hidden()
        .text_size(m.px(size))
        .line_height(m.px(line));
    let content = match (&block.kind, mark) {
        (BlockKind::Heading(level), _) => content
            .accessible(Role::Heading, text.clone())
            .accessible_level(usize::from(*level)),
        (_, Some(Mark::Number(number))) => content
            .accessible(Role::ListItem, format!("{number}. {text}"))
            .accessible_level(depth),
        (_, Some(Mark::Bullet)) => content
            .accessible(Role::ListItem, text.clone())
            .accessible_level(depth),
        _ => content.accessible(Role::Paragraph, text.clone()),
    };
    let drawn = drawn(block);
    let text = match &drawn {
        Cow::Borrowed(_) => text,
        Cow::Owned(drawn) => drawn.text.clone().into(),
    };
    let content = content
        .when_some(said, |el, said| el.accessible_description(said))
        .child(
            wrapped_text(text)
                .id("text")
                .runs(runs(&drawn, &t, cx))
                .kept(),
        );
    placed(blocks, index, content, window, cx).into_any_element()
}

/// `block` as it is drawn. Beside a letter that is written from the right, the words of a code between
/// backticks stand in the order in which they are copied, as in a block of code, and nothing around the
/// code takes one of them to its other side.
pub(super) fn drawn(block: &Block) -> Cow<'_, Block> {
    let has_code = block.spans.iter().any(|span| span.look.code);
    if !has_code || !block.text.contains(turns) {
        return Cow::Borrowed(block);
    }
    let mut text = String::with_capacity(2 * block.text.len());
    let mut spans = Vec::with_capacity(block.spans.len());
    let mut at = 0;
    for span in &block.spans {
        text.push_str(&block.text[at..span.range.start]);
        let start = text.len();
        let words = &block.text[span.range.clone()];
        if span.look.code {
            text.push(LEFT_TO_RIGHT);
            text.push_str(&in_order(words));
            text.push(LEFT_TO_RIGHT);
        } else {
            text.push_str(words);
        }
        spans.push(Span {
            range: start..text.len(),
            look: span.look,
        });
        at = span.range.end;
    }
    text.push_str(&block.text[at..]);
    Cow::Owned(Block {
        text: text.into(),
        spans,
        ..block.clone()
    })
}

/// The looks of the parts of a block's text.
pub(super) fn runs(block: &Block, t: &Theme, cx: &App) -> Vec<TextRun> {
    let fonts = fonts(cx);
    let is_heading = matches!(block.kind, BlockKind::Heading(_));
    let color = if is_quoted(block) { fainter(t) } else { t.text };
    let text = fonts.ui.font(FontWeight::NORMAL);
    let code = block.spans.iter().any(|span| span.look.code);
    let code = code.then(|| fonts.mono.font(FontWeight::NORMAL));
    let run = |len: usize, look: Look| {
        let font = code.as_ref().filter(|_| look.code).unwrap_or(&text);
        let is_strong = look.strong || is_heading;
        TextRun {
            len,
            font: Font {
                weight: if is_strong {
                    FontWeight::BOLD
                } else {
                    FontWeight::NORMAL
                },
                style: if look.emphasis {
                    FontStyle::Italic
                } else {
                    FontStyle::Normal
                },
                ..font.clone()
            },
            color: if look.address { fainter(t) } else { color },
            background_color: look.code.then(|| behind_code(t)),
            underline: None,
            strikethrough: None,
        }
    };
    let mut runs = Vec::with_capacity(2 * block.spans.len() + 1);
    let mut at = 0;
    for span in &block.spans {
        runs.push(run(span.range.start.saturating_sub(at), Look::default()));
        runs.push(run(span.range.len(), span.look));
        at = span.range.end;
    }
    runs.push(run(block.text.len().saturating_sub(at), Look::default()));
    runs.retain(|run| run.len > 0);
    runs
}

/// The place of words beside the text, in letters of `size` over lines of the height `line`.
pub(super) fn words(size: f32, line: f32, m: Metrics, t: &Theme, cx: &App) -> Div {
    div()
        .font_family(fonts(cx).ui.name.clone())
        .text_size(m.px(size))
        .line_height(m.px(line))
        .text_color(fainter(t))
}

/// The line at the end of a text that is not shown to its end.
pub(super) fn end(id: SharedString, window: &Window, cx: &App) -> AnyElement {
    let (m, t) = (metrics(window, cx), crate::theme(cx));
    let (size, line) = sizes(&BlockKind::Paragraph);
    let says = labels(cx).rich_text.cut.clone();
    words(size, line, m, &t, cx)
        .automation_id(id)
        .accessible(Role::Paragraph, says.clone())
        .w_full()
        .pt(m.px(APART))
        .child(wrapped_text(says))
        .into_any_element()
}
