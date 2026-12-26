//! What a line adds to the blocks: what it stands in, and what it begins or goes on with.
use super::characters::mark;
use super::languages::{self, Said};
use super::limits::{BLOCK_MAX, BLOCKS_MAX, CODE_LINES, DEPTH_MAX};
use super::signs::{self, Fence};
use super::{Block, BlockKind, GoesOn, Level, Mark, inline};

/// Which part of a line of the text is read: one that is longer than a block comes in parts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct LinePart {
    /// It is not the first part.
    pub(super) rest: bool,
    /// Another part comes after it.
    pub(super) goes_on: bool,
}

/// What the lines before said. It is small, so the last line of a text that still grows is read on
/// a copy of it.
#[derive(Clone, Debug, Default)]
pub(super) struct Lines {
    levels: Vec<Open>,
    leaf: Option<Leaf>,
    /// There are as many blocks as a text may have, and something more came.
    pub(super) full: bool,
}

/// A quotation or a list item that a line may still belong to.
#[derive(Clone, Debug)]
enum Open {
    Quote,
    Item {
        /// How far in a line stands that belongs to it.
        indentation: usize,
        number: Option<Number>,
        /// Its mark, until its first block has it.
        mark: Option<Mark>,
    },
}

/// The number of an item, as it was written and as it is shown.
#[derive(Clone, Copy, Debug)]
struct Number {
    written: u32,
    shown: u32,
}

/// The block that the next line may still add to.
#[derive(Clone, Debug)]
struct Leaf {
    kind: BlockKind,
    /// The fence of code.
    fence: Option<Fence>,
    inside: Vec<Level>,
    goes_on: Option<GoesOn>,
    text: String,
    lines: usize,
}

impl Lines {
    /// Reads `line`, or a part of one, without its line feed. Gives whether it is code, in which
    /// other characters are shown than in a text.
    pub(super) fn read(&mut self, line: &str, part: LinePart, blocks: &mut Vec<Block>) -> bool {
        if self.full {
            return false;
        }
        let mut text = String::with_capacity(line.len());
        mark(line, false, &mut text);
        if part.rest {
            return self.rest_of_line(&text, blocks);
        }
        if let Some(fence) = self.leaf.as_ref().and_then(|leaf| leaf.fence) {
            match self.within_code(&text) {
                Ok(code) if !part.goes_on && fence.ends_at(code) => {
                    self.end_leaf(blocks);
                    return false;
                }
                Ok(code) => {
                    self.add(signs::unindented(code, fence.indentation), blocks);
                    return true;
                }
                Err(depth) => {
                    self.end_leaf(blocks);
                    self.levels.truncate(depth);
                }
            }
        }
        self.text(&text, part.goes_on, blocks);
        false
    }

    /// Ends the block that was still open.
    pub(super) fn end_leaf(&mut self, blocks: &mut Vec<Block>) {
        let Some(leaf) = self.leaf.take() else { return };
        let (text, spans) = match leaf.kind {
            BlockKind::Paragraph | BlockKind::Heading(_) => inline::read(&leaf.text),
            _ => (leaf.text, Vec::new()),
        };
        blocks.push(Block {
            kind: leaf.kind,
            inside: leaf.inside,
            goes_on: leaf.goes_on,
            text: text.into(),
            spans,
        });
    }

    /// Adds the rest of a line that was too long for one block. No sign is looked for in it.
    fn rest_of_line(&mut self, text: &str, blocks: &mut Vec<Block>) -> bool {
        match &self.leaf {
            _ if text.is_empty() => {}
            Some(_) => self.go_on(GoesOn::SameLine, text, blocks),
            // Nothing but white space came before.
            None => self.begin(BlockKind::Paragraph, text, blocks),
        }
        self.leaf.as_ref().is_some_and(|leaf| leaf.fence.is_some())
    }

    /// What of `line` is in the code that is open: without the signs of what the code stands in. An
    /// item holds its code whatever the indentation; a quotation ends with the first line that has no
    /// sign of it, and so does the code: then this gives how many levels are left.
    fn within_code<'a>(&self, line: &'a str) -> Result<&'a str, usize> {
        let mut rest = line;
        for (depth, level) in self.levels.iter().enumerate() {
            rest = match level {
                Open::Quote => signs::quoted(rest).ok_or(depth)?,
                Open::Item { indentation, .. } => signs::unindented(rest, *indentation),
            };
        }
        Ok(rest)
    }

    /// How many of the levels hold `line`, and what is left of it in them.
    fn walk<'a>(&self, line: &'a str) -> (usize, &'a str) {
        let mut rest = line;
        for (depth, level) in self.levels.iter().enumerate() {
            let within = match level {
                Open::Quote => signs::quoted(rest),
                Open::Item { .. } if signs::is_blank(rest) => Some(rest),
                Open::Item { indentation, .. } => (signs::indentation(rest) >= *indentation)
                    .then(|| signs::unindented(rest, *indentation)),
            };
            let Some(within) = within else {
                return (depth, rest);
            };
            rest = within;
        }
        (self.levels.len(), rest)
    }

    /// Reads a line that is in no code. `goes_on` says that it is the first part of a longer one,
    /// which is no fence and no rule.
    fn text(&mut self, line: &str, goes_on: bool, blocks: &mut Vec<Block>) {
        let (depth, rest) = self.walk(line);
        if signs::is_blank(rest) {
            self.end_leaf(blocks);
            self.levels.truncate(depth);
            return;
        }
        match self.leaf.as_ref().map(|leaf| &leaf.kind) {
            Some(BlockKind::Paragraph) if !self.begins(rest, depth, goes_on) => {
                self.add(paragraph(rest), blocks);
                return;
            }
            Some(BlockKind::Table) if depth == self.levels.len() && signs::is_table(rest) => {
                self.add(signs::trimmed(rest), blocks);
                return;
            }
            _ => {}
        }
        self.end_leaf(blocks);
        let before = match self.levels.get(depth) {
            Some(Open::Item { number, .. }) => *number,
            _ => None,
        };
        self.levels.truncate(depth);
        self.block(rest, before, goes_on, blocks);
    }

    /// Whether `rest` begins something new after a line of a paragraph, instead of going on with it.
    fn begins(&self, rest: &str, depth: usize, goes_on: bool) -> bool {
        if !goes_on && (Fence::of(rest).is_some() || signs::is_rule(rest)) {
            return true;
        }
        if signs::heading(rest).is_some() || signs::is_table(rest) {
            return true;
        }
        if depth >= DEPTH_MAX {
            return false;
        }
        if signs::quoted(rest).is_some() {
            return true;
        }
        // After another item anything that can be one is. After a text it says something, and a number
        // is seldom one: only the first can be.
        let after_item = |numbered: bool| match self.levels.get(depth) {
            Some(Open::Item { number, .. }) => number.is_some() || !numbered,
            _ => false,
        };
        match signs::item(rest) {
            Some((Mark::Bullet, text)) => after_item(false) || !signs::is_blank(text),
            Some((Mark::Number(number), text)) => {
                after_item(true) || (number == 1 && !signs::is_blank(text))
            }
            None => false,
        }
    }

    /// Reads the quotations and items that begin on a line, and the block after them. `before` is the
    /// number of the item that ended with this line.
    fn block(
        &mut self,
        line: &str,
        mut before: Option<Number>,
        goes_on: bool,
        blocks: &mut Vec<Block>,
    ) {
        let mut rest = line;
        loop {
            if !goes_on {
                if let Some((fence, info)) = Fence::of(rest) {
                    return self.fence(rest, fence, info, blocks);
                }
                if signs::is_rule(rest) {
                    self.begin(BlockKind::Rule, "", blocks);
                    return self.end_leaf(blocks);
                }
            }
            if self.levels.len() >= DEPTH_MAX {
                break;
            }
            if let Some(quoted) = signs::quoted(rest) {
                self.levels.push(Open::Quote);
                rest = quoted;
                if signs::is_blank(rest) {
                    return;
                }
            } else if let Some((mark, text)) = signs::item(rest) {
                let indentation = signs::indentation(rest) + 2;
                self.levels.push(item(mark, indentation, before));
                rest = text;
                if signs::is_blank(rest) {
                    // Its mark is shown, and the next line may be its text.
                    return self.open(BlockKind::Paragraph, None, blocks);
                }
            } else {
                break;
            }
            before = None;
        }
        if let Some((level, text)) = signs::heading(rest) {
            self.begin(BlockKind::Heading(level), text, blocks);
            if !goes_on {
                self.end_leaf(blocks);
            }
        } else if signs::is_table(rest) {
            self.begin(BlockKind::Table, signs::trimmed(rest), blocks);
        } else {
            self.begin(BlockKind::Paragraph, paragraph(rest), blocks);
        }
    }

    /// Begins code. When its first line says more than a language that is known here, the line is shown
    /// above it, as it was written: a copy of the text has it, and nobody would have seen it.
    fn fence(&mut self, line: &str, fence: Fence, info: &str, blocks: &mut Vec<Block>) {
        let (language, is_shown) = match languages::said(info) {
            Said::Language(name) => (Some(name), true),
            Said::Plain => (None, true),
            Said::Unknown => {
                let first = info.split_whitespace().next().unwrap_or_default();
                match languages::said(first) {
                    Said::Language(name) => (Some(name), false),
                    _ => (None, false),
                }
            }
        };
        if !is_shown {
            if !self.has_room(blocks) {
                return;
            }
            let inside = self.inside();
            blocks.push(Block {
                kind: BlockKind::Paragraph,
                inside,
                goes_on: None,
                text: signs::trimmed(line).into(),
                spans: Vec::new(),
            });
        }
        self.open(BlockKind::Code(language), Some(fence), blocks);
    }

    /// Whether there may be one more block.
    fn has_room(&mut self, blocks: &[Block]) -> bool {
        self.full |= blocks.len() >= BLOCKS_MAX;
        !self.full
    }

    /// What a block that begins now stands in. The first one of an item has its mark.
    fn inside(&mut self) -> Vec<Level> {
        let level = |open: &mut Open| match open {
            Open::Quote => Level::Quote,
            Open::Item { mark, .. } => Level::Item(mark.take()),
        };
        self.levels.iter_mut().map(level).collect()
    }

    /// Begins a block with no line yet.
    fn open(&mut self, kind: BlockKind, fence: Option<Fence>, blocks: &[Block]) {
        if !self.has_room(blocks) {
            return;
        }
        let inside = self.inside();
        self.leaf = Some(Leaf {
            kind,
            fence,
            inside,
            goes_on: None,
            text: String::new(),
            lines: 0,
        });
    }

    fn begin(&mut self, kind: BlockKind, text: &str, blocks: &mut Vec<Block>) {
        self.open(kind, None, blocks);
        self.add(text, blocks);
    }

    /// Adds a line to the block that is open, or to another one that goes on with it.
    fn add(&mut self, line: &str, blocks: &mut Vec<Block>) {
        let Some(leaf) = &mut self.leaf else { return };
        let long = leaf.text.len() + line.len() >= BLOCK_MAX;
        if leaf.lines > 0 && (long || (leaf.fence.is_some() && leaf.lines >= CODE_LINES)) {
            return self.go_on(GoesOn::NextLine, line, blocks);
        }
        if leaf.lines > 0 {
            leaf.text.push('\n');
        }
        leaf.lines += 1;
        push(line, leaf);
    }

    /// Ends the block that is open and goes on in another one of the same kind with `line`.
    fn go_on(&mut self, how: GoesOn, line: &str, blocks: &mut Vec<Block>) {
        let Some(leaf) = &self.leaf else { return };
        let (kind, fence) = (leaf.kind.clone(), leaf.fence);
        let inside = leaf.inside.iter().map(|level| match level {
            Level::Quote => Level::Quote,
            Level::Item(_) => Level::Item(None),
        });
        let inside = inside.collect();
        self.end_leaf(blocks);
        if !self.has_room(blocks) {
            return;
        }
        let mut leaf = Leaf {
            kind,
            fence,
            inside,
            goes_on: Some(how),
            text: String::new(),
            lines: 1,
        };
        push(line, &mut leaf);
        self.leaf = Some(leaf);
    }
}

/// Adds `line` to the text of `leaf`. In code a joiner is a mark too.
fn push(line: &str, leaf: &mut Leaf) {
    match leaf.fence {
        Some(_) => mark(line, true, &mut leaf.text),
        None => leaf.text.push_str(line),
    }
}

/// The item that `mark` begins. It has the number that it was written with, or one more than the
/// item `before` when both were written with the same.
fn item(mark: Mark, indentation: usize, before: Option<Number>) -> Open {
    let number = match mark {
        Mark::Bullet => None,
        Mark::Number(written) => {
            let shown = match before {
                Some(before) if before.written == written => before.shown.saturating_add(1),
                _ => written,
            };
            Some(Number { written, shown })
        }
    };
    let mark = number.map_or(Mark::Bullet, |number| Mark::Number(number.shown));
    Open::Item {
        indentation,
        number,
        mark: Some(mark),
    }
}

/// A line of a paragraph: up to three columns before it go, and what stands further in keeps them.
fn paragraph(line: &str) -> &str {
    if signs::indentation(line) < 4 {
        signs::trimmed(line)
    } else {
        line
    }
}
