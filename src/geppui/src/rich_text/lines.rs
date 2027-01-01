//! What a line adds to the blocks: what it stands in, and what it begins or goes on with.
use super::characters::{MARK, joiner, mark, mark_part, no_code};
use super::languages::{self, Said};
use super::limits::{BLOCK_LINES, BLOCK_MAX, BLOCKS_MAX, DEPTH_MAX, Room, looked_at};
use super::signs::{self, Fence};
use super::{Block, BlockKind, GoesOn, Level, Mark, inline};

/// Which part of a line of the text is read: one that is longer than a block comes in parts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct LinePart {
    /// It is not the first part.
    pub(super) rest: bool,
    /// Another part comes after it.
    pub(super) goes_on: bool,
    /// Nothing of the text came after it yet.
    pub(super) grows: bool,
}

/// What the lines before said. It is small, so the last line of a text that still grows is read on
/// a copy of it.
#[derive(Clone, Debug, Default)]
pub(super) struct Lines {
    levels: Vec<Open>,
    leaf: Option<Leaf>,
    /// There are as many blocks as a text may have, and something more came.
    pub(super) full: bool,
    /// For a copy of the text, and none otherwise: whether each character that is a mark in code
    /// ([`no_code`]), of those that are in no block of code, is in a code between backticks.
    pub(super) blanks: Option<Vec<bool>>,
    /// Which of them is the first of the line that is read.
    first_blank: usize,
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
    /// How much of the room of a block its lines take.
    room: Room,
    lines: usize,
    /// Which one of [`Lines::blanks`] is its first.
    first_blank: usize,
}

impl Lines {
    /// Of a text that is code from its first line to its last.
    pub(super) fn code(language: Option<&'static str>) -> Self {
        let mut lines = Self::default();
        lines.open(BlockKind::Code(language), Some(Fence::ENDLESS), &[]);
        lines
    }

    /// Reads `line`, or a part of one, without its line feed. Gives whether it is code, in which
    /// other characters are shown than in a text.
    pub(super) fn read(&mut self, line: &str, part: LinePart, blocks: &mut Vec<Block>) -> bool {
        if self.full {
            return false;
        }
        let mut text = String::with_capacity(line.len());
        mark_part(line, 0..line.len(), part.grows, false, &mut text);
        if let Some(blanks) = &mut self.blanks {
            self.first_blank = blanks.len();
            blanks.extend(text.chars().filter(|c| no_code(*c)).map(|_| false));
        }
        let code = self.marked(&text, part, blocks);
        if let Some(blanks) = self.blanks.as_mut().filter(|_| code) {
            blanks.truncate(self.first_blank);
        }
        code
    }

    /// Reads `text`, a line that has its marks.
    fn marked(&mut self, text: &str, part: LinePart, blocks: &mut Vec<Block>) -> bool {
        if part.rest {
            return self.rest_of_line(text, blocks);
        }
        if let Some(fence) = self.leaf.as_ref().and_then(|leaf| leaf.fence) {
            match self.within_code(text) {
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
        self.text(text, part.goes_on, blocks);
        false
    }

    /// Ends the block that was still open.
    pub(super) fn end_leaf(&mut self, blocks: &mut Vec<Block>) {
        let Some(mut leaf) = self.leaf.take() else {
            return;
        };
        if leaf.fence.is_none() {
            self.mark_codes(&mut leaf);
        }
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

    /// In a code between backticks what [`no_code`] has is a mark, as it is in a block of code. No sign is
    /// read as another one for that. All that a line has of it is in its text.
    fn mark_codes(&mut self, leaf: &mut Leaf) {
        looked_at(leaf.text.len());
        if !leaf.text.contains(no_code) {
            return;
        }
        // A row of a table stands by itself, and so do its backticks.
        let rows = match leaf.kind {
            BlockKind::Table => leaf.text.split('\n').collect(),
            _ => vec![&*leaf.text],
        };
        let mut codes = Vec::new();
        let mut begins = 0;
        for row in rows {
            let own = inline::codes(row).into_iter();
            codes.extend(own.map(|code| begins + code.start..begins + code.end));
            begins += row.len() + 1;
        }
        let blanks = self.blanks.as_mut();
        let blanks = blanks.and_then(|blanks| blanks.get_mut(leaf.first_blank..));
        let mut blanks = blanks.into_iter().flatten();
        let marked = leaf.text.char_indices().map(|(at, c)| {
            if !no_code(c) {
                return c;
            }
            let next = codes.partition_point(|code| code.end <= at);
            let in_code = codes.get(next).is_some_and(|code| code.start <= at);
            if let Some(blank) = blanks.next() {
                *blank = in_code;
            }
            if in_code { MARK } else { c }
        });
        leaf.text = marked.collect();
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
            room: Room::default(),
            lines: 0,
            first_blank: self.first_blank,
        });
    }

    fn begin(&mut self, kind: BlockKind, text: &str, blocks: &mut Vec<Block>) {
        self.open(kind, None, blocks);
        self.add(text, blocks);
    }

    /// Adds a line to the block that is open, or to another one that goes on with it.
    fn add(&mut self, line: &str, blocks: &mut Vec<Block>) {
        let Some(leaf) = &mut self.leaf else { return };
        let full = leaf.room.with(letters(line, leaf)).taken() >= BLOCK_MAX;
        if leaf.lines > 0 && (full || leaf.lines >= BLOCK_LINES) {
            return self.go_on(GoesOn::NextLine, line, blocks);
        }
        if leaf.lines > 0 {
            leaf.text.push('\n');
            leaf.room.add('\n');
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
            room: Room::default(),
            lines: 1,
            first_blank: self.first_blank,
        };
        push(line, &mut leaf);
        self.leaf = Some(leaf);
    }
}

/// The letters of `line` as `leaf` gets them: in code a joiner is a mark too, and so is what [`no_code`] has.
fn letters<'a>(line: &'a str, leaf: &Leaf) -> impl Iterator<Item = char> + use<'a> {
    let is_code = leaf.fence.is_some();
    let goes = move |c: char| is_code && (joiner(c) || no_code(c));
    line.chars().map(move |c| if goes(c) { MARK } else { c })
}

/// Adds `line` to the text of `leaf`, as its [`letters`].
fn push(line: &str, leaf: &mut Leaf) {
    leaf.room = leaf.room.with(letters(line, leaf));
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
