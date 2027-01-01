//! What of a name and of a path is a mark, and the order of the parts of a path.
use gpui::{Pixels, TestAppContext, Window, px};

use super::*;
use crate::question::tests::page;
use crate::wrapped_text;

#[track_caller]
fn is(text: &str, shown: &str) {
    let parts = if text.contains(PARTS) { PARTS } else { &[] };
    let marked = marked(text.to_owned().into(), parts);
    assert_eq!(marked, shown, "{text:?}");
    let as_many = text.chars().count() == shown.chars().count();
    assert!(as_many, "one character for one");
}

#[test]
fn what_nobody_sees_is_a_mark() {
    for hidden in [
        '\u{200b}',
        '\u{200c}',
        '\u{200d}',
        '\u{200e}',
        '\u{202e}',
        '\u{2060}',
        '\u{feff}',
        '\u{ad}',
        '\u{34f}',
        '\u{180e}',
        '\u{fe0f}',
        '\u{e0061}',
        '\u{0}',
        '\n',
        '\t',
        '\u{2028}',
        '\u{17b4}',
        '\u{fff0}',
        '\u{1d173}',
        '\u{e000}',
    ] {
        is(&format!("my{hidden}app"), "my\u{fffd}app");
        is(&format!("{hidden}"), "\u{fffd}");
    }
}

/// A blank that is not a space, and a letter that looks like one.
#[test]
fn what_looks_like_a_space_is_a_mark() {
    for blank in [
        '\u{a0}', '\u{2003}', '\u{202f}', '\u{3000}', '\u{3164}', '\u{2800}',
    ] {
        is(&format!("my{blank}app"), "my\u{fffd}app");
    }
}

/// What joins two letters, or chooses how one looks, has no place after a letter that needs none, in
/// whatever script that is.
#[test]
fn what_joins_nothing_is_a_mark() {
    for letter in ['a', '\u{e3}', '\u{416}', '\u{5d0}', '\u{8cc7}'] {
        for joins in ['\u{200c}', '\u{200d}', '\u{fe0f}'] {
            is(&format!("{letter}{joins}b"), &format!("{letter}\u{fffd}b"));
        }
    }
}

/// More marks over one letter than any script writes would cover the lines around it.
#[test]
fn too_many_marks_over_a_letter_stand_beside_it() {
    let over = |times: usize| "\u{301}".repeat(times);
    is(&format!("a{}b", over(4)), &format!("a{}b", over(4)));
    let more = format!("a{}{}b", over(4), "\u{fffd}".repeat(3));
    is(&format!("a{}b", over(7)), &more);
}

/// A font that does nothing with it draws two names alike: a word that is parted, a family, a letter or a
/// heart that has more than one look, a flag.
#[test]
fn what_joins_or_chooses_a_look_is_a_mark_where_it_has_a_use_too() {
    is(
        "\u{645}\u{6cc}\u{200c}\u{62e}",
        "\u{645}\u{6cc}\u{fffd}\u{62e}",
    );
    let family = "\u{1f469}\u{fffd}\u{1f469}\u{fffd}\u{1f467}";
    is(&family.replace('\u{fffd}', "\u{200d}"), family);
    // Also at the end, where in a text that grows its letter may still come.
    is("\u{6cc}\u{200c}", "\u{6cc}\u{fffd}");
    is("\u{2764}\u{fe0f}", "\u{2764}\u{fffd}");
    is("1\u{fe0f}\u{20e3}", "1\u{fffd}\u{20e3}");
    is("\u{845b}\u{e0100}\u{57ce}", "\u{845b}\u{fffd}\u{57ce}");
    is("\u{8fbb}\u{fe00}", "\u{8fbb}\u{fffd}");
    let england = "\u{e0067}\u{e0062}\u{e0065}\u{e006e}\u{e0067}\u{e007f}";
    let marks = "\u{fffd}".repeat(6);
    is(&format!("\u{1f3f4}{england}"), &format!("\u{1f3f4}{marks}"));
}

/// Spaces that nobody would see, or count.
#[test]
fn a_space_at_an_end_or_beside_another_is_a_mark() {
    let mark = "\u{fffd}";
    let shown = [
        ("my app", "my app".to_owned()),
        (" ", mark.into()),
        ("   ", mark.repeat(3)),
        (" app", format!("{mark}app")),
        ("app ", format!("app{mark}")),
        ("my  app", format!("my{mark}{mark}app")),
        ("/home/ana/my app", "/home/ana/my app".into()),
        ("/home/ana /app", format!("/home/ana{mark}/app")),
        ("C:\\ ana\\app ", format!("C:\\{mark}ana\\app{mark}")),
        ("/ /", format!("/{mark}/")),
    ];
    for (text, shown) in shown {
        is(text, &shown);
    }
    // A name has no parts.
    let shown = "one\u{200b}\u{a0}/\u{200b}\u{a0}two";
    assert_eq!(shown_name("one / two".into()), shown);
}

/// A space that is seen between two words, and between two numbers.
#[test]
fn a_space_goes_with_what_follows_it() {
    assert_eq!(shown_name("my app".into()), "my\u{200b}\u{a0}app");
    let (place, shown) = ("/a b/2024 12", "/a\u{200b}\u{a0}b/2024\u{200b}\u{2007}12");
    assert_eq!(shown_place(place.into()), shown);
    assert_eq!(shown_place("/a/b".into()), "/a/b");
}

/// The lines of `text` in a place with room for so many letters: as the framework cuts them, and as
/// the library does it for a text with letters from the right.
fn lines(text: &SharedString, letters: usize, window: &Window) -> [Vec<String>; 2] {
    let size = px(10.0);
    let whole = |width: Option<Pixels>| {
        let run = window.text_style().to_run(text.len());
        let system = window.text_system();
        let lines = system.shape_text(text.clone(), size, &[run], width, None);
        lines.expect("a text").remove(0)
    };
    let all = whole(None).unwrapped_layout.width;
    let width = all / text.chars().count() as f32 * letters as f32;
    let line = whole(Some(width));
    let mut ends: Vec<_> = line
        .wrap_boundaries
        .iter()
        .map(|end| line.unwrapped_layout.runs[end.run_ix].glyphs[end.glyph_ix].index)
        .collect();
    ends.push(text.len());
    let mut from = 0;
    let framework = ends.into_iter().map(|end| {
        let line = text[from..end].to_owned();
        from = end;
        line
    });
    let own = wrapped_text(text.clone()).lines(size, width, window);
    let own = own.into_iter().map(|(line, _)| line.to_string());
    [framework.collect(), own.collect()]
}

/// What a person sees of a line: not the room at its end.
fn seen(line: &str) -> &str {
    line.trim_end_matches(['\u{200b}', '\u{a0}', '\u{2007}', ' '])
}

/// Two paths that differ by a space where a line ends do not look the same.
#[gpui::test]
fn a_space_is_seen_where_a_line_ends(cx: &mut TestAppContext) {
    let mut view = page(cx);
    let with = [
        "C:\\work\\contoso- portal",
        "C:\\work\\contoso portal\\2024 12",
        "C:\\\u{5d0}\u{5d1}- \u{5d2}\u{5d3} \u{5d4}\\my notes",
    ];
    view.update(|_, window, _| {
        for place in with {
            let place = SharedString::from(place);
            let without = place.replace(' ', "");
            for letters in 4..40 {
                let [with, without] = [place.clone(), without.clone().into()]
                    .map(|place| lines(&shown_place(place), letters, window));
                for (with, without) in with.iter().zip(&without) {
                    let [with, without] = [with, without]
                        .map(|lines| lines.iter().map(|line| seen(line)).collect::<Vec<_>>());
                    assert_ne!(with, without, "{letters}");
                    // No line has room at its end that nobody sees.
                    let spaces = with.concat().matches(['\u{a0}', '\u{2007}']).count();
                    assert_eq!(spaces, place.matches(' ').count(), "{letters}: {with:?}");
                }
            }
        }
    });
}

#[test]
fn a_name_is_as_it_is_written() {
    for own in [
        "my app",
        "/home/ana/anotações",
        "\u{5d0}\u{5d1}",
        // The wide space of a Japanese name.
        "\u{8cc7}\u{3000}\u{6599}",
    ] {
        is(own, own);
    }
}

/// The parts of a path stand one after the other whatever each is written in.
#[test]
fn a_part_from_the_right_ends_with_a_letter_from_the_left() {
    let same = "/home/ana/notes";
    assert_eq!(in_order(same.into()), same);
    let mixed = "C:\\\u{5d0}1\\2\\\u{5d1}";
    let shown = "C:\\\u{5d0}1\u{200e}\\2\\\u{5d1}\u{200e}";
    assert_eq!(in_order(mixed.into()), shown);
}
