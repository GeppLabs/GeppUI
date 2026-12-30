//! Which parts a text has, and how its code is folded.
use super::limits::{BLOCK_LINES, BLOCK_MAX};
use super::parts::{Extent, FOLDED, Lines, Part, first_of, parts};
use super::{Block, BlockKind, GoesOn, Reader};

pub(super) fn read(text: &str) -> Vec<Block> {
    let mut reader = Reader::new();
    reader.push(text);
    reader.read();
    reader.blocks().to_vec()
}

/// A code of so many lines, each with its number.
pub(super) fn code(lines: usize) -> String {
    let lines: Vec<String> = (1..=lines).map(|line| format!("line {line}")).collect();
    format!("```rust\n{}\n```\n", lines.join("\n"))
}

fn parts_of(blocks: &[Block], is_open: bool) -> Vec<Part> {
    let extents: Vec<Extent> = blocks.iter().map(Extent::of).collect();
    parts(blocks, &extents, 0, false, |_| is_open)
}

fn lines_of(parts: &[Part]) -> Vec<&Lines> {
    let lines = parts.iter().filter_map(|part| match part {
        Part::Lines(lines) => Some(lines),
        _ => None,
    });
    lines.collect()
}

/// The text of the code that `lines` show.
fn text(blocks: &[Block], lines: &[&Lines]) -> String {
    let mut text = String::new();
    for lines in lines {
        let block = &blocks[lines.block];
        if block.goes_on == Some(GoesOn::NextLine) {
            text.push('\n');
        }
        text.push_str(&block.text[lines.shown.clone()]);
        let rows = block.text[lines.shown.clone()].split('\n').count();
        assert_eq!(lines.rows, rows);
    }
    text
}

#[test]
fn each_block_is_a_part_and_only_long_code_is_folded() {
    let blocks = read("# a\n\nb\n\n---\n\n| c |\n| d |\n");
    let kinds: Vec<_> = blocks.iter().map(|block| block.kind.clone()).collect();
    assert_eq!(kinds[3], BlockKind::Table);
    let all = parts_of(&blocks, false);
    assert_eq!(all[..3], [Part::Block(0), Part::Block(1), Part::Block(2)]);
    let table = lines_of(&all)[0];
    assert!(table.is_first() && table.is_last && !table.folds);
    for (lines, rows, folds) in [(1, 1, false), (FOLDED, 24, false), (FOLDED + 1, 24, true)] {
        let blocks = read(&code(lines));
        let all = parts_of(&blocks, false);
        let shown = lines_of(&all)[0];
        assert_eq!(
            (shown.rows, shown.folds, shown.is_last),
            (rows, folds, true)
        );
        assert_eq!(shown.whole.lines, lines);
        // Open, it keeps the control that folds it again.
        let all = parts_of(&blocks, true);
        let shown = lines_of(&all)[0];
        assert_eq!((shown.rows, shown.folds), (lines, folds));
        assert_eq!(shown.shown, 0..blocks[0].text.len());
    }
    // A table is not folded.
    let blocks = read(&format!("| a |\n|---|\n{}", "| b |\n".repeat(FOLDED)));
    let all = parts_of(&blocks, false);
    assert!(!lines_of(&all)[0].folds);
    assert_eq!(lines_of(&all)[0].shown, 0..blocks[0].text.len());
}

#[test]
fn a_folded_code_shows_its_first_lines_over_any_blocks() {
    let long = "x".repeat(BLOCK_MAX + BLOCK_MAX / 2);
    let short = |lines: usize| vec!["y".to_owned(); lines].join("\n");
    let codes = [
        short(3 * BLOCK_LINES),
        format!("{long}\n{}", short(30)),
        format!("{}\n{long}\n{}", short(FOLDED - 1), short(9)),
        format!("{}\n{long}\n{}", short(FOLDED), short(9)),
        format!("{}\n{long}{long}", short(FOLDED - 1)),
        vec![long.clone(); FOLDED + 1].join("\n"),
        vec!["y".repeat(BLOCK_MAX - 1); FOLDED + 2].join("\n"),
        // The line after the short ones begins in their block and goes on in the next.
        format!(
            "{}\n{} {long}",
            short(FOLDED + 6),
            "z".repeat(BLOCK_MAX / 2)
        ),
        String::new(),
        "\n".repeat(FOLDED + 1),
    ];
    for code in codes {
        let blocks = read(&format!("```\n{code}\n```\n"));
        let count = code.split('\n').count();
        for is_open in [false, true] {
            let all = parts_of(&blocks, is_open);
            let shown = lines_of(&all);
            assert_eq!(shown.len(), all.len());
            let most = if is_open { count } else { FOLDED };
            let lines: Vec<&str> = code.split('\n').take(most).collect();
            assert_eq!(text(&blocks, &shown), lines.join("\n"));
            for (index, part) in shown.iter().enumerate() {
                assert_eq!((part.block, part.first), (index, 0));
                assert_eq!(part.whole.lines, count);
                assert_eq!(part.is_last, index + 1 == shown.len());
                // What is drawn of a line that is in two blocks says so in both.
                let is_rest = |at: usize| {
                    let block = shown.get(at).map(|part| &blocks[part.block]);
                    block.is_some_and(|block| block.goes_on == Some(GoesOn::SameLine))
                };
                assert_eq!(part.runs_on, [is_rest(index), is_rest(index + 1)]);
                assert_eq!(part.folds, part.is_last && count > FOLDED);
            }
        }
    }
}

#[test]
fn codes_do_not_count_the_lines_of_each_other() {
    let blocks = read(&format!("{}{}a", code(20), code(FOLDED + 1)));
    let all = parts_of(&blocks, false);
    let shown = lines_of(&all);
    assert_eq!((shown[0].whole.lines, shown[0].folds), (20, false));
    assert_eq!((shown[1].whole.lines, shown[1].folds), (25, true));
    assert_eq!((shown[1].first, shown[1].block), (1, 1));
    assert_eq!(all[2], Part::Block(2));
    // From a block on, they are those that the whole text has there.
    let extents: Vec<Extent> = blocks.iter().map(Extent::of).collect();
    assert_eq!(parts(&blocks, &extents, 1, false, |_| false), all[1..]);
}

#[test]
fn a_line_is_as_wide_as_it_is_drawn() {
    let columns = |code: &str| Extent::of(&read(&format!("```\n{code}\n```"))[0]).columns;
    assert_eq!(columns("a\nabc\nab"), 3);
    assert_eq!(columns("\ta"), 5);
    assert_eq!(columns("ab\tc"), 5);
    assert_eq!(columns("\u{4e00}\u{4e00}"), 4);
    assert_eq!(Extent::of(&read("some words")[0]), Extent::default());
}

#[test]
fn the_first_block_of_a_text_is_found_from_any() {
    let long = "x".repeat(2 * BLOCK_MAX + 9);
    let blocks = read(&format!("a\n\n```\n{long}\n```\nb"));
    let first: Vec<usize> = (0..blocks.len()).map(|at| first_of(&blocks, at)).collect();
    assert_eq!(first, [0, 1, 1, 1, 4]);
}
