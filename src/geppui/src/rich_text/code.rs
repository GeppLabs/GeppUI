//! How code and a table are drawn: the name of the language and the copy above the lines, the bar and the
//! control that shows the rest below.
use gpui::{
    AnyElement, App, Axis, BoxShadow, Div, EntityId, InteractiveElement, IntoElement,
    ParentElement, Role, SharedString, Styled, Window, div, prelude::FluentBuilder, px,
};

use super::block::{above, fainter, placed, words};
use super::code_lines::{MARGIN, ROW, Source, code_lines};
use super::labels::{code_name, counted};
use super::parts::{FOLDED, Lines};
use super::shown::{Code, RichText, language};
use super::{Block, BlockKind};
use crate::editor::syntax::LineState;
use crate::focus::ControlFocus;
use crate::scroll::on_scroll_keys;
use crate::{
    Accessible, Announce, AutomationId, FocusRing, Metrics, ScrollbarStyle, Theme, focus, icon,
    icon_button, labels, metrics, pressable, scrollbar, theme,
};

/// The height of the line with the language, that of the control that shows the rest, and the space
/// that is left for the bar.
const HEAD: f32 = 32.0;
const FOLD: f32 = 32.0;
const BAR: f32 = 12.0;

/// Whether these are the lines above which the copy is.
fn has_head(block: &Block, lines: &Lines) -> bool {
    lines.is_first() && block.kind != BlockKind::Table
}

/// About how high a part of a code is.
pub(super) fn height(blocks: &[Block], lines: &Lines) -> f32 {
    let extras = [
        (has_head(&blocks[lines.block], lines), HEAD),
        (lines.is_last, BAR),
        (lines.folds, FOLD),
    ];
    let extras = extras.iter().filter(|(has, _)| *has);
    let extras: f32 = extras.map(|(_, height)| height).sum();
    above(blocks, lines.block) + lines.rows as f32 * ROW + extras
}

/// A part of a code, or of a table, in the frame that it is drawn in.
struct Shows<'a> {
    text: &'a RichText,
    block: &'a Block,
    lines: Lines,
    /// How the reading of the block begins, for the colours.
    start: LineState,
    code: &'a Code,
    view: EntityId,
    m: Metrics,
    t: Theme,
}

/// The element of `lines`, which are of one of `blocks` whose reading begins with `start`. In `code` is
/// what a person did in it.
pub(super) fn element(
    text: &RichText,
    blocks: &[Block],
    (lines, start): (Lines, LineState),
    code: &Code,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let (block, view) = (lines.block, window.current_view());
    let (m, t) = (metrics(window, cx), theme(cx));
    let shows = Shows {
        text,
        block: &blocks[block],
        lines,
        start,
        code,
        view,
        m,
        t,
    };
    let element = shows.element(window, cx);
    placed(blocks, block, element, window, cx).into_any_element()
}

impl Shows<'_> {
    fn element(&self, window: &mut Window, cx: &mut App) -> Div {
        let lines = &self.lines;
        let is_code = self.block.kind != BlockKind::Table;
        let radius = self.m.px(if is_code { 8.0 } else { 0.0 });
        let head = has_head(self.block, lines).then(|| self.head(window, cx));
        div()
            .w_full()
            .when(is_code, |el| el.bg(self.t.input))
            .when(lines.is_first(), |el| el.rounded_t(radius))
            .when(lines.is_last, |el| el.rounded_b(radius))
            .children(head)
            .child(self.rows(window, cx))
            .children(lines.folds.then(|| self.fold(window, cx)))
    }

    /// The keyboard of the control with this id, at which Tab stops if the text lets it.
    fn focus(&self, id: &SharedString, window: &Window, cx: &mut App) -> ControlFocus {
        let own = ControlFocus::from(focus::handle(id.clone(), window, cx));
        own.tab_stop(self.text.tab.get())
    }

    /// The name of the language, if the text says one.
    fn language(&self) -> Option<&'static str> {
        match self.block.kind {
            BlockKind::Code(language) => language,
            _ => None,
        }
    }

    /// The name of the language, or that it is code, and the control that copies it.
    fn head(&self, window: &Window, cx: &mut App) -> Div {
        let id = self.text.copy_id(&self.lines);
        let own = self.focus(&id, window, cx);
        let (m, says) = (self.m, &labels(cx).rich_text);
        let label = match self.lines.whole.lines {
            lines if lines > FOLDED => counted(&says.copy_all, lines),
            _ => says.copy.clone(),
        };
        // It is said when it comes, and shows nothing: the sign on the control does.
        let said = self.code.copied.as_ref().map(|_| {
            let said = div().automation_id(format!("{id}-said")).absolute();
            Announce::Status.say(said, says.copied.clone())
        });
        let sign = said.as_ref().map_or("document-duplicate", |_| "check");
        let (text, first, view) = (self.text.clone(), self.lines.first, self.view);
        let copy = icon_button(id, sign)
            .label(label)
            .size(24.0, 16.0)
            .radius(6.0)
            .color(fainter(&self.t))
            .focus(own)
            .on_click(move |_, _, cx| text.copy(first, view, cx));
        let language = self.language().map(SharedString::new_static);
        let language = language.unwrap_or_else(|| says.code.clone());
        words(12.0, 18.0, m, &self.t, cx)
            .flex()
            .items_center()
            .justify_between()
            .h(m.px(HEAD))
            .pl(m.px(MARGIN))
            .pr(m.px(4.0))
            .child(div().min_w_0().truncate().child(language))
            .children(self.lines.copies.then_some(copy))
            .children(said)
    }

    /// The lines, which the keyboard scrolls to the side when one does not fit, and the bar under the
    /// last of them.
    fn rows(&self, window: &mut Window, cx: &mut App) -> AnyElement {
        let (m, block, lines, side) = (self.m, self.block, &self.lines, &self.code.side);
        let says = &labels(cx).rich_text;
        let name = match block.kind {
            BlockKind::Table => says.table.clone(),
            _ => code_name(says, self.language()),
        };
        let id = self.text.lines_id(lines);
        let scrolls = lines.is_last && side.overflows();
        let own = self.focus(&id, window, cx).tracked();
        let bar = lines.is_last.then(|| {
            let (id, style) = (format!("{id}-bar"), ScrollbarStyle::thin(&self.t));
            let bar = scrollbar(id, side.clone(), Axis::Horizontal, style);
            // Over the place of the lines, whose width is that of what the bar moves.
            div().absolute().inset_0().mx(m.px(MARGIN)).child(bar)
        });
        let source = Source {
            lines,
            text: &block.text,
            language: language(block),
            start: self.start,
        };
        let (shown, rows) = code_lines(id.clone(), &source, side, scrolls, window, cx);
        // A press on what does not scroll leaves the keyboard where it is.
        let hears = scrolls || own.is_focused(window);
        div()
            .automation_id(id)
            .accessible(Role::Group, name)
            .accessible_value(shown)
            .relative()
            .w_full()
            .when(lines.is_last, |el| el.pb(m.px(BAR)))
            .when(hears, |el| {
                let ring = BoxShadow::new(px(0.0), px(0.0), self.t.ring).spread_radius(px(2.0));
                let el = focus::track(el, &own, window).focus_visible(|el| el.shadow(vec![ring]));
                on_scroll_keys(el, &own, side.clone(), f32::from(m.px(40.0)), self.view)
            })
            .child(rows)
            .children(bar)
            .into_any_element()
    }

    /// The control that shows the rest of the code, or its first lines again.
    fn fold(&self, window: &mut Window, cx: &mut App) -> AnyElement {
        let (m, is_open, hover) = (self.m, self.code.is_open, self.t.control_hover);
        let id = self.text.fold_id(&self.lines);
        let own_focus = self.focus(&id, window, cx);
        let says = &labels(cx).rich_text;
        let (label, turns) = if is_open {
            (counted(&says.show_fewer, FOLDED), 1.0)
        } else {
            (counted(&says.show_all, self.lines.whole.lines), 0.0)
        };
        let sign = icon("chevron-down", m).size(14.0).color(fainter(&self.t));
        let (text, own, view) = (self.text.clone(), self.lines.clone(), self.view);
        pressable(id)
            .focus(Some(own_focus))
            .name(label.clone())
            .expanded(Some(is_open))
            .ring(FocusRing::Fixed(2.0))
            .hover_style(move |style| style.bg(hover))
            .on_click(move |_, window, cx| text.open(&own, view, window, cx))
            .w_full()
            .rounded_b(m.px(8.0))
            .child(
                words(12.0, 18.0, m, &self.t, cx)
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(m.px(6.0))
                    .h(m.px(FOLD))
                    .child(label)
                    .child(sign.rotate_half_turns(turns)),
            )
            .build(window, cx)
            .0
            .into_any_element()
    }
}
