//! A text that comes in pieces gives what the whole one gives, and costs its end alone.
use super::limits::{BLOCK_LINES, BLOCK_MAX, BLOCKS_MAX, LOOKED_AT, TEXT_MAX};
use super::tests::{read, said};
use super::{Block, BlockKind, GoesOn, Reader, code_to_copy};

/// Texts whose blocks depend on more than one line or on more than one sign.
fn texts() -> Vec<String> {
    let mut texts: Vec<String> = [
        "# Title\nSome *text* and `code`.\n\n- a\n- b\n  1. c\n  2. d\n\nend",
        "one\r\ntwo\r\n\r\n> three\r\n> four\r\n",
        "```rust\nfn a() {\n}\n```\nafter\n~~~\nopen",
        "- ```sh x\n  ls\n  ```\n1. a\n1. b\n---\n--",
        "a\n-\n- b\n-\n  c\n*\n**\n***\n****",
        "> > a\n> ```\n> b\nc\n>\n> d",
        "| a | b |\n|---|---|\n| c | d |\n\n|",
        "**a *b* `c` [d](https://e.example/f) <https://g.example>**",
        "[https://a.example](https://b.example) [a](b(c)d) ![e](f)",
        "\u{5d0} [a](b) c\n[\u{430}](\u{430})",
        "a\u{301}\u{301}\u{301}\u{301}\u{301} \u{1f468}\u{200d}\u{1f467} \u{202e}b\u{e0041}",
        "```\n\u{1f468}\u{200d}\u{1f467}\n```x\n```  \n#\n# \n# a",
        "1\n1.\n1. \n1. a\n10. b\n2026. c\nd\n2026. e",
        "\\*a* \\\\ \\`b`c` `d\\`",
        "\t- a\n\t\t- b\n\t\t\tc\n\n\t\td\n\n    e",
    ]
    .map(str::to_owned)
    .into();
    // Lines and blocks that are too long for one.
    let long = |unit: &str, size: usize| unit.repeat(size / unit.len() + 1);
    texts.push(format!("- {}\n- b", long("word ", BLOCK_MAX + 100)));
    texts.push(format!(
        "```\n{}\n```\n{}",
        long("x", 2 * BLOCK_MAX),
        long("- ", BLOCK_MAX + 9)
    ));
    texts.push(format!(
        "{}x\n{}\n#",
        long("-", BLOCK_MAX),
        long("`", BLOCK_MAX + 1)
    ));
    texts.push(format!(
        "{}a\n> {}b",
        long(" ", BLOCK_MAX),
        long("\u{444}", BLOCK_MAX)
    ));
    texts.push(format!("```\n{}", long("line\n", 5 * BLOCK_LINES * 2)));
    texts.push(long("a line of a paragraph\n", BLOCK_MAX * 2));
    texts.push(format!("{}\r\nb\r\n", "a".repeat(BLOCK_MAX)));
    texts.push(format!("{}\nb", "a".repeat(BLOCK_MAX)));
    // A letter from the right after many from the left, in a line and in another one.
    for unit in ["word ", "a line of a paragraph\n"] {
        let half = long(unit, BLOCK_MAX - 500);
        texts.push(format!("{half}\u{5d0} {half}"));
    }
    texts
}

/// Reads `text` in the pieces that end at each of `cuts`, and at each of them holds what was read
/// against the whole of it and against what there was.
fn in_pieces(text: &str, cuts: impl IntoIterator<Item = usize>, whole_too: bool) {
    let mut reader = Reader::new();
    let mut from = 0;
    for cut in cuts.into_iter().chain([text.len()]) {
        let before = reader.blocks().to_vec();
        reader.push(&text[from..cut]);
        let first = reader.read();
        from = cut;
        assert!(first <= before.len());
        assert_eq!(reader.blocks()[..first], before[..first]);
        if whole_too {
            assert_eq!(reader.is_cut(), read(&text[..cut]).is_cut());
            assert_eq!(
                reader.blocks(),
                read(&text[..cut]).blocks(),
                "{:?}",
                &text[..cut]
            );
        }
    }
    let whole = read(text);
    assert_eq!(reader.blocks(), whole.blocks());
    assert_eq!(reader.is_cut(), whole.is_cut());
}

/// Places in `text` between two letters, each about `step` bytes after the one before, by a rule that
/// is always the same.
fn places(text: &str, step: usize, mut seed: usize) -> Vec<usize> {
    let mut at = 0;
    let mut places = Vec::new();
    loop {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345) % (1 << 31);
        at += seed / 7 % (2 * step);
        if at >= text.len() {
            return places;
        }
        places.push(text.floor_char_boundary(at));
    }
}

#[test]
fn a_text_cut_anywhere_gives_the_same_blocks() {
    for text in texts().iter().filter(|text| text.len() < 200) {
        let letters = text.char_indices().map(|(at, _)| at);
        in_pieces(text, letters.clone(), true);
        for cut in letters {
            in_pieces(text, [cut], false);
        }
    }
}

#[test]
fn a_text_in_many_pieces_gives_the_same_blocks() {
    for text in texts() {
        for seed in 1..=8 {
            let step = if text.len() < 200 { 5 } else { 900 };
            in_pieces(&text, places(&text, step, seed), true);
        }
    }
    // The whole of them in one text.
    let text = texts().join("\n\n");
    for seed in 1..=4 {
        in_pieces(&text, places(&text, 3000, seed), false);
    }
}

#[test]
fn a_long_line_and_a_long_block_go_on_in_others() {
    let line = format!("- {}", "word ".repeat(3000));
    let reader = read(&line);
    let said: Vec<_> = reader.blocks().iter().map(said).collect();
    assert_eq!(said.len(), 2);
    assert!(said[0].starts_with("- p word") && said[0].ends_with("word "));
    assert!(said[1].starts_with("+. p word "));
    // The rest of a line is no sign, whatever it looks like, and the first part no rule and no fence.
    for (sign, first) in [
        ("-", "p "),
        ("`", "p "),
        ("# ", "h1 # "),
        ("> ", "> > > > > > > > p "),
    ] {
        let text = format!("{}\n{sign} a", sign.repeat(BLOCK_MAX + 1));
        let reader = read(&text);
        let kinds: Vec<_> = reader
            .blocks()
            .iter()
            .map(|b| b.goes_on.is_some())
            .collect();
        assert!(self::said(&reader.blocks()[0]).starts_with(first), "{sign}");
        assert!(kinds[1], "{sign}");
    }

    // Nothing is lost at the cut, not even the space.
    let title = "word ".repeat(3000);
    let title = title.trim_end();
    let reader = read(&format!("# {title}"));
    let joined: String = reader.blocks().iter().map(|b| &*b.text).collect();
    assert_eq!(joined, title);
    // In code it does not end the code either.
    let text = format!("```\n{}\na", "`".repeat(BLOCK_MAX + 1));
    let all_code = |block: &Block| matches!(block.kind, BlockKind::Code(_));
    assert!(read(&text).blocks().iter().all(all_code));

    let text = "a line of a paragraph\n".repeat(1000);
    let reader = read(&text);
    assert!(
        reader
            .blocks()
            .iter()
            .all(|block| block.text.len() <= BLOCK_MAX)
    );
    let joined: Vec<_> = reader.blocks().iter().map(|block| &*block.text).collect();
    assert_eq!(joined.join("\n"), text.trim_end());
    assert!(
        reader.blocks()[1..]
            .iter()
            .all(|b| self::said(b).starts_with("/p a line"))
    );

    let code = format!("```\n{}```", "x\n".repeat(BLOCK_LINES * 2 + 1));
    let lines: Vec<_> = read(&code)
        .blocks()
        .iter()
        .map(|b| b.text.lines().count())
        .collect();
    assert_eq!(lines, [BLOCK_LINES, BLOCK_LINES, 1]);
}

#[test]
fn a_block_has_room_for_what_can_be_laid_out_at_once() {
    let letters = [
        ("a", 8192),
        ("\u{444}", 4096),
        ("\u{2026}", 8192 / 3),
        ("\u{5d0}", 1024),
        ("\u{915}", 512),
        ("\u{4e00}", 512),
        ("\u{1f600}", 512),
    ];
    for (letter, most) in letters {
        // In one line, and in short ones.
        for text in [
            letter.repeat(3 * most),
            format!("{}\n", letter.repeat(100)).repeat(150),
        ] {
            for text in [text.clone(), format!("```\n{text}")] {
                let reader = read(&text);
                let sizes = reader
                    .blocks()
                    .iter()
                    .map(|block| block.text.chars().count());
                let sizes: Vec<usize> = sizes.collect();
                assert!(
                    sizes.iter().all(|size| *size <= most),
                    "{letter}: {sizes:?}"
                );
                assert!(
                    sizes[0] > most - 101 || sizes[0] == 101 * BLOCK_LINES - 1,
                    "{letter}: {sizes:?}"
                );
            }
        }
    }
    // Short lines fill a paragraph too, and it goes on with the next one.
    let reader = read(&"a\n".repeat(BLOCK_LINES + 1));
    let blocks: Vec<_> = reader
        .blocks()
        .iter()
        .map(|block| (block.text.len(), block.goes_on))
        .collect();
    assert_eq!(
        blocks,
        [(2 * BLOCK_LINES - 1, None), (1, Some(GoesOn::NextLine))]
    );
}

/// The system lays each stretch of one direction out by itself.
#[test]
fn letters_beside_one_from_the_right_have_a_third_of_the_room() {
    for (letter, alone) in [("a", 8192), ("\u{4e00}", 512)] {
        for before in [0, 1, alone / 4, alone / 2, alone - 9] {
            let line = |count: usize| letter.repeat(count);
            let lines = |count: usize| format!("{}\n", line(63)).repeat(count / 64 + 1);
            for text in [
                format!("{}\u{5d0}{}", line(before), line(3 * alone)),
                format!("{}\u{5d0}{}", lines(before), lines(3 * alone)),
            ] {
                for (text, fence) in [(text.clone(), ""), (format!("```\n{text}"), "```\n")] {
                    let reader = read(&text);
                    let mut whole = String::from(fence);
                    for block in reader.blocks() {
                        if block.goes_on == Some(GoesOn::NextLine) {
                            whole.push('\n');
                        }
                        whole.push_str(&block.text);
                        let is_mixed = block.text.contains('\u{5d0}');
                        let most = if is_mixed { alone / 3 + 1 } else { alone };
                        let count = block.text.chars().count();
                        assert!(count <= most, "{letter} {before}: {count} of {most}");
                    }
                    assert_eq!(whole, text.trim_end());
                    // It is not cut more often than that.
                    assert!(reader.blocks().len() <= 6 + 3 * alone / (63 * BLOCK_LINES));
                }
            }
        }
    }
}

/// A mark takes what any other letter does, and not what stood in its place.
#[test]
fn what_becomes_a_mark_has_the_room_of_one() {
    // One blank between two letters stays in prose.
    for (letter, stays) in [
        ("\u{1}", false),
        ("\u{ad}", false),
        ("\u{301}", false),
        ("a\u{200d}", false),
        ("a\u{a0}a ", true),
        ("a\u{2003}a ", true),
    ] {
        let one = letter.repeat(3000);
        let many = format!("{}\n", letter.repeat(60)).repeat(60);
        for text in [one, many] {
            for fence in ["", "```\n"] {
                let reader = read(&format!("{fence}{text}"));
                let marks = |block: &Block| block.text.matches('\u{fffd}').count();
                let most = reader.blocks().iter().map(marks).max();
                let stays = stays && fence.is_empty();
                assert_eq!(most == Some(0), stays, "{letter:?} {fence:?}");
                assert!(most <= Some(512), "{letter:?} {fence:?}: {most:?}");
            }
        }
    }
}

/// A program says that all of the text is code, which no line of it can end.
#[test]
fn a_text_that_is_code_is_so_to_its_end() {
    let text = "```\n# a\n\n> b\n~~~~\n````````\n- c\u{200d}d\n\n\te";
    for (said, language) in [
        ("rs", Some("Rust")),
        ("", None),
        ("text", None),
        ("none of it", None),
    ] {
        for cut in text.char_indices().map(|(at, _)| at) {
            let mut reader = Reader::code(said);
            assert_eq!((reader.read(), reader.blocks().len()), (0, 0));
            for piece in [&text[..cut], &text[cut..]] {
                reader.push(piece);
                assert_eq!(reader.read(), 0);
            }
            let [block] = reader.blocks() else {
                panic!("{:?}", reader.blocks());
            };
            assert_eq!(block.kind, BlockKind::Code(language), "{said}");
            // A joiner has a mark, as in any code.
            assert_eq!(*block.text, text.replace('\u{200d}', "\u{fffd}"));
        }
    }
    let long = "```\n".repeat(BLOCK_LINES + 1);
    let mut reader = Reader::code("sh");
    reader.push(&long);
    reader.read();
    assert_eq!(reader.blocks().len(), 2);
    assert_eq!(code_to_copy(reader.blocks(), 1), long.trim_end());
}

#[test]
fn a_long_line_is_cut_after_a_word_or_a_part_of_a_sentence() {
    for (letter, last) in [
        ("a", " "),
        ("\u{4e00}", "\u{3002}"),
        ("\u{4e00}", "\u{ff0c}"),
        ("\u{4e00}", "\u{3001}"),
    ] {
        let text = format!("{}{last}", letter.repeat(99)).repeat(200);
        let reader = read(&text);
        let ends = reader
            .blocks()
            .iter()
            .all(|block| block.text.ends_with(last));
        assert!(ends && reader.blocks().len() > 2, "{letter}{last}");
        assert!(
            reader.blocks()[1..]
                .iter()
                .all(|block| block.goes_on == Some(GoesOn::SameLine))
        );
    }
    // One in the first half of the line cuts nothing.
    let reader = read(&format!("a {}", "b".repeat(2 * BLOCK_MAX)));
    assert_eq!(reader.blocks()[0].text.len(), BLOCK_MAX);
}

#[test]
fn a_text_that_is_too_long_ends() {
    let line = "a line of a text \u{444}\n";
    for text in [
        line.repeat(TEXT_MAX / line.len() + 10),
        "- \n".repeat(BLOCKS_MAX + 10),
    ] {
        let reader = read(&text);
        assert!(reader.is_cut());
        assert!(reader.blocks().len() <= BLOCKS_MAX);
        let size: usize = reader.blocks().iter().map(|block| block.text.len()).sum();
        assert!(size <= TEXT_MAX);
        // What is not shown is not copied.
        let copied = super::text_to_copy(&text);
        assert!(copied.len() <= TEXT_MAX && text.starts_with(&copied));
        in_pieces(&text, places(&text, 300_000, 3), false);
    }
    let most = format!("{}- ", "- \n".repeat(BLOCKS_MAX - 1));
    let reader = read(&most);
    assert!(!reader.is_cut());
    assert_eq!(reader.blocks().len(), BLOCKS_MAX);
    let mut over = Reader::new();
    over.push(&most);
    over.push("\n- ");
    over.read();
    assert!(over.is_cut());
    // What comes after a line that had no room is not even stored.
    over.push("more\n");
    over.read();
    LOOKED_AT.set(0);
    over.push("more\n");
    over.read();
    assert_eq!(LOOKED_AT.get(), 0);
    assert!(over.is_cut());
    assert_eq!(
        super::text_to_copy(&format!("{most}\n- ")).len(),
        most.len()
    );

    let whole = "a".repeat(TEXT_MAX);
    assert!(!read(&whole).is_cut());
    assert!(read(&(whole.clone() + "b")).is_cut());
    let mut cut = Reader::new();
    cut.push(&whole[1..]);
    cut.push("\u{444}");
    // A shorter letter would fit, but one is missing before it.
    cut.push("b");
    cut.read();
    assert!(cut.is_cut());
    assert!(!cut.blocks().last().unwrap().text.contains('b'));
}

/// A piece at the end of a long text reads the last block and the last line, whatever is before them.
#[test]
fn a_text_that_grows_reads_its_end_alone() {
    let looked_at = |reader: &mut Reader, piece: &str| {
        LOOKED_AT.set(0);
        reader.push(piece);
        assert!(LOOKED_AT.get() == 0, "a piece alone is only stored");
        reader.read();
        LOOKED_AT.get()
    };
    let mut reader = Reader::new();
    looked_at(
        &mut reader,
        &"A *paragraph* of some words.\n\n".repeat(2000),
    );
    // The text that was read is not kept.
    assert!(reader.rest.text.capacity() <= 2 * BLOCK_MAX);
    let before = reader.blocks().len();
    let mut most = 0;
    for _ in 0..500 {
        most = most.max(looked_at(&mut reader, "more "));
    }
    assert_eq!(reader.blocks().len(), before + 1);
    assert!(most < 500 * 5 * 12, "{most}");
    // A heading ends with its line.
    let mut title = Reader::new();
    title.push("# a\nb");
    assert_eq!(title.read(), 0);
    title.push("c");
    assert_eq!(title.read(), 1);
    // Nothing new, nothing read.
    assert_eq!(looked_at(&mut reader, ""), 0);
    assert_eq!(reader.read(), reader.blocks().len());
    // The last line of a text of long blocks costs a few of them.
    for text in [
        "*a ".repeat(BLOCK_MAX / 3 - 1),
        "```\n".to_owned() + &"x".repeat(BLOCK_MAX - 5),
    ] {
        let mut reader = Reader::new();
        looked_at(&mut reader, &format!("{text}\n{text}\n{text}"));
        let cost = looked_at(&mut reader, "b");
        assert!(cost < 60 * BLOCK_MAX, "{cost}");
    }
}
