//! How each kind of block looks, and what assistive technology has of it.
use gpui::{Bounds, FontStyle, FontWeight, Hsla, Role, TestAppContext, point, px};

use super::block::{above, behind_code, fainter, runs};
use super::tests_code::{open, shown};
use super::tests_parts::read;
use crate::{Theme, labels};

/// The ratio between two colours, from 1 to 21, as readable text is measured by: 4.5 is the least for a
/// text of a normal size.
fn contrast(text: Hsla, behind: Hsla) -> f32 {
    let light = |color: Hsla| {
        let color = color.to_rgb();
        let part = |c: f32| {
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * part(color.r) + 0.7152 * part(color.g) + 0.0722 * part(color.b)
    };
    let (text, behind) = (light(text), light(behind));
    (text.max(behind) + 0.05) / (text.min(behind) + 0.05)
}

#[test]
fn the_fainter_text_is_as_readable_as_a_text_must_be() {
    for (name, theme) in [("light", Theme::light()), ("dark", Theme::dark())] {
        let surfaces = [
            ("canvas", theme.canvas),
            ("region", theme.region),
            ("workspace", theme.workspace),
            ("surface", theme.surface),
            ("elevated", theme.elevated),
            // The code block, and code in a line of a quotation.
            ("input", theme.input),
            ("behind code", behind_code(&theme)),
        ];
        for (place, surface) in surfaces {
            for text in [fainter(&theme), theme.text] {
                let contrast = contrast(text, surface);
                assert!(contrast >= 4.5, "{contrast} on {place} of the {name} theme");
            }
        }
        assert_ne!(fainter(&theme), theme.text);
        // It is not the colour of something that can be pressed.
        assert_ne!(fainter(&theme), theme.accent);
    }
}

#[gpui::test]
fn each_part_of_a_line_has_its_look(cx: &mut TestAppContext) {
    let text =
        "a **b *c*** `d` [e](https://example.com/f)\n\n> g [h](https://example.com/i)\n\n# j";
    let blocks = read(text);
    let mut view = open(cx, "");
    let theme = crate::testing::appearance().theme();
    let looks = view.update(|_, _, cx| [0, 1, 2].map(|at| runs(&blocks[at], &theme, cx)));
    let part = |block: usize, words: &str| {
        let at = blocks[block].text.find(words).expect("it is in the text");
        let mut end = 0;
        let own = looks[block].iter().find(|run| {
            end += run.len;
            at < end
        });
        own.expect("each byte has a look").clone()
    };
    let total = |block: usize| looks[block].iter().map(|run| run.len).sum::<usize>();
    assert!((0..3).all(|block| total(block) == blocks[block].text.len()));
    let plain = part(0, "a ");
    assert_eq!(
        (plain.color, plain.font.weight),
        (theme.text, FontWeight::NORMAL)
    );
    assert_eq!(part(0, "b ").font.weight, FontWeight::BOLD);
    let both = part(0, "c").font;
    assert_eq!(
        (both.weight, both.style),
        (FontWeight::BOLD, FontStyle::Italic)
    );
    let code = part(0, "d");
    assert_eq!(code.background_color, Some(behind_code(&theme)));
    assert_ne!(code.font.family, plain.font.family);
    // What a link says is a text, and its address stands back. Nothing is underlined.
    assert_eq!(part(0, "e").color, theme.text);
    assert_eq!(part(0, "example").color, fainter(&theme));
    assert!(looks.iter().flatten().all(|run| run.underline.is_none()));
    // All of a quotation stands back.
    assert!(looks[1].iter().all(|run| run.color == fainter(&theme)));
    assert_eq!(looks[2][0].font.weight, FontWeight::BOLD);
}

#[test]
fn blocks_stand_apart_and_those_of_a_list_closer() {
    let long = "x ".repeat(6000);
    let blocks = read(&format!("a\n\n- b\n- c\n\n  d\n\ne\n\n{long}\n\n> f"));
    let spaces: Vec<f32> = (0..blocks.len()).map(|at| above(&blocks, at)).collect();
    // The rest of a block that is too long for one follows it without a space.
    assert_eq!(spaces, [0.0, 8.0, 4.0, 4.0, 8.0, 8.0, 0.0, 8.0]);
}

#[gpui::test]
fn a_block_says_what_it_is(cx: &mut TestAppContext) {
    let text = "## a\n\nb\n\n- c\n  1. d\n\n> e\n\n```rust\nf\n```\n\n```\ng\n```\n\n| h |\n|---|\n\n---\n";
    let mut view = open(cx, text);
    let mut said = |id: &str| {
        let shown = shown(&mut view, id);
        (
            shown.role,
            shown.name.unwrap_or_default().to_string(),
            shown.level,
        )
    };
    assert_eq!(said("page-0"), (Some(Role::Heading), "a".into(), Some(2)));
    assert_eq!(said("page-1"), (Some(Role::Paragraph), "b".into(), None));
    assert_eq!(said("page-2"), (Some(Role::ListItem), "c".into(), Some(1)));
    assert_eq!(
        said("page-3"),
        (Some(Role::ListItem), "1. d".into(), Some(2))
    );
    assert_eq!(said("page-4"), (Some(Role::Paragraph), "e".into(), None));
    assert_eq!(
        said("page-lines-5"),
        (Some(Role::Group), "Code, Rust".into(), None)
    );
    assert_eq!(
        said("page-lines-6"),
        (Some(Role::Group), "Code".into(), None)
    );
    assert_eq!(
        said("page-lines-7"),
        (Some(Role::Group), "Table".into(), None)
    );
    // A rule says nothing.
    assert_eq!(said("page-8"), (None, String::new(), None));
    let quoted = shown(&mut view, "page-4").description;
    assert_eq!(quoted.as_deref(), Some("Quotation"));
    assert_eq!(shown(&mut view, "page-1").description, None);
    let code = shown(&mut view, "page-lines-5").value;
    assert_eq!(code.as_deref(), Some("f"));
    // A table has no control, and code has its copy.
    assert!(view.exists("page-copy-6") && !view.exists("page-copy-7"));
}

#[gpui::test]
fn each_level_goes_further_in(cx: &mut TestAppContext) {
    let mut view = open(cx, "a\n\n> b\n\n- c\n\n  d\n  - e\n\n1. f\n9999. g\n");
    let left: Vec<_> = (0..7)
        .map(|at| view.bounds(&format!("page-{at}")).left())
        .collect();
    let far = left[6];
    assert_eq!(left[..6], [0.0, 12.0, 24.0, 24.0, 48.0, 24.0].map(px));
    // A long number is whole, and its text begins after it.
    assert!(far > px(24.0));
    let right: Vec<_> = (0..7)
        .map(|at| view.bounds(&format!("page-{at}")).right())
        .collect();
    assert_eq!(right, [px(400.0); 7]);
}

#[gpui::test]
fn a_text_that_was_cut_says_so_at_its_end(cx: &mut TestAppContext) {
    let mut view = open(cx, "a");
    assert!(!view.exists("page-end"));
    view.update(|page, _, cx| {
        page.text.set_cut(true);
        cx.notify();
    });
    let words = view.read(|_, cx| labels(cx).rich_text.cut.clone());
    assert_eq!(shown(&mut view, "page-end").name, Some(words));
    // It stays at the end of a text whose blocks change.
    let blocks = read("a\n\nb");
    view.update(|page, _, cx| {
        page.text.set_from(0, blocks);
        cx.notify();
    });
    assert!(view.bounds("page-end").top() >= view.bounds("page-1").bottom());
    assert_eq!(view.read(|page, _| page.text.key(2)), u32::MAX);
    view.update(|page, _, cx| {
        page.text.set_cut(false);
        cx.notify();
    });
    assert!(!view.exists("page-end"));
}

/// A letter can carry marks that are higher than its line. What is drawn of a block, such as the fill
/// behind its code, ends where the block does.
#[gpui::test]
fn nothing_of_a_first_line_is_drawn_above_its_block(cx: &mut TestAppContext) {
    let mut view = open(cx, "a\n\n`b`\n\n> - `c`\n\n# `d`\n\ne");
    let fill = behind_code(&crate::testing::appearance().theme());
    let (from, to) = (view.bounds("before").bottom(), view.bounds("after").top());
    let (scale, masks) = view.update(|_, window, _| {
        let text = Bounds::from_corners(point(px(0.0), from), point(px(400.0), to));
        let text = text.scale(window.scale_factor());
        let fills = window.painted_quads().into_iter();
        let fills = fills.filter(|own| own.background == fill.into());
        // The buttons around the text have the same fill.
        let fills = fills.filter(|own| own.bounds.is_contained_within(&text));
        let masks: Vec<_> = fills.map(|own| own.content_mask.bounds).collect();
        (window.scale_factor(), masks)
    });
    let places = ["page-1", "page-2", "page-3"].map(|id| view.bounds(id).scale(scale));
    assert_eq!(masks, places);
}

#[gpui::test]
fn the_line_of_a_quotation_goes_on_beside_all_its_blocks(cx: &mut TestAppContext) {
    let mut view = open(cx, "> a\n>\n> - b\n>\n>   c\n\nd\n\n> e");
    let line = crate::testing::appearance().theme().input_border;
    let lines = |view: &mut crate::testing::ViewTest<_>| {
        view.update(|_, window, _| {
            let scale = window.scale_factor();
            let lines = window.painted_quads().into_iter();
            let lines = lines.filter(|own| own.background == line.into());
            let ends = lines.map(|own| own.bounds);
            let ends = ends.map(|own| [own.top(), own.bottom()].map(|y| y.as_f32() / scale));
            ends.collect::<Vec<_>>()
        })
    };
    let own = lines(&mut view);
    let place = |view: &mut crate::testing::ViewTest<_>, id: &str| {
        let bounds = view.bounds(id);
        [bounds.top(), bounds.bottom()].map(|y| y.as_f32())
    };
    let [a, c, e] = ["page-0", "page-2", "page-4"].map(|id| place(&mut view, id));
    assert_eq!(own.len(), 4);
    // From the first block to the last, with none of the space before the first.
    assert_eq!((own[0][0], own[2][1]), (a[0], c[1]));
    assert_eq!((own[0][1], own[1][1]), (own[1][0], own[2][0]));
    assert_eq!(own[3], e);
}
