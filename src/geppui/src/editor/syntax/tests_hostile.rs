//! Lines made to take long, or to take much: a line of code may come from a model or a file.
use super::lexer::LOOKED_AT;
use super::*;
use crate::editor::brackets::BracketCache;

/// Lines in `language`, one after the other, and what each byte of them was looked at for.
fn read(language: Language, lines: &[&str]) -> (Vec<Token>, usize) {
    LOOKED_AT.set(0);
    let (mut state, mut tokens) = (LineState::default(), Vec::new());
    for line in lines {
        tokens.clear();
        state = tokenize_line(language, line, state, &mut tokens);
        let ends = tokens.iter().scan(0, |end, token| {
            let before = std::mem::replace(end, token.end);
            Some(before <= token.start && token.start < token.end)
        });
        assert!(ends.into_iter().all(|is_after| is_after), "{language:?}");
        let last = tokens.last().map_or(0, |token| token.end as usize);
        assert!(last <= line.len(), "{language:?}");
    }
    (tokens, LOOKED_AT.get())
}

/// What begins a part of a line in one language or another, and most often does not end it.
const UNITS: [&str; 66] = [
    "a", "é", " ", "\t", ".", ",", ":", ";", "!", "|", "#", "\\", "\"", "'", "`", "``", "/", "/[",
    "/*", "*/", "<", ">", "<a", "<a ", "<a{", "<a>", "</", "<!--", "<!", "<#", "&a", "&a;", "{",
    "}", "{}", "[", "]", "[]", "(", "[a](", "[a][", "[a]:", "![", "*", "*a ", "**a ", "_a ", "~",
    "'\\u{", "\"${\"", "\"$(", "${", "`${", "@\"\"", "r#", "a:", "a{", "a:b;", "\"a\":", "-a ",
    "|1", "'''", "x[a]:", "\u{b}", "\u{a0}", "\u{a0} ",
];

#[test]
fn the_work_on_a_line_grows_with_its_length_alone() {
    const LONG: usize = 4 * 1024;
    let blanks = " ".repeat(LONG / 2);
    let mut most = (0, String::new());
    for language in Language::ALL {
        for before in ["", "{", "<style>", "<script>", &blanks] {
            for unit in UNITS {
                for after in ["", "}", "{", "]", &blanks] {
                    let line = [before, &unit.repeat(LONG / unit.len()), after].concat();
                    let (_, looks) = read(language, &[&line]);
                    let share = looks / line.len();
                    if share > most.0 {
                        most = (
                            share,
                            format!("{language:?}: {before:.9} {unit} {after:.9}"),
                        );
                    }
                }
            }
        }
    }
    // The least that is the square of the length is more than twice that.
    assert!(most.0 <= 64, "{most:?}");
}

/// A closing bracket that closes none is not looked for among those that are open.
#[test]
fn the_work_on_the_brackets_grows_with_the_document_alone() {
    for language in Language::ALL {
        for end in ["", "\n"] {
            for (open, close, pairs) in [
                ("[", "}", 2),
                ("{", "]", 2),
                ("([", "}", 2),
                ("[", "]", 2_002),
                ("{[", "}", 2_002),
            ] {
                let of = |sign: &str| format!("{sign}{end}").repeat(2_000);
                // One of each kind was open and is closed.
                let text = ["{}[]", end, &of(open), &of(close)].concat();
                let buffer = TextBuffer::new(&text);
                let mut syntax = Highlighter::default();
                syntax.set_language(language);
                LOOKED_AT.set(0);
                let index = BracketCache::default().index(1, &buffer, &mut syntax);
                let looks = LOOKED_AT.get();
                assert!(looks <= 64 * 6_000, "{language:?} {open} {close}: {looks}");
                if language == Language::Json {
                    let own = index.brackets.iter().filter(|b| b.open && b.pair.is_some());
                    assert_eq!(own.count(), pairs, "{open} {close}");
                }
            }
        }
    }
}

/// In a thread that has a small stack: one that ends takes the program with it.
#[test]
fn a_line_takes_no_more_of_the_stack_than_it_may() {
    let nested = |levels: usize| ["<a{".repeat(levels), "}".repeat(levels)].concat();
    // As much as a block of a text has room for, and one that is long enough for all its levels to be
    // looked through.
    let lines = [nested(2_047), nested(1_000) + &" a".repeat(128 * 1024)];
    let within = move || {
        for line in &lines {
            let script = format!("<script>{line}");
            for (language, lines) in [
                (Language::JavaScript, vec![line.as_str()]),
                (Language::TypeScript, vec![line]),
                (Language::Html, vec![&script]),
                (Language::Html, vec!["<script>", line]),
                (Language::Markdown, vec!["```js", line]),
                (Language::Markdown, vec!["~~~tsx", line]),
            ] {
                let (tokens, _) = read(language, &lines);
                let tags = tokens.iter().filter(|token| token.kind == TokenKind::Tag);
                assert!(tags.count() >= lexer::DEPTH_MAX, "{language:?}");
            }
        }
    };
    let small = std::thread::Builder::new().stack_size(128 * 1024);
    let read = small.spawn(within).expect("a thread");
    read.join().expect("read");
}

/// Where a line was looked through too often, what was read of it has its colours, and the next line is
/// read as any other.
#[test]
fn the_rest_of_such_a_line_has_no_colours() {
    let line = format!("let a = 1; {}; let b = 2;", "/[".repeat(4_000));
    let (tokens, _) = read(Language::JavaScript, &[&line]);
    assert_eq!(tokens[0].kind, TokenKind::Keyword);
    let last = tokens.last().expect("colours").end as usize;
    assert!(last < line.len() / 2, "{last}");
    let (tokens, _) = read(Language::JavaScript, &[&line, "let a = 1;"]);
    assert_eq!((tokens[0].kind, tokens[0].end), (TokenKind::Keyword, 3));
}

/// A line of code as it is written is read up to its end, however long it is.
#[test]
fn a_long_line_of_plain_code_has_its_colours_up_to_its_end() {
    for (language, part) in [
        (
            Language::JavaScript,
            "const a=<b c={d.map(e=>({f:[e]}))} g=\"h\">{i/j/k}</b>;",
        ),
        (
            Language::TypeScript,
            "function a<T>(b:T[]):T{return b[0]??c(/[/]+/g)}",
        ),
        (Language::Json, "{\"a\": [1, 2, {\"b\": \"c\\n\"}]},"),
        (
            Language::Css,
            "a:hover,.b{color:#fff;margin:0 auto}@media x{c{d:e}}",
        ),
        (
            Language::Html,
            "<a href=\"b\">c &amp; d</a><script>let e = 1;</script>",
        ),
        (
            Language::Markdown,
            "A *b* and **c**, `d` in [e](https://example.com) or f_g < 1. ",
        ),
        (
            Language::Rust,
            "fn a<'b>(c: &'b str) -> char { '\\u{1F600}' } /* d */ ",
        ),
        (
            Language::PowerShell,
            "Get-Item \"${env:A} $b\" | Where-Object { $_.C -eq 'd' }; ",
        ),
        (Language::Yaml, "{a: \"b\", c: [1, true]}, "),
        (Language::Toml, "{ a = \"b\", c = [1, 2] }, "),
    ] {
        let line = part.repeat(200 * 1024 / part.len());
        let (tokens, looks) = read(language, &[&line]);
        let last = tokens.last().expect("colours").end as usize;
        assert!(last + part.len() > line.len(), "{language:?}: {last}");
        assert!(
            looks <= 24 * line.len(),
            "{language:?}: {}",
            looks / line.len()
        );
    }
}
