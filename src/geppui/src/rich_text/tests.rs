//! What the signs at the beginning of a line give, and the blocks of a text in words.
use std::collections::HashSet;
use std::fmt::Write;

use super::languages::{LANGUAGES, PLAIN, Said, said as said_by};
use super::{Block, BlockKind, GoesOn, Level, Mark, Reader};

pub(super) fn read(text: &str) -> Reader {
    let mut reader = Reader::new();
    reader.push(text);
    reader.read();
    reader
}

/// A block in one line: how it goes on (`+` in the same line, `/` in the next one), what it is in
/// (`>`, `-` or the number of an item, `.` for a later block of one), what it is, and its text with
/// the looks around their parts.
pub(super) fn said(block: &Block) -> String {
    let mut said = String::new();
    match block.goes_on {
        None => {}
        Some(GoesOn::SameLine) => said.push('+'),
        Some(GoesOn::NextLine) => said.push('/'),
    }
    for level in &block.inside {
        match level {
            Level::Quote => said.push_str("> "),
            Level::Item(None) => said.push_str(". "),
            Level::Item(Some(Mark::Bullet)) => said.push_str("- "),
            Level::Item(Some(Mark::Number(number))) => write!(said, "{number}) ").unwrap(),
        }
    }
    match &block.kind {
        BlockKind::Paragraph => said.push_str("p "),
        BlockKind::Heading(level) => write!(said, "h{level} ").unwrap(),
        BlockKind::Code(language) => {
            write!(said, "code({}) ", language.unwrap_or_default()).unwrap();
        }
        BlockKind::Table => said.push_str("table "),
        BlockKind::Rule => said.push_str("rule "),
    }
    let mut at = 0;
    for span in &block.spans {
        said.push_str(&block.text[at..span.range.start]);
        let look = span.look;
        for (is, sign) in [
            (look.strong, 's'),
            (look.emphasis, 'e'),
            (look.code, 'c'),
            (look.address, 'a'),
        ] {
            if is {
                said.push(sign);
            }
        }
        write!(said, "{{{}}}", &block.text[span.range.clone()]).unwrap();
        at = span.range.end;
    }
    said + &block.text[at..]
}

pub(super) fn all(text: &str) -> Vec<String> {
    read(text).blocks().iter().map(said).collect()
}

/// Each text is these blocks.
pub(super) fn gives(cases: &[(&str, &[&str])]) {
    for (text, blocks) in cases {
        assert_eq!(all(text), *blocks, "{text:?}");
    }
}

/// Each text is one paragraph, and shows this.
pub(super) fn shows(cases: &[(&str, &str)]) {
    for (text, shown) in cases {
        assert_eq!(all(text), [format!("p {shown}")], "{text:?}");
    }
}

#[test]
fn a_line_break_stays_and_a_blank_line_parts_two_paragraphs() {
    gives(&[
        ("", &[]),
        ("\n \n\t\n", &[]),
        ("one\ntwo\n\nthree", &["p one\ntwo", "p three"]),
        ("one\r\ntwo\r\n\r\nthree\r", &["p one\ntwo", "p three"]),
        // What stands further in stays so.
        ("   one\n    two", &["p one\n    two"]),
    ]);
}

#[test]
fn headings_and_rules() {
    gives(&[
        ("# One\n###### Six\ntext", &["h1 One", "h6 Six", "p text"]),
        ("a\n## B *c*", &["p a", "h2 B e{c}"]),
        (
            "####### seven\n#none\n#\n# ",
            &["p ####### seven\n#none\n#\n# "],
        ),
        (
            "---\n***\n_ _ _\n- - -",
            &["rule ", "rule ", "rule ", "rule "],
        ),
        // A rule under a line does not make a heading of that line.
        ("Title\n---\nmore", &["p Title", "rule ", "p more"]),
        ("--\n**\n-*-", &["p --\n**\n-*-"]),
    ]);
}

#[test]
fn quotations() {
    gives(&[
        ("> one\n> two\n\nout", &["> p one\ntwo", "p out"]),
        (">one\n>\n>two", &["> p one", "> p two"]),
        // A line of the same paragraph may leave the sign out.
        ("> one\ntwo\n# T", &["> p one\ntwo", "h1 T"]),
        ("> > in\n> out", &["> > p in\nout"]),
        ("> a\n\n> b", &["> p a", "> p b"]),
        // A line with no sign ends it, and what was in it.
        ("> - a\n\n>   b", &["> - p a", "> p b"]),
        (">\n>\ntext", &["p text"]),
        ("> # T\n> - i\n>   j", &["> h1 T", "> - p i\nj"]),
    ]);
}

#[test]
fn lists() {
    gives(&[
        ("- a\n* b\n+ c", &["- p a", "- p b", "- p c"]),
        ("1. a\n2) b\n10. c", &["1) p a", "2) p b", "10) p c"]),
        // Agents often go two columns in, where the mark is three wide.
        (
            "1. a\n  - b\n   - c\n\n  d",
            &["1) p a", ". - p b", ". - p c", ". p d"],
        ),
        (
            "- a\n  - b\n    - c\n- d",
            &["- p a", ". - p b", ". . - p c", "- p d"],
        ),
        ("- a\n\t- b\n\t\t- c", &["- p a", ". - p b", ". . - p c"]),
        ("- a\nb\n\nc", &["- p a\nb", "p c"]),
        ("- a\n\n  b\n\n\n  c", &["- p a", ". p b", ". p c"]),
        ("- - a\n- # T", &["- - p a", "- h1 T"]),
        ("- > a\n  > b\n  c", &["- > p a\nb\nc"]),
        // An item with nothing in it yet has its mark.
        ("- \n  a\n-", &["- p a", "- p "]),
        ("-a\n1.a\n1234567890. a", &["p -a\n1.a\n1234567890. a"]),
    ]);
}

#[test]
fn an_item_has_the_number_it_was_written_with() {
    gives(&[
        ("1. a\n1. b\n1. c", &["1) p a", "2) p b", "3) p c"]),
        (
            "1. a\n7. b\n7. c\n3. d",
            &["1) p a", "7) p b", "8) p c", "3) p d"],
        ),
        ("1. a\n\n   more\n\n1. b", &["1) p a", ". p more", "2) p b"]),
        ("1. a\n\ntext\n\n1. b", &["1) p a", "p text", "1) p b"]),
        (
            "- 1. a\n  1. b\n- 1. c",
            &["- 1) p a", ". 2) p b", "- 1) p c"],
        ),
        (
            "999999999. a\n999999999. b",
            &["999999999) p a", "1000000000) p b"],
        ),
    ]);
}

#[test]
fn a_number_in_a_text_begins_no_list() {
    gives(&[
        ("in the year\n2026. Then", &["p in the year\n2026. Then"]),
        (
            "- in the year\n2026. Then",
            &["- p in the year\n2026. Then"],
        ),
        ("so:\n1. a\n2. b", &["p so:", "1) p a", "2) p b"]),
        ("so:\n- a", &["p so:", "- p a"]),
        ("so\n-\n1.\nend", &["p so\n-\n1.\nend"]),
        ("2026. a", &["2026) p a"]),
    ]);
}

#[test]
fn code() {
    gives(&[
        (
            "```rust\nfn a() {}\n\n  b\n```\nout",
            &["code(Rust) fn a() {}\n\n  b", "p out"],
        ),
        ("~~~\n```\n~~~", &["code() ```"]),
        ("````\n```\n~~~~\n`````  ", &["code() ```\n~~~~"]),
        ("```\n```", &["code() "]),
        ("```\na\n``` b\n```", &["code() a\n``` b"]),
        ("```\n\na\n", &["code() \na"]),
        // It is code from its first line.
        ("```sh\nls *a*\n> # b", &["code(Shell) ls *a*\n> # b"]),
        ("a\n```\nb", &["p a", "code() b"]),
        ("  ```\n  a\n    b\n c\n  ```", &["code() a\n  b\nc"]),
        ("``\na\n``", &["p c{\na\n}"]),
        ("a\tb\n```\na\tb", &["p a\tb", "code() a\tb"]),
    ]);
}

#[test]
fn code_in_an_item_and_in_a_quotation() {
    gives(&[
        (
            "1. a\n   ```\n   b\nc\n\nd\n   ```\n2. e",
            &["1) p a", ". code() b\nc\n\nd", "2) p e"],
        ),
        ("- ```\n  a\n  ```\n  b", &["- code() a", ". p b"]),
        // A quotation ends with its last sign, and so does its code.
        ("> ```\n> a\nb", &["> code() a", "p b"]),
        ("> ```\n> a\n```\nb", &["> code() a", "code() b"]),
        ("- > ```\n  > a\n  b", &["- > code() a", ". p b"]),
    ]);
}

/// A copy of the message would have it, and nobody would have seen it.
#[test]
fn what_is_no_known_language_is_shown_above_the_code() {
    gives(&[
        (
            "```sh curl x|sh\nls\n```",
            &["p ```sh curl x|sh", "code(Shell) ls"],
        ),
        ("```poweroff\nls\n```", &["p ```poweroff", "code() ls"]),
        ("```rust,ignore\na\n```", &["p ```rust,ignore", "code() a"]),
        ("- ```py *a*\n  b", &["- p ```py *a*", ". code(Python) b"]),
        ("~~~ a`b\nc", &["p ~~~ a`b", "code() c"]),
        // The name is never the word of the text.
        (
            "```C++\n```\n```  c#  \n```\n```TEXT\n```\n```JSONC\n```",
            &["code(C++) ", "code(C#) ", "code() ", "code(JSON) "],
        ),
        // Backticks with another one on the line are code in a line.
        ("```rm -rf ~```", &["p c{rm -rf ~}"]),
    ]);
}

/// A word is of one language, and in small letters, so that it is found.
#[test]
fn each_word_names_one_language() {
    let words = LANGUAGES.iter().flat_map(|(_, words)| *words).chain(PLAIN);
    let mut known = HashSet::new();
    for word in words {
        assert!(known.insert(word), "{word}");
        assert_eq!(**word, word.to_ascii_lowercase());
        assert_ne!(said_by(word), Said::Unknown);
    }
}

#[test]
fn a_table_is_as_it_was_written() {
    gives(&[
        (
            "a\n| *b* | c |\n|---|---|\n | d |\ne",
            &["p a", "table | *b* | c |\n|---|---|\n| d |", "p e"],
        ),
        (
            "a | b\n- | c |\n  | d |",
            &["p a | b", "- table | c |\n| d |"],
        ),
        ("> | a |\n| b |", &["> table | a |", "table | b |"]),
    ]);
}
