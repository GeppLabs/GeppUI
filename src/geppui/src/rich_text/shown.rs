//! A formatted text that is shown: its blocks, and what a person did in it.
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, ClipboardItem, EntityId, IntoElement, ParentElement, RenderOnce, SharedString,
    Styled, Task, Window, div,
};

use super::parts::{Extent, Lines, Part, first_of, keeps_lines, parts};
use super::sideways::Sideways;
use super::{Block, block, code, code_to_copy};
use crate::focus;

/// How long the control that copied a code says so.
pub(super) const COPIED: Duration = Duration::from_secs(2);

/// A formatted text that a program shows: the blocks that a [`crate::rich_text::Reader`] read, and what
/// a person did in it, such as which code is open. The program keeps it beside the text. A clone is the
/// same text.
///
/// Its parts are for a [`crate::flow`], in which a text of any length costs what is in view; a short
/// one is drawn whole by [`rich_text`]. A flow belongs in a cached view of its own: each step of a
/// code to the side draws the view that it is in again. What comes into view is laid out in that
/// frame, and a view full of the largest blocks is much of it: [`crate::FlowParts::render`] may leave
/// some for the next frame. The program gives it the blocks that changed ([`RichText::set_from`]) and
/// nothing else: what is open or scrolled to the side stays as the text grows, by the number of the
/// block that it begins with.
///
/// **What a person sees.** Code does not wrap: it is scrolled to the side, all its blocks together,
/// and a sign in a margin of its own says where a line goes on past an edge, or in the next line
/// because it is too long for one. Its words stand in the order in which they are copied, also those
/// that are written from the right. Of a code with more than 24 lines the first 24 show until a person
/// opens it. A copy is always of the whole of it, and is made by the press of its control alone. It
/// has the code of that moment: code that still grows does not say so, and the program says it when it
/// matters.
///
/// **What it does not say.** The marks of eight items, one in another, take about 295px with their
/// longest numbers: in a narrow column they can leave no room for the words. A line ends without a sign
/// where the system cannot draw a letter, and a paragraph that it cannot lay out has no mark.
///
/// **It looks like a text and not like the program.** It has no control but the two of a code, and no
/// colour of something that can be pressed. A program that asks something, such as for a permission,
/// asks it in a surface with a frame and a title of its own, which no text in here can have.
#[derive(Clone)]
pub struct RichText {
    pub(super) id: SharedString,
    pub(super) shown: Rc<RefCell<Shown>>,
}

/// What a [`RichText`] holds.
#[derive(Default)]
pub(super) struct Shown {
    pub(super) blocks: Vec<Block>,
    /// How large each block is, if its lines do not wrap.
    extents: Vec<Extent>,
    pub(super) parts: Vec<Part>,
    is_cut: bool,
    revision: u64,
    /// The codes and tables that were shown, by the block that each begins with.
    pub(super) codes: BTreeMap<usize, Code>,
}

/// What a person did in a code or a table.
#[derive(Default)]
pub(super) struct Code {
    pub(super) is_open: bool,
    pub(super) side: Rc<Sideways>,
    /// It was copied, until the time for saying so is over.
    pub(super) copied: Option<Task<()>>,
}

impl RichText {
    /// A text without a block. The ids of its parts begin with `id`, which no other element of the window
    /// may have.
    pub fn new(id: impl Into<SharedString>) -> Self {
        let shown = Rc::default();
        Self {
            id: id.into(),
            shown,
        }
    }

    /// Its blocks from the one at `first` on are these, and those before it stay as they are: `first` is
    /// what [`crate::rich_text::Reader::read`] said, or 0 for a text from its beginning.
    ///
    /// It reads the blocks that it is given, and goes once through the blocks of the code that the one
    /// before `first` is in. With nothing new it does nothing.
    pub fn set_from(&self, first: usize, blocks: impl IntoIterator<Item = Block>) {
        let mut shown = self.shown.borrow_mut();
        let first = first.min(shown.blocks.len());
        let mut blocks = blocks.into_iter().peekable();
        if first == shown.blocks.len() && blocks.peek().is_none() {
            return;
        }
        shown.blocks.truncate(first);
        shown.extents.truncate(first);
        for block in blocks {
            shown.extents.push(Extent::of(&block));
            shown.blocks.push(block);
        }
        shown.arrange(first);
    }

    /// Whether the text goes on beyond its last block: a line at the end says so
    /// ([`crate::rich_text::Reader::is_cut`]).
    pub fn set_cut(&self, is_cut: bool) {
        let mut shown = self.shown.borrow_mut();
        if shown.is_cut != is_cut {
            shown.is_cut = is_cut;
            let end = shown.blocks.len();
            shown.arrange(end);
        }
    }

    /// The number of its parts.
    pub fn count(&self) -> usize {
        self.shown.borrow().parts.len()
    }

    /// A number that grows when there are other parts, or one is taken to be higher or lower by lines of
    /// code ([`crate::FlowParts::revision`]), also when a person opens a code. A paragraph that only gets
    /// longer keeps it, and so does a text whose place is taken by one with the same parts: until such a
    /// part is drawn, a flow goes by the height that it knew.
    ///
    /// A flow with several texts adds their numbers up, with one of its own that grows when it has other
    /// texts.
    pub fn revision(&self) -> u64 {
        self.shown.borrow().revision
    }

    /// The key of a part among those of this text ([`crate::PartKey`]), which it keeps while the text
    /// grows. A program that has more than one text in a flow adds a number of its own for each.
    pub fn key(&self, part: usize) -> u32 {
        let shown = self.shown.borrow();
        let block = shown.parts.get(part).map(Part::block);
        block
            .and_then(|block| u32::try_from(block).ok())
            .unwrap_or(u32::MAX)
    }

    /// About how high a part is in a place this wide, both in CSS pixels
    /// ([`crate::FlowParts::height`]).
    pub fn height(&self, part: usize, width: f32) -> f32 {
        let shown = self.shown.borrow();
        match shown.parts.get(part) {
            Some(Part::Block(index)) => block::height(&shown.blocks, *index, width),
            Some(Part::Lines(lines)) => code::height(&shown.blocks, lines),
            Some(Part::End) => block::END,
            None => 0.0,
        }
    }

    /// The element of a part, as wide as its place, with the space above it. It is empty when there is no
    /// such part.
    pub fn render(&self, part: usize, window: &mut Window, cx: &mut App) -> AnyElement {
        let mut shown = self.shown.borrow_mut();
        let Some(part) = shown.parts.get(part).cloned() else {
            return div().into_any_element();
        };
        match part {
            Part::Block(index) => {
                let id = format!("{}-{index}", self.id);
                block::element(id.into(), &shown.blocks, index, window, cx)
            }
            Part::Lines(lines) => {
                let shown = &mut *shown;
                let code = shown.codes.entry(lines.first).or_default();
                code::element(self, &shown.blocks, lines, code, window, cx)
            }
            Part::End => block::end(format!("{}-end", self.id).into(), window, cx),
        }
    }

    /// The part in which a control has the keyboard, for [`crate::Flow::holds`]: without it the keyboard is
    /// lost when a person scrolls that control out of view. For several texts, ask
    /// [`crate::focus::focused`] once and each of them for [`RichText::part_of`].
    pub fn focused(&self, window: &Window, cx: &App) -> Option<usize> {
        self.part_of(&focus::focused(window, cx)?)
    }

    /// The part that the control with this id is in, if it is one of this text.
    pub fn part_of(&self, id: &str) -> Option<usize> {
        let (control, block) = id.strip_prefix(&*self.id)?.rsplit_once('-')?;
        let block = block.parse::<usize>().ok()?;
        let parts = &self.shown.borrow().parts;
        let first = parts.partition_point(|part| part.block() < block);
        let has_it = |part: &Part| match (control, part) {
            ("-copy" | "-lines", Part::Lines(lines)) => lines.block == block,
            // It is in the last part of its code.
            ("-fold", Part::Lines(lines)) => lines.first == block && lines.folds,
            _ => false,
        };
        let part = parts.get(first..)?.iter().position(has_it)?;
        Some(first + part)
    }

    /// Copies the whole of the code that begins at the block `first`, on a person's press, and says so
    /// for a while in `view`.
    pub(super) fn copy(&self, first: usize, view: EntityId, cx: &mut App) {
        let mut shown = self.shown.borrow_mut();
        let copy = code_to_copy(&shown.blocks, first);
        cx.write_to_clipboard(ClipboardItem::new_string(copy));
        let own = Rc::downgrade(&self.shown);
        let wait = cx.background_executor().timer(COPIED);
        let over = cx.spawn(async move |cx| {
            wait.await;
            let Some(shown) = own.upgrade() else { return };
            let code = |shown: &mut Shown| shown.codes.get_mut(&first)?.copied.take();
            let own = code(&mut shown.borrow_mut());
            cx.update(|cx| cx.notify(view));
            drop(own);
        });
        shown.codes.entry(first).or_default().copied = Some(over);
        cx.notify(view);
    }

    /// Shows all of the code that `lines` are the last shown ones of, or its first lines again. The
    /// keyboard goes on from where the rest begins when it was at the control.
    pub(super) fn open(&self, lines: &Lines, view: EntityId, window: &mut Window, cx: &mut App) {
        let fold = focus::handle(self.fold_id(lines), window, cx);
        let mut shown = self.shown.borrow_mut();
        let code = shown.codes.entry(lines.first).or_default();
        code.is_open = !code.is_open;
        let is_open = code.is_open;
        shown.arrange(lines.first);
        drop(shown);
        if is_open && fold.is_focused(window) {
            let rest = focus::handle(self.lines_id(lines), window, cx);
            window.focus(&rest, cx);
        }
        cx.notify(view);
    }

    pub(super) fn copy_id(&self, lines: &Lines) -> SharedString {
        format!("{}-copy-{}", self.id, lines.first).into()
    }

    pub(super) fn lines_id(&self, lines: &Lines) -> SharedString {
        format!("{}-lines-{}", self.id, lines.block).into()
    }

    pub(super) fn fold_id(&self, lines: &Lines) -> SharedString {
        format!("{}-fold-{}", self.id, lines.first).into()
    }
}

impl Shown {
    /// Makes the parts again of what the block at `changed` belongs to, and of all after it. Those before
    /// it are as they were.
    fn arrange(&mut self, changed: usize) {
        // What the block before belongs to may go on, or end sooner.
        let from = changed.checked_sub(1);
        let from = from.map_or(0, |before| first_of(&self.blocks, before));
        let kept = self.parts.partition_point(|part| part.block() < from);
        let old = self.parts.split_off(kept);
        let blocks = &self.blocks;
        self.codes.retain(|first, code| {
            if *first >= from {
                code.side.changes();
            }
            let block = blocks.get(*first);
            block.is_some_and(|block| block.goes_on.is_none() && keeps_lines(block))
        });
        let codes = &self.codes;
        let is_open = |first| codes.get(&first).is_some_and(|code: &Code| code.is_open);
        self.parts
            .extend(parts(blocks, &self.extents, from, is_open));
        if self.is_cut {
            self.parts.push(Part::End);
        }
        let new = &self.parts[kept..];
        let is_like = |(old, new): (&Part, &Part)| old.is_like(new);
        if old.len() != new.len() || !old.iter().zip(new).all(is_like) {
            self.revision += 1;
        }
    }
}

/// All of a text in a column; build it with [`rich_text`].
#[derive(gpui::IntoElement)]
pub struct WholeText(RichText);

/// All of `text` in a column, for one that is short. A long one belongs in a [`crate::flow`]: here every
/// part is made in each frame.
pub fn rich_text(text: &RichText) -> WholeText {
    WholeText(text.clone())
}

impl RenderOnce for WholeText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let parts = (0..self.0.count()).map(|part| self.0.render(part, window, cx));
        div().flex().flex_col().w_full().children(parts)
    }
}
