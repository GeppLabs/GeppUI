//! Texts made to take long or to take much: the work grows with their length and no faster.
use super::characters::mark;
use super::limits::{BLOCK_MAX, LOOKED_AT, LOOKS_MAX, TEXT_MAX};
use super::tests::read;
use super::{Block, BlockKind, Level, Span};

/// How many letters are looked at for `text`.
fn cost(text: &str) -> usize {
    LOOKED_AT.set(0);
    let reader = read(text);
    let cost = LOOKED_AT.get();
    let mut again = String::new();
    for block in reader.blocks() {
        assert!(block.text.len() <= 3 * BLOCK_MAX + 3 * LOOKS_MAX);
        assert!(block.spans.len() < 2 * LOOKS_MAX);
        // Without the signs that did something too, no line has more marks over a letter than it may.
        if block.kind != BlockKind::Rule {
            for line in block.text.split('\n') {
                again.clear();
                mark(line, matches!(block.kind, BlockKind::Code(_)), &mut again);
                assert_eq!(again, line, "{text:?}");
            }
        }
        let mut at = 0;
        for span in &block.spans {
            assert!(at <= span.range.start && span.range.start < span.range.end);
            at = span.range.end;
            assert!(block.text.get(span.range.clone()).is_some());
        }
    }
    cost
}

/// The memory of the blocks of `text`.
fn held(text: &str) -> usize {
    let reader = read(text);
    let block = |block: &Block| {
        size_of::<Block>()
            + block.text.len()
            + block.inside.capacity() * size_of::<Level>()
            + block.spans.capacity() * size_of::<Span>()
    };
    reader.blocks().iter().map(block).sum()
}

#[test]
fn the_work_grows_with_the_length_alone() {
    let parts = [
        "*",
        "_",
        "`",
        "``",
        "[",
        "]",
        "](",
        "[a](",
        ")",
        "(",
        "<",
        "<https://",
        ">",
        "> ",
        "- ",
        "1. ",
        "|",
        "\\",
        "!",
        "![",
        "a",
        " ",
        "\t",
        "\n",
        "~~~",
        "```",
        "# ",
        "\u{5d0}",
        "\u{301}",
        "\u{1}",
        "://",
        "*a",
        "a* ",
        "**a ",
        "a_ ",
        "1\u{fe0f}",
        "\u{20e3}",
    ];
    let mut worst = (0, String::new());
    for one in parts {
        for other in parts {
            let unit = format!("{one}{other}");
            let text = unit.repeat(4 * BLOCK_MAX / unit.len());
            let steps = cost(&text) / text.len();
            if steps > worst.0 {
                worst = (steps, unit);
            }
        }
    }
    assert!(worst.0 <= 20, "{worst:?}");
}

/// A row of `opens`, a long middle and a row of `closes`: each look goes over the middle.
#[test]
fn a_long_middle_is_not_read_once_for_each_sign() {
    let mut worst = (0, String::new());
    for opens in [
        "[",
        "[`a`",
        "*a ",
        "**a ",
        "_a ",
        "`",
        "``",
        "<https://",
        "[a](",
        "[a](((",
        "> ",
        "![",
        "[://",
    ] {
        for closes in [
            "](x)", "](", "]", "a*", "a** ", "a_ ", "`", "```", ">", ")", ")) ", "](x y)",
        ] {
            for middle in ["a", "://a", "a ", "\u{5d0}"] {
                let part = |unit: &str| unit.repeat(BLOCK_MAX / 3 / unit.len());
                let text = format!("{}{}{}\n", part(opens), part(middle), part(closes)).repeat(4);
                let steps = cost(&text) / text.len();
                if steps > worst.0 {
                    worst = (steps, format!("{opens} {middle} {closes}"));
                }
            }
        }
    }
    assert!(worst.0 <= 20, "{worst:?}");
}

#[test]
fn a_whole_text_of_the_worst_parts_takes_no_more() {
    let mut worst = (0, 0);
    for unit in [
        "*a* ",
        "[a](b) ",
        "- ",
        "> ",
        "`a`",
        "\u{1}",
        "[\u{444}](\u{444}) ",
        "- a\n",
        "*a*\n\n",
        "```\n",
    ] {
        let text = unit.repeat(TEXT_MAX / unit.len());
        worst.0 = worst.0.max(cost(&text) / text.len());
        worst.1 = worst.1.max(held(&text));
    }
    // A look in every second letter, in blocks that are just as long as looks are made.
    let line = "*a*".repeat(LOOKS_MAX) + "\n\n";
    worst.1 = worst.1.max(held(&line.repeat(TEXT_MAX / line.len())));
    assert!(worst.0 <= 20 && worst.1 <= 12 * 1024 * 1024, "{worst:?}");
}
