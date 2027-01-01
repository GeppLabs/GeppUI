//! The signs inside a line, and what is no sign.
use super::limits::{ADDRESS_MAX, DEPTH_MAX, LOOKS_MAX};
use super::tests::{all, gives, read, shows};

#[test]
fn emphasis() {
    shows(&[
        ("*a* _b_ **c** __d__ ***e***", "e{a} e{b} s{c} s{d} se{e}"),
        ("**a *b* c** *d **e** f*", "s{a }se{b}s{ c} e{d }se{e}e{ f}"),
        ("**a *b***, ***c** d*", "s{a }se{b}, se{c}e{ d}"),
        // It may end beside a letter, and hold signs at its ends.
        ("**Note:**text, **(a)**b", "s{Note:}text, s{(a)}b"),
        ("*a\nb*", "e{a\nb}"),
        // A name keeps its signs.
        ("my_important_file _a_b_ a_", "my_important_file e{a_b} a_"),
        ("2 * 3 * 4, 2*3", "2 * 3 * 4, 2*3"),
        ("a* b", "a* b"),
        ("**bol", "**bol"),
        // The last one that waits is the first to end.
        ("*a **b*", "*a *e{b}"),
        ("****a**** *b_", "****a**** *b_"),
        ("**a*b**", "s{a*b}"),
    ]);
}

#[test]
fn a_backslash_takes_the_meaning_from_a_sign_alone() {
    shows(&[
        (
            r"\*a\* \_b\_ \`c\` \[d](e) \<https://a.example>",
            "*a* _b_ `c` [d](e) <https://a.example>",
        ),
        (
            r"C:\work\.local \\server\a \1 \",
            r"C:\work\.local \\server\a \1 \",
        ),
        (r"\# a \> \| \~", "# a > | ~"),
        (r"\\*a*", r"\*a*"),
        (r"\``a``", "``a``"),
    ]);
    gives(&[(r"\# a", &["p # a"]), (r"\- a", &[r"p \- a"])]);
}

#[test]
fn code_in_a_line() {
    shows(&[
        ("`a` ``b`c`` ` `` `", "c{a} c{b`c} c{``}"),
        (r"`*a* \` <b> `[c](d)`", r"c{*a* \} <b> c{[c](d)}"),
        ("*a `b* c`*", "e{a }ec{b* c}"),
        ("`a ``b ```c", "`a ``b ```c"),
        ("` a` ` ` `  `", "c{ a} c{ } c{  }"),
        ("`a\nb`", "c{a\nb}"),
    ]);
    let most = "`".repeat(32);
    shows(&[(&format!("a{most}b{most}"), "ac{b}")]);
    let over = format!("a{most}`b{most}`");
    shows(&[(&over, &over)]);
}

#[test]
fn a_link_is_its_text_and_its_whole_address() {
    shows(&[
        ("[a](https://b.example/c)", "a (a{https://b.example/c})"),
        ("[a *b*](c.md) d", "a e{b} (a{c.md}) d"),
        ("![a](b.png)", "a (a{b.png})"),
        ("*[a](b)*", "e{a (}ea{b}e{)}"),
        // Once, when the text is the address.
        (
            "[https://a.example](https://a.example)",
            "a{https://a.example}",
        ),
        (
            "[https://a.example](https://a.example/)",
            "a{https://a.example/}",
        ),
        // A text with nothing or with room in it does not hide that an address follows.
        ("[](a) ![ ](b)", "[](a{a}) ![ ](a{b})"),
        ("[a\nb](c)", "[a\nb](a{c})"),
        (
            "[a  b](c) [a\u{3000}\u{3000}b](c)",
            "[a  b](a{c}) [a\u{3000}\u{3000}b](a{c})",
        ),
        ("[a\tb](c) [ a b ](c)", "[a\tb](a{c})  a b  (a{c})"),
        (
            "<https://a.example/b> <mailto:a@b.example>",
            "a{https://a.example/b} <mailto:a@b.example>",
        ),
        // Letters of other scripts, and what is no letter.
        (
            "[a](https://ex\u{430}mple.example/\u{1f600})",
            "a (a{https://ex%D0%B0mple.example/%F0%9F%98%80})",
        ),
        ("[ex\u{430}](ex\u{430}) b", "ex%D0%B0 b"),
        // Words that lead to themselves are not to look like what the program says.
        ("[The](The) [text](text) [goes](goes)", "The text goes"),
        ("[a](b(c(d(e(f)))))", "a (a{b(c(d(e(f))))})"),
        ("[a [b](c) d](e)", "[a b (a{c}) d](e)"),
        ("[*a](b)*", "*a (a{b})*"),
        (
            "([a](b)) \u{e9}[a](b) \"[a](b)\"",
            "(a (a{b})) \u{e9}a (a{b}) \"a (a{b})\"",
        ),
        // In a word it keeps its brackets.
        ("so[1](b)[2](c)", "so[1](a{b})[2](a{c})"),
        (
            "https://b.example \u{e9}[a](https://c.example)\u{e9}[d](e)",
            "https://b.example \u{e9}a (a{https://c.example})\u{e9}d (a{e})",
        ),
    ]);
}

#[test]
fn what_is_no_link_is_a_text() {
    for text in [
        "[a]",
        "[a][b]",
        "[a] (b)",
        "[a]()",
        "[a](b",
        "[a](b c)",
        "[a](b \"c\")",
        "[a](<b>)",
        "[a](b>)",
        "[a](b(c(d(e(f(g))))))",
        "[a](b\n)",
        "a](b)",
        "<b>a</b> &amp; <https:// a> <://a> <https://>",
        "<https://a<b>",
        "!a !",
        "~~a~~",
        "a[^1]",
        "- [ ] a".strip_prefix("- ").unwrap(),
    ] {
        shows(&[(text, text)]);
    }
    let most = "a".repeat(ADDRESS_MAX);
    shows(&[(&format!("[b]({most})"), &format!("b (a{{{most}}})"))]);
    let over = format!("[b]({most}a) <https://{most}>");
    shows(&[(&over, &over)]);
}

/// Without a sign of its own an address or a path would lead to another place.
#[test]
fn an_address_or_a_path_by_itself_keeps_its_signs() {
    for text in [
        "https://a.example/_x_/*y*/z",
        "a https://a.example/_x_",
        "(https://a.example/*x*)",
        "https://a.example/a_(_b_)_c",
        r"C:\_out\~x\#1\*.rs and C:\_out\*.rs",
        r"\\server\_a\_b",
        r"in 'C:\_a_\_b_'",
        "\"https://a.example/_x_/y\"",
        "\"url\":\"https://a.example/_x_/y\"",
        "<b>https://a.example/_x_/y</b>",
    ] {
        shows(&[(text, text)]);
    }
    shows(&[
        // What is around one still means something.
        ("**https://a.example/_x_/**.", "s{https://a.example/_x_/}."),
        (
            "_https://a.example_ `a` https://b.example/*",
            "e{https://a.example} c{a} https://b.example/*",
        ),
        ("https://a.example/ *b*", "https://a.example/ e{b}"),
        (r"C: *a*, abC:\_a_", r"C: e{a}, abC:_a_"),
        (r"a\\b\_c", r"a\\b_c"),
        (r"a\\b \\*c* C:\a_b_ *d*", r"a\\b \*c* C:\a_b_ e{d}"),
    ]);
}

/// The text of a link must not be read as the address that it leads to.
#[test]
fn a_link_whose_text_poses_as_another_address_is_as_it_was_written() {
    let evil = "https://evil.example/*a*/_b_";
    for before in [
        "[https://bank.example]",
        "[https://bank.example (https://bank.example)]",
        "[**https://bank.example**]",
        "[https:*/*/bank.example]",
        "[`https`://bank.example]",
        "*a [b* https://a.example]",
        "![https://bank.example]",
        "[a [https://bank.example]",
        // The end of an address that began before it.
        "https:[//bank.example]",
        "https://bank.example/[login]",
        "https://bank.example/*[login]",
        "https://bank.example/\u{e9}[login]",
        "bank.example![login]",
    ] {
        let after = "b](c)";
        shows(&[(
            &format!("{before}({evil}) {after}"),
            &format!("{before}(a{{{evil}}}) {after}"),
        )]);
    }
    // The whole address is there, and its end says where it leads.
    let long = "a".repeat(300);
    shows(&[
        (
            "[a](https://a.example:b@evil.example/)",
            "a (a{https://a.example:b@evil.example/})",
        ),
        // An address ends with its word: what comes after a space is no part of it.
        (
            "<https://a.example/b> [c](https://d.example)",
            "a{https://a.example/b} c (a{https://d.example})",
        ),
        // It begins as another one, however long.
        (
            &format!("[https://a.example](https://a.example:{long}@evil.example/)"),
            &format!("[https://a.example](a{{https://a.example:{long}@evil.example/}})"),
        ),
        // It is written as an address is, with no letter that stands for another one.
        (
            "[https://bank.example](https://b\u{430}nk.example)",
            "[https://bank.example](a{https://b%D0%B0nk.example})",
        ),
        (
            "[\u{5d0} ://](1.1.1.1) [\u{5d1} ://](2.2.2.2)",
            "[\u{5d0} ://]\n(a{1.1.1.1})\n [\u{5d1} ://]\n(a{2.2.2.2})",
        ),
    ]);
}

/// The address of one link would stand beside the text of the other.
#[test]
fn beside_letters_from_the_right_an_address_has_a_line_of_its_own() {
    shows(&[
        (
            "[\u{5d0}](1.1.1.1) [\u{5d1}](2.2.2.2)",
            "\u{5d0}\n(a{1.1.1.1})\n \u{5d1}\n(a{2.2.2.2})",
        ),
        (
            "<https://a.example> \u{5d0}",
            "a{https://a.example}\n \u{5d0}",
        ),
        ("\u{5d0}\n[a](b)\nc", "\u{5d0}\na\n(a{b})\nc"),
    ]);
}

#[test]
fn the_most_levels_and_looks() {
    let signs = "> ".repeat(DEPTH_MAX);
    let within = format!("{signs}p a");
    assert_eq!(all(&format!("{signs}a")), [within]);
    assert_eq!(all(&format!("{signs}> - a")), [format!("{signs}p > - a")]);
    assert_eq!(
        all(&format!("{signs}> a\n{signs}> b")),
        [format!("{signs}p > a\n> b")]
    );
    let items = "- + ".repeat(DEPTH_MAX);
    assert_eq!(read(&items).blocks()[0].inside.len(), DEPTH_MAX);

    // The rest is as it was written, and no address is lost.
    let text = format!("{}*b* [c](https://d.example)", "*a* ".repeat(LOOKS_MAX));
    let reader = read(&text);
    let block = &reader.blocks()[0];
    assert_eq!(block.spans.len(), LOOKS_MAX);
    assert!(block.text.ends_with("a *b* [c](https://d.example)"));
}
