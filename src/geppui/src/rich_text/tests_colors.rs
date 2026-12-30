//! The colours of code, and how much of it is read and painted for them.
use gpui::{Hsla, ScrollDelta, ScrollEvent, TestAppContext, point, px};

use super::BlockKind;
use super::code_lines::drawn;
use super::code_row::{PAINTED, PIECE};
use super::colors::Colors;
use super::limits::LOOKED_AT;
use super::parts::{Lines, Part};
use super::shown::{Code, language};
use super::tests_code::{Page, open, open_flow, paragraphs, shown};
use super::tests_parts::read;
use crate::Theme;
use crate::editor::SyntaxColors;
use crate::editor::syntax::{Language, LineState, TokenKind, tokenize_line};
use crate::testing::ViewTest;
use crate::theme::contrast;

const KINDS: [TokenKind; 20] = {
    use TokenKind as K;
    [
        K::Comment,
        K::String,
        K::Escape,
        K::Number,
        K::Keyword,
        K::Type,
        K::Function,
        K::Property,
        K::Operator,
        K::Tag,
        K::Attribute,
        K::Heading,
        K::Emphasis,
        K::Strong,
        K::Code,
        K::Link,
        K::Constant,
        K::Regex,
        K::Variable,
        K::Meta,
    ]
};

#[test]
fn each_colour_of_code_can_be_read_on_its_ground() {
    for theme in [Theme::light(), Theme::dark()] {
        let syntax = SyntaxColors::standard(theme.brightness);
        let mut nearer = Vec::<Hsla>::new();
        for language in Language::ALL {
            let mut colors = Colors::of(language, &theme);
            assert_eq!(colors.color(None), theme.text);
            for kind in KINDS {
                let own = syntax.color(language, kind, theme.text);
                let color = colors.color(Some(kind));
                assert_eq!((own.a, color.a), (1.0, 1.0));
                let is_readable = contrast(own, theme.input) >= 4.5;
                assert!(contrast(color, theme.input) >= 4.5, "{language:?} {kind:?}");
                // One that can be read is as in the editor. Another is as near to it as it can be, and is
                // still not that of the text.
                assert_eq!(color == own, is_readable, "{language:?} {kind:?}");
                assert_eq!(color == theme.text, own == theme.text);
                if !is_readable && !nearer.contains(&own) {
                    assert!(contrast(color, theme.input) < 5.0, "{language:?} {kind:?}");
                    nearer.push(own);
                }
            }
        }
        assert!(!nearer.is_empty());
    }
}

/// What a line shows of each kind.
fn parts(name: Language, line: &str) -> Vec<(String, Option<TokenKind>)> {
    let mut tokens = Vec::new();
    tokenize_line(name, line, LineState::default(), &mut tokens);
    let (text, parts) = drawn(line, &tokens);
    let mut at = 0;
    let parts = parts.into_iter().map(|(len, kind)| {
        at += len;
        (text[at - len..at].replace('\u{200e}', "|"), kind)
    });
    let parts = parts.collect();
    assert_eq!(at, text.len());
    parts
}

#[test]
fn what_is_drawn_in_place_of_a_character_has_its_colour() {
    use TokenKind as K;
    let own = |text: &str, kind| (text.to_owned(), kind);
    assert_eq!(
        parts(Language::Rust, "\tlet a = \"\u{5d0}\";\t// b"),
        [
            own("    ", None),
            own("let", Some(K::Keyword)),
            own(" a ", None),
            own("=", Some(K::Operator)),
            own(" ", None),
            own("\"|\u{5d0}|\"", Some(K::String)),
            own(";", Some(K::Operator)),
            own("    ", None),
            own("// b", Some(K::Comment)),
        ]
    );
    assert_eq!(parts(Language::PlainText, "let a"), [own("let a", None)]);
    assert_eq!(parts(Language::Rust, ""), []);
}

fn lines(text: &crate::RichText) -> Vec<Lines> {
    let shown = text.shown.borrow();
    let lines = shown.parts.iter().filter_map(|part| match part {
        Part::Lines(lines) => Some(lines.clone()),
        _ => None,
    });
    lines.collect()
}

/// A comment that goes on in the next block has its colour there.
#[test]
fn a_block_goes_on_as_the_one_before_it_ended() {
    let rest = "a\n".repeat(200);
    for (name, is_comment) in [("rust", true), ("text", false)] {
        let blocks = read(&format!("```{name}\n/*\n{rest}*/\nlet a;\n```\n"));
        assert!(matches!(blocks[0].kind, BlockKind::Code(_)) && blocks.len() == 4);
        let text = crate::RichText::new("text");
        text.set_from(0, blocks.clone());
        text.shown.borrow_mut().codes.entry(0).or_default().is_open = true;
        text.set_growing(true);
        let lines = lines(&text);
        let mut code = Code::default();
        let mut starts = |at: usize| code.start(&blocks, &lines[at]);
        // In any order: each is asked for when it comes into view.
        let found = [3, 1, 0, 2].map(|at| starts(at) != LineState::default());
        assert_eq!(found, [is_comment, is_comment, false, is_comment]);
        assert_eq!(language(&blocks[3]) == Language::Rust, is_comment);
    }
}

/// The text is another one, and what was known of the code before it says nothing.
#[test]
fn a_block_goes_on_as_the_one_that_is_there_now() {
    let text = crate::RichText::new("text");
    let rest = "a\n".repeat(100);
    let starts_in = |first: &str| {
        text.set_from(0, read(&format!("```rust\n{first}\n{rest}```\n")));
        let lines = lines(&text);
        let shown = &mut *text.shown.borrow_mut();
        let code = shown.codes.entry(0).or_default();
        code.is_open = true;
        lines
            .get(1)
            .map(|lines| code.start(&shown.blocks, lines) != LineState::default())
    };
    // It is folded the first time.
    assert_eq!(starts_in("/*"), None);
    let found = ["/*", "//", "/*"].map(starts_in);
    assert_eq!(found, [Some(true), Some(false), Some(true)]);
}

/// So a code of the longest text is gone through once, and not in each frame.
#[gpui::test]
fn a_letter_more_reads_the_last_block_alone(cx: &mut TestAppContext) {
    let code = "let a = 1; // b\n".repeat(2000);
    let mut view = open_flow(cx, &format!("{}```rust\n{code}l", paragraphs(9)));
    let to_the_end = |view: &mut ViewTest<Page>| {
        view.update(|page, _, cx| {
            page.state.scroll_to_end();
            cx.notify();
        });
    };
    to_the_end(&mut view);
    view.click("page-fold-9");
    to_the_end(&mut view);
    let mut cost = |piece: &str| {
        LOOKED_AT.set(0);
        view.update(|page, _, cx| page.push(piece, cx));
        LOOKED_AT.get()
    };
    // The last block has room for 64 lines. It is measured, and laid out.
    let most = 2 * 64 * "let a = 1; // b\n".len();
    let costs = [cost("e"), cost("t"), cost("")];
    assert!(costs[0] <= most && costs[1] <= most, "{costs:?}");
    assert_eq!(costs[2], 0);
}

/// A line may be 8 KiB long, and a text has many: a frame paints what is in view of them.
#[gpui::test]
fn a_frame_paints_the_part_of_a_long_line_that_is_in_view(cx: &mut TestAppContext) {
    let long = format!("{}\n", "word ".repeat(1600));
    let mut view = open(cx, &format!("```rust\n{}```\n", long.repeat(4)));
    let painted = |view: &mut ViewTest<Page>, by: f32| {
        PAINTED.set(0);
        view.update(|page, _, cx| {
            page.text.shown.borrow().codes[&0].side.go(px(by));
            cx.notify();
        });
        PAINTED.take()
    };
    let width = shown(&mut view, "page-lines-0").bounds.size.width;
    let letter = view.update(|_, window, cx| {
        let font = crate::fonts(cx).mono.font(gpui::FontWeight::NORMAL);
        let system = window.text_system();
        let size = crate::metrics(window, cx).px(12.0);
        system.ch_advance(system.resolve_font(&font), size)
    });
    // Those in view, with a piece at each end that is cut by an edge.
    let most = 4 * ((width / letter.unwrap_or(px(1.0))) as usize + 2 * PIECE);
    for by in [0.0, 3000.0, 1.0e6] {
        let painted = painted(&mut view, by);
        assert!(
            (4 * 40..=most).contains(&painted),
            "{painted} of {most} at {by}"
        );
    }
    assert_eq!(painted(&mut view, -1.0e6), painted(&mut view, 0.0));
}

#[gpui::test]
fn a_frame_paints_the_lines_in_view_of_a_block(cx: &mut TestAppContext) {
    let code = format!("```rust\n{}```\n", "let a;\n".repeat(60));
    let mut view = open_flow(cx, &format!("{code}{}", paragraphs(40)));
    view.click("page-fold-0");
    let block = view.bounds("page-lines-0").size.height;
    let painted = |view: &mut ViewTest<Page>| {
        PAINTED.set(0);
        view.update(|_, _, cx| cx.notify());
        PAINTED.take() / "let a;".len()
    };
    let place = view.bounds("flow");
    let seen = (place.size.height / block * 60.0) as usize;
    assert!(seen < 35, "{seen}");
    let lines = painted(&mut view);
    assert!((seen - 3..=seen + 2).contains(&lines), "{lines} of {seen}");
    // Its last ones alone, when it goes out of view above.
    let by = view.bounds("page-lines-0").bottom() - place.top() - px(90.0);
    view.cx().simulate_event(ScrollEvent {
        position: place.center(),
        delta: ScrollDelta::Pixels(point(px(0.0), -by)),
        ..Default::default()
    });
    view.settle();
    let lines = painted(&mut view);
    assert!((4..=7).contains(&lines), "{lines} lines");
}
