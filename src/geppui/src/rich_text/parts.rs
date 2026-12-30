//! Which parts a text that is shown has: one for each block, and for code that is folded only its
//! first lines. It is a rule over the blocks and what a person opened, and draws nothing.
use std::ops::Range;

use super::limits::looked_at;
use super::{Block, BlockKind, GoesOn};
use crate::editor::words::next_visible;

/// The lines of code that are shown before a person opens the rest.
pub(super) const FOLDED: usize = 24;
/// The columns of a tab in code.
pub(super) const TAB: usize = 4;

/// What one element of the text shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Part {
    /// A block whose lines wrap, or a rule.
    Block(usize),
    /// Lines that do not wrap: those of code or of a table.
    Lines(Lines),
    /// The line that says that the text goes on.
    End,
}

impl Part {
    /// The block that it shows, or the first of them.
    pub(super) fn block(&self) -> usize {
        match self {
            Part::Block(block) => *block,
            Part::Lines(lines) => lines.block,
            Part::End => usize::MAX,
        }
    }

    /// The first block of the code that it is of, or its own.
    pub(super) fn first(&self) -> usize {
        match self {
            Part::Lines(lines) => lines.first,
            _ => self.block(),
        }
    }

    /// Whether it stands where `other` does and is taken to be as high. The text of a paragraph or of a
    /// line may be another, and a code `at_the_end` of the text may have got longer.
    pub(super) fn is_like(&self, other: &Part, at_the_end: bool) -> bool {
        match (self, other) {
            (Part::Lines(own), Part::Lines(other)) => {
                let look = |lines: &Lines| (lines.block, lines.first, lines.folds, lines.is_last);
                let has_grown = at_the_end && own.whole != other.whole;
                look(own) == look(other) && (own.rows == other.rows || has_grown)
            }
            _ => self == other,
        }
    }
}

/// The lines of one block of code, or of a table. What is too long for one block has more than one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Lines {
    pub(super) block: usize,
    /// The first block of the same code.
    pub(super) first: usize,
    /// The bytes of the block that are shown, and how many lines they are.
    pub(super) shown: Range<usize>,
    pub(super) rows: usize,
    /// Whether the first of them is the rest of a line of the block before, and whether the last one goes
    /// on in the next block.
    pub(super) runs_on: [bool; 2],
    /// The whole of the code, over all its blocks.
    pub(super) whole: Extent,
    /// Whether it has the control that copies the code, and the one that shows the rest of it, or folds it.
    pub(super) copies: bool,
    pub(super) folds: bool,
    /// Whether it is the last part of the code that is shown.
    pub(super) is_last: bool,
}

impl Lines {
    /// Whether it is the first part of the code.
    pub(super) fn is_first(&self) -> bool {
        self.block == self.first
    }
}

/// How large code is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Extent {
    /// The lines that begin in it.
    pub(super) lines: usize,
    /// The columns of its longest line, as it is drawn.
    pub(super) columns: usize,
}

impl Extent {
    /// That of one block, which is asked for once.
    pub(super) fn of(block: &Block) -> Extent {
        if !keeps_lines(block) {
            return Extent::default();
        }
        looked_at(block.text.len());
        let mut extent = Extent::default();
        for line in block.text.split('\n') {
            let columns = line.chars().fold(0, |at, c| next_visible(c, at, TAB));
            extent.lines += 1;
            extent.columns = extent.columns.max(columns);
        }
        // Its first line began in the block before.
        extent.lines -= usize::from(block.goes_on == Some(GoesOn::SameLine));
        extent
    }

    fn with(self, more: &Extent) -> Extent {
        Extent {
            lines: self.lines + more.lines,
            columns: self.columns.max(more.columns),
        }
    }
}

/// Whether the lines of `block` are drawn as long as they are.
pub(super) fn keeps_lines(block: &Block) -> bool {
    matches!(block.kind, BlockKind::Code(_) | BlockKind::Table)
}

/// The first of the blocks that the one at `index` is one text with.
pub(super) fn first_of(blocks: &[Block], index: usize) -> usize {
    let so_far = blocks.get(..=index).unwrap_or_default();
    let is_first = |block: &Block| block.goes_on.is_none();
    so_far.iter().rposition(is_first).unwrap_or(0)
}

/// The parts of `blocks` from the block at `from` on, which goes on with none before it. `extents` has
/// one for each block, and `is_open` says whether a person opened the code that begins at a block. When
/// the text still `grows`, a code at its end may be half of one, and nobody is to copy that.
pub(super) fn parts(
    blocks: &[Block],
    extents: &[Extent],
    from: usize,
    grows: bool,
    is_open: impl Fn(usize) -> bool,
) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut at = from;
    while let Some(block) = blocks.get(at) {
        if !keeps_lines(block) {
            parts.push(Part::Block(at));
            at += 1;
            continue;
        }
        let more = blocks[at + 1..].iter();
        let more = more.take_while(|block| block.goes_on.is_some()).count();
        let code = at..at + 1 + more;
        let extents = &extents[code.clone()];
        let whole = extents.iter().fold(Extent::default(), Extent::with);
        let is_code = matches!(block.kind, BlockKind::Code(_));
        let copies = is_code && !(grows && code.end == blocks.len());
        let folds = whole.lines > FOLDED && is_code;
        let most = if folds && !is_open(at) {
            FOLDED
        } else {
            whole.lines
        };
        add(&blocks[code.clone()], extents, most, &mut parts, |block| {
            Lines {
                block: at + block,
                first: at,
                shown: 0..0,
                rows: 0,
                runs_on: [false; 2],
                whole,
                copies: copies && block == 0,
                folds: false,
                is_last: false,
            }
        });
        if let Some(Part::Lines(last)) = parts.last_mut() {
            last.folds = folds;
            last.is_last = true;
        }
        at = code.end;
    }
    parts
}

/// Where the first `rows` lines of `text` end.
fn end_of(text: &str, rows: usize) -> usize {
    let end = text.match_indices('\n').nth(rows - 1);
    let end = end.map_or(text.len(), |(at, _)| at);
    looked_at(end);
    end
}

/// Adds a part for each of `blocks`, which are one code, until `most` of its lines are shown.
fn add(
    blocks: &[Block],
    extents: &[Extent],
    most: usize,
    parts: &mut Vec<Part>,
    lines: impl Fn(usize) -> Lines,
) {
    // The lines of the code that are still to be shown.
    let mut left = most;
    for (index, (block, extent)) in blocks.iter().zip(extents).enumerate() {
        // The rest of a line that the block before began belongs to a line that is shown.
        let is_rest = |block: &Block| block.goes_on == Some(GoesOn::SameLine);
        let begun = usize::from(is_rest(block));
        let rows = (extent.lines + begun).min(left + begun);
        if rows == 0 {
            break;
        }
        let is_whole = rows == extent.lines + begun;
        // Only code that is cut is looked through for its end.
        let end = if is_whole {
            block.text.len()
        } else {
            end_of(&block.text, rows)
        };
        parts.push(Part::Lines(Lines {
            shown: 0..end,
            rows,
            runs_on: [
                is_rest(block),
                is_whole && blocks.get(index + 1).is_some_and(is_rest),
            ],
            ..lines(index)
        }));
        left -= rows - begun;
        if !is_whole {
            break;
        }
    }
}
