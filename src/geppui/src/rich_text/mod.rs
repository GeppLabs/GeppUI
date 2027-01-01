//! A formatted text as a list of blocks: paragraphs, headings, lists, quotations, code, tables and
//! rules, with emphasis, code and links inside a line. The text comes from outside, so
//!
//! - the time it takes grows with its length and no faster, and everything has a limit ([`limits`]);
//! - a character that nobody sees, that moves others or that would cover them is a mark, U+FFFD. What
//!   joins two letters or pictures, or says which look one has, is none there, nor is one U+200B or U+00AD
//!   alone between two letters of a text;
//! - no word of it is lost: what means nothing here is shown as it was written, such as the raw
//!   mark-up of a page;
//! - nothing in it acts: a link is its text and its whole address.
//!
//! The list is flat. A [`Block`] says which quotations and list items it is in ([`Block::inside`]),
//! so a column of parts can hold each block as a part of its own.
//!
//! A [`Reader`] reads a text that still grows: it is given the pieces as they come and reads the last
//! block alone again. The blocks are the same as those of the whole text.
//!
//! ```
//! use geppui::rich_text::{BlockKind, Reader};
//!
//! let mut reader = Reader::new();
//! reader.push("# Title\nSome *te");
//! assert_eq!(reader.read(), 0);
//! assert_eq!(&*reader.blocks()[1].text, "Some *te");
//! reader.push("xt*");
//! assert_eq!(reader.read(), 1);
//! assert_eq!(&*reader.blocks()[1].text, "Some text");
//! assert_eq!(reader.blocks()[0].kind, BlockKind::Heading(1));
//! ```
//!
//! A [`RichText`] draws the blocks, as parts of a [`crate::flow`] or, when they are few, in a column
//! ([`rich_text`]).
use std::ops::Range;
use std::sync::Arc;

use limits::{BLOCK_MAX, Room, TEXT_MAX, looked_at};
use lines::{LinePart, Lines};

pub(crate) use characters::{MARK, mark, mark_part};

mod address;
mod block;
mod characters;
mod code;
mod code_lines;
mod code_row;
mod colors;
mod inline;
mod labels;
mod languages;
pub mod limits;
mod lines;
mod parts;
mod shown;
mod sideways;
mod signs;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_code;
#[cfg(test)]
mod tests_colors;
#[cfg(test)]
mod tests_hostile;
#[cfg(test)]
mod tests_inline;
#[cfg(test)]
mod tests_lines;
#[cfg(test)]
mod tests_look;
#[cfg(test)]
mod tests_parts;
#[cfg(test)]
mod tests_pieces;
#[cfg(test)]
mod tests_row;
#[cfg(test)]
mod tests_shown;
#[cfg(test)]
mod tests_tab;

pub use labels::RichTextLabels;
pub use shown::{RichText, WholeText, rich_text};

/// A part of a text that stands on lines of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    /// What it is.
    pub kind: BlockKind,
    /// The quotations and list items it is in, from the outermost in; at most
    /// [`limits::DEPTH_MAX`].
    pub inside: Vec<Level>,
    /// It is the rest of the block before it, which was too long for one, and how the two are joined.
    pub goes_on: Option<GoesOn>,
    /// Its text as it is to be drawn, the lines parted by a line feed. The signs that did something
    /// are not in it. A tab is as it was.
    pub text: Arc<str>,
    /// The parts of `text`, in bytes, that have a look of their own, in order and none over another.
    pub spans: Vec<Span>,
}

/// What a [`Block`] is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BlockKind {
    /// Lines of text. A line break is where the text has one.
    Paragraph,
    /// The title of a part, from the first level to the sixth.
    Heading(u8),
    /// Code, and the name of its language if that is known here. The name is never a word of the
    /// text: a line that says anything else is a paragraph before the code.
    Code(Option<&'static str>),
    /// A table, as it was written.
    Table,
    /// A line between two parts. It has no text.
    Rule,
}

/// Something that holds blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// A quotation.
    Quote,
    /// An item of a list, with its mark if this is the first block in it.
    Item(Option<Mark>),
}

/// What stands before an item of a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// Any sign that is no number.
    Bullet,
    /// The number of the item: the one that it was written with, or one more than the item before it
    /// when both were written with the same.
    Number(u32),
}

/// How a block is joined with the one before it, of which it is the rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GoesOn {
    /// It goes on in the same line.
    SameLine,
    /// It begins with the next line.
    NextLine,
}

/// A part of the text of a [`Block`] with a look of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    /// Where it is in the text, in bytes.
    pub range: Range<usize>,
    /// How it looks.
    pub look: Look,
}

/// How a part of a text looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    /// Strong, by two signs.
    pub strong: bool,
    /// Emphasized, by one sign.
    pub emphasis: bool,
    /// Code in a line.
    pub code: bool,
    /// The address of a link, whole. What is no plain letter, digit or sign is written as its bytes.
    pub address: bool,
}

/// Reads a text that comes in pieces.
#[derive(Clone, Debug, Default)]
pub struct Reader {
    blocks: Vec<Block>,
    /// How many of them no more text can change.
    ended: usize,
    lines: Lines,
    /// What came and is in no line that ended.
    rest: Rest,
    /// The bytes that were taken.
    taken: usize,
    /// Something came that was not read.
    changed: bool,
    /// The text was longer than what is taken.
    cut: bool,
    /// The end of the text has more blocks than are read.
    end_full: bool,
}

impl Reader {
    /// A reader of an empty text.
    pub fn new() -> Self {
        Self::default()
    }

    /// A reader of an empty text all of which will be code, in the `language` that a word after a fence
    /// would say; one that is not known here is none. Nothing in the text ends the code, as a longer fence
    /// would end one that a program put around it. A copy of the text is [`code_to_copy`] of its first
    /// block.
    pub fn code(language: &str) -> Self {
        let language = match languages::said(language) {
            languages::Said::Language(name) => Some(name),
            _ => None,
        };
        Self {
            lines: Lines::code(language),
            ..Self::default()
        }
    }

    /// Takes `piece`, the next one of the text. It is only stored: [`Reader::read`] reads it.
    pub fn push(&mut self, piece: &str) {
        if self.cut {
            return;
        }
        let taken = &piece[..piece.floor_char_boundary(TEXT_MAX - self.taken)];
        self.cut = taken.len() < piece.len();
        self.taken += taken.len();
        self.rest.text.push_str(taken);
        self.changed |= !taken.is_empty();
    }

    /// Reads what came since the last call. Gives the index of the first block that is new or may have
    /// changed; those before it are as they were. It costs what came, the last block and the last line,
    /// so call it before the text is drawn and not for each piece.
    pub fn read(&mut self) -> usize {
        if !std::mem::take(&mut self.changed) {
            return self.blocks.len();
        }
        let first = self.ended;
        self.blocks.truncate(first);
        while let Some((line, part)) = self.rest.next() {
            self.lines.read(line, part, &mut self.blocks);
        }
        self.cut |= self.lines.full;
        self.ended = self.blocks.len();
        // The end of the text may change yet, so it is read on a copy.
        let mut end = self.lines.clone();
        if let Some((line, part)) = self.rest.last() {
            end.read(line, part, &mut self.blocks);
        }
        end.end_leaf(&mut self.blocks);
        self.end_full = end.full;
        first
    }

    /// The blocks of what was read.
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// Whether the text goes on after the last block, because it is longer than what is read of one
    /// ([`limits::TEXT_MAX`], [`limits::BLOCKS_MAX`]).
    pub fn is_cut(&self) -> bool {
        self.cut || self.end_full
    }
}

/// The code of `blocks` that the block at `index` is a part of, for a copy: whole, joined as it was,
/// and with no line feed at its end, so that a terminal does not run it by itself. It is empty if
/// that block is no code.
pub fn code_to_copy(blocks: &[Block], index: usize) -> String {
    let is_code = |block: &&Block| matches!(block.kind, BlockKind::Code(_));
    let Some(_) = blocks.get(index).filter(is_code) else {
        return String::new();
    };
    let is_first = |block: &Block| block.goes_on.is_none();
    let first = blocks[..=index].iter().rposition(is_first).unwrap_or(index);
    let mut code = String::from(&*blocks[first].text);
    for block in &blocks[first + 1..] {
        match block.goes_on {
            None => break,
            Some(GoesOn::SameLine) => {}
            Some(GoesOn::NextLine) => code.push('\n'),
        }
        code.push_str(&block.text);
    }
    without_end(code)
}

/// `text` for a copy: as it was written, with its signs, but with the same marks as its blocks have
/// and no longer than they are, so that nothing is copied that is not shown. It has no line feed at
/// its end. It costs as much as to read the text.
pub fn text_to_copy(text: &str) -> String {
    let mut reader = Reader::new();
    reader.push(text);
    let mut copy = String::with_capacity(reader.taken);
    let Reader {
        lines,
        rest,
        blocks,
        ..
    } = &mut reader;
    lines.blanks = Some(Vec::new());
    let mut add = |line: &str, part: LinePart| {
        let code = lines.read(line, part, blocks);
        if lines.full {
            return;
        }
        if !part.rest {
            copy.push('\n');
        }
        mark_part(line, 0..line.len(), part.grows, code, &mut copy);
    };
    while let Some((line, part)) = rest.next() {
        add(line, part);
    }
    if let Some((line, part)) = rest.last() {
        add(line, part);
    }
    lines.end_leaf(blocks);
    let mut in_code = lines.blanks.take().unwrap_or_default().into_iter();
    if in_code.as_slice().contains(&true) {
        let marked = copy.chars().map(|c| {
            if characters::no_code(c) && in_code.next() == Some(true) {
                characters::MARK
            } else {
                c
            }
        });
        copy = marked.collect();
    }
    // Each line has its line feed before it here.
    if copy.starts_with('\n') {
        copy.remove(0);
    }
    without_end(copy)
}

/// `text` without the line feeds at its end.
fn without_end(mut text: String) -> String {
    text.truncate(text.trim_end_matches('\n').len());
    text
}

/// What came of a text and was not read for good: the end of it, up to the last line.
#[derive(Clone, Debug, Default)]
struct Rest {
    text: String,
    /// Where the next line begins.
    at: usize,
    /// It is the rest of a line that was too long for one block.
    within: bool,
}

impl Rest {
    /// The next line that ended, without its end, or the next part of a line that is longer than a
    /// block. Where such a line is cut depends on its first letters alone, and so not on the pieces that
    /// it came in: after a space or a sign that ends a part of a sentence, in the second half of them, or
    /// else at a letter.
    fn next(&mut self) -> Option<(&str, LinePart)> {
        let (from, rest) = (self.at, self.within);
        let text = &self.text[from..];
        let mut room = Room::default();
        let end = text.char_indices().find(|(_, letter)| {
            room.add(characters::largest(*letter));
            *letter == '\n' || room.taken() > BLOCK_MAX
        });
        looked_at(end.map_or(text.len(), |(end, _)| end));
        if let Some((end, '\n')) = end {
            self.within = false;
            self.at += end + 1;
            let part = LinePart {
                rest,
                goes_on: false,
                grows: false,
            };
            return Some((without_return(&self.text[from..from + end]), part));
        }
        let Some((end, _)) = end else {
            self.text.drain(..from);
            self.text.shrink_to(2 * BLOCK_MAX);
            self.at = 0;
            return None;
        };
        let first = &text[..end];
        let last = first.char_indices().rfind(|(_, letter)| parts(*letter));
        let last = last.filter(|(at, _)| *at >= end / 2);
        let end = last.map_or(end, |(at, letter)| at + letter.len_utf8());
        self.within = true;
        self.at += end;
        let part = LinePart {
            rest,
            goes_on: true,
            grows: false,
        };
        Some((&self.text[from..from + end], part))
    }

    /// The last line, which may go on when more of the text comes.
    fn last(&self) -> Option<(&str, LinePart)> {
        let part = LinePart {
            rest: self.within,
            goes_on: false,
            grows: true,
        };
        let text = &self.text[self.at..];
        (!text.is_empty()).then(|| (without_return(text), part))
    }
}

/// Whether a line may be cut after `letter`: a space, or one of the signs that stand for it where words
/// have none between them.
fn parts(letter: char) -> bool {
    matches!(letter, ' ' | '\u{3001}' | '\u{3002}' | '\u{ff0c}')
}

/// `line` without the U+000D before its end.
fn without_return(line: &str) -> &str {
    line.strip_suffix('\r').unwrap_or(line)
}
