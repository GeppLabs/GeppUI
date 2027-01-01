use super::{LOOKS, OVER, REGION, REGIONS, after, before, has_its_use, joiner, parts};

/// The joiners of `text` that do what they are for, one letter for each.
fn uses(text: &str) -> String {
    let joiners = text.char_indices().filter(|(_, c)| joiner(*c));
    joiners
        .map(|(at, _)| if has_its_use(text, at) { 'y' } else { 'n' })
        .collect()
}

#[test]
fn a_joiner_has_its_use_where_it_joins() {
    for (text, found) in [
        // Letters of a script that joins them, with a mark between or without.
        ("\u{6cc}\u{200c}\u{62e}", "y"),
        ("\u{915}\u{94d}\u{200d}\u{937}", "y"),
        ("\u{9b0}\u{200d}\u{9cd}\u{9af}", "y"),
        // Pictures of several, how one looks, and a key.
        ("\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}", "yy"),
        ("\u{2764}\u{fe0f}\u{200d}\u{1f525}", "yy"),
        ("\u{1f44d}\u{1f3fd}\u{200d}\u{2642}\u{fe0f}", "yy"),
        ("1\u{fe0f}\u{20e3}*\u{fe0f}\u{20e3}", "yy"),
        // One of the ways to write a letter of Han: nobody sees it where the font knows no other.
        ("\u{845b}\u{e0100}\u{57ce}", "n"),
        ("\u{9089}\u{e01ef}", "n"),
        ("\u{4e0d}\u{fe00}", "n"),
        // Nothing after it that it could join or part: the end, a blank, a digit, another script.
        ("\u{6cc}\u{200c}", "n"),
        ("\u{6cc}\u{200c} \u{62e}", "n"),
        ("\u{6cc}\u{200c}\u{6f1}", "n"),
        ("\u{6cc}\u{200c}a", "n"),
        ("\u{1f468}\u{200d}", "n"),
        ("\u{1f468}\u{200d}a", "n"),
        // Scripts in which nothing joins two letters.
        ("\u{e01}\u{200d}\u{e02}", "n"),
        ("\u{f40}\u{200c}\u{f41}", "n"),
        // Signs with one look: a letter's, or that of a picture.
        ("\u{2318}\u{fe0f}\u{2318}", "n"),
        ("\u{2318}\u{200d}\u{2318}", "n"),
        ("\u{1f600}\u{fe0f}", "n"),
        // Nothing before it, a letter that never joins, a digit that is no key.
        ("\u{200d}a", "n"),
        ("a\u{200d}\u{200c}\u{fe0f}\u{fe00}\u{e0100}b", "nnnnn"),
        ("1\u{fe0f}2", "n"),
        ("\u{1f468}\u{200c}\u{1f467}", "n"),
        // Each once, and none after one that is a mark.
        ("\u{2764}\u{fe0f}\u{fe0f}\u{200d}", "ynn"),
        ("\u{2764}\u{200d}\u{200d}\u{2764}", "nn"),
        ("\u{6cc}\u{200c}\u{200c}\u{62e}", "nn"),
        ("\u{2764}\u{fe01}\u{fe0f}", "nn"),
        ("\u{2764}\u{fe01}\u{200d}\u{1f525}", "nn"),
        ("\u{2764}\u{301}\u{fe0f}", "n"),
    ] {
        assert_eq!(uses(text), found, "{text:?}");
    }
    let other = "a\u{301}\u{fe0f}";
    assert!(!has_its_use(other, 1), "no joiner");
}

/// One U+00AD or U+200B between two letters says where the word may go on. Anywhere else, and beside another
/// one, it says nothing.
#[test]
fn one_between_two_letters_parts_a_word() {
    let is_one = |before: char, c: char, after: char| parts(Some(before), c, Some(after));
    for c in ['\u{ad}', '\u{200b}'] {
        // With a mark over the letter before it too, as in Thai.
        for (before, after) in [
            ('a', 'b'),
            ('\u{e49}', '\u{e02}'),
            ('\u{6f22}', '\u{5b57}'),
            ('\u{301}', 'b'),
        ] {
            assert!(is_one(before, c, after), "{before:?} {c:?} {after:?}");
        }
        for (before, after) in [
            ('1', 'b'),
            ('a', '1'),
            ('a', ' '),
            ('/', 'a'),
            ('a', '\u{301}'),
            ('\u{915}', '\u{941}'),
            ('a', '\u{ad}'),
            ('\u{200b}', 'a'),
            ('\u{200d}', 'a'),
            ('\u{17b4}', 'a'),
            ('\u{fe0f}', 'a'),
        ] {
            assert!(!is_one(before, c, after), "{before:?} {c:?} {after:?}");
        }
        assert!(!parts(None, c, Some('a')) && !parts(Some('a'), c, None));
    }
    assert!(!is_one('a', '\u{2060}', 'b') && !is_one('a', '-', 'b'));
}

/// A table that is not in order would miss some of what it has.
#[test]
fn the_tables_are_in_order() {
    for table in [OVER, LOOKS] {
        assert!(table.is_sorted() && table.len() % 2 == 0);
        // Two ranges that touch would be one.
        let (gaps, _) = table[1..].as_chunks::<2>();
        assert!(gaps.iter().all(|[end, begin]| end + 1 < *begin));
    }
    let count: u32 = LOOKS.chunks(2).map(|range| range[1] - range[0] + 1).sum();
    assert_eq!(count, 359, "of the 371 of Unicode 16.0 twelve are keys");
}

/// What a tag says nobody sees, but for the flags that are made of one.
#[test]
fn only_the_flag_of_a_region_has_letters_that_nobody_sees() {
    for region in REGIONS {
        let marks = "y".repeat(usize::from(REGION));
        assert_eq!(region.chars().count(), usize::from(REGION));
        assert_eq!(uses(&format!("a\u{1f3f4}{region}b")), marks);
        // It has one region, after its flag and whole.
        assert_eq!(
            uses(&format!("\u{1f3f4}{region}{region}")),
            marks + "nnnnnn"
        );
        for text in [
            region.to_owned(),
            format!("a{region}"),
            format!("\u{1f3f3}{region}"),
            format!("\u{1f3f4}\u{301}{region}"),
            // It has one look alone, so nothing chooses it.
            format!("\u{1f3f4}\u{fe0f}{region}"),
            format!("\u{1f3f4}a{region}"),
            format!("\u{1f3f4}{}", region.trim_end_matches('\u{e007f}')),
            format!("\u{1f3f4}\u{e0067}{region}"),
        ] {
            assert!(!uses(&text).contains('y'), "{text:?}");
        }
    }
    let hidden: String = "ignore".bytes().map(tag).collect();
    for text in [
        format!("a{hidden}"),
        format!("\u{1f3f4}{hidden}\u{e007f}"),
        hidden,
    ] {
        assert!(!uses(&text).contains('y'), "{text:?}");
    }
}

fn tag(letter: u8) -> char {
    char::from_u32(0xe0000 + u32::from(letter)).expect("a letter of ASCII has a tag")
}

/// However many come one after the other, few are looked at for each.
#[test]
fn what_comes_after_many_marks_joins_nothing() {
    let far = |marks: usize| format!("\u{915}{}\u{200d}\u{937}", "\u{93c}".repeat(marks));
    assert_eq!(uses(&far(super::NEAR - 1)), "y");
    assert_eq!(uses(&far(super::NEAR)), "n");
}

/// The signs of `text`, each found from its beginning, and found again from its end.
fn signs(text: &str) -> Vec<&str> {
    let (mut found, mut at) = (Vec::new(), 0);
    while at < text.len() {
        let end = after(text, at);
        assert_eq!(before(text, end), at, "{text:?} back from {end}");
        // From within a sign, back to its beginning.
        for inside in (at + 1..end).filter(|inside| text.is_char_boundary(*inside)) {
            assert_eq!(before(text, inside), at, "{text:?} from {inside}");
        }
        found.push(&text[at..end]);
        at = end;
    }
    found
}

#[test]
fn a_sign_is_all_that_is_drawn_as_one() {
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
    let scotland = format!("\u{1f3f4}{}", REGIONS[1]);
    for (text, parts) in [
        ("", vec![]),
        ("ab ", vec!["a", "b", " "]),
        ("e\u{301}e", vec!["e\u{301}", "e"]),
        // A word that has four marks over one letter; the fifth is a sign of its own.
        (
            "\u{101b}\u{103d}\u{103e}\u{1036}\u{1037}x",
            vec!["\u{101b}\u{103d}\u{103e}\u{1036}\u{1037}", "x"],
        ),
        (
            "e\u{301}\u{302}\u{303}\u{304}\u{305}x",
            vec!["e\u{301}\u{302}\u{303}\u{304}", "\u{305}", "x"],
        ),
        (family, vec![family]),
        ("\u{1f468}\u{1f469}", vec!["\u{1f468}", "\u{1f469}"]),
        ("\u{1f468}\u{200d}a", vec!["\u{1f468}", "\u{200d}", "a"]),
        (
            "\u{1f44d}\u{1f3fd}\u{1f44d}",
            vec!["\u{1f44d}\u{1f3fd}", "\u{1f44d}"],
        ),
        ("\u{2764}\u{fe0f}a", vec!["\u{2764}\u{fe0f}", "a"]),
        ("1\u{fe0f}\u{20e3}2", vec!["1\u{fe0f}\u{20e3}", "2"]),
        // Halves of flags go by two.
        (
            "\u{1f1e7}\u{1f1f7}\u{1f1f5}\u{1f1f9}\u{1f1fa}",
            vec!["\u{1f1e7}\u{1f1f7}", "\u{1f1f5}\u{1f1f9}", "\u{1f1fa}"],
        ),
        (&scotland, vec![&scotland]),
        // What joins nothing is a mark by itself.
        ("a\u{200d}b", vec!["a", "\u{200d}", "b"]),
        ("\u{645}\u{200c}\u{631}", vec!["\u{645}\u{200c}", "\u{631}"]),
    ] {
        assert_eq!(signs(text), parts, "{text:?}");
    }
}

/// Back in a row of pictures the search has an end: it never goes through a long text for one sign.
#[test]
fn a_long_row_of_pictures_is_signs_all_the_way() {
    let row = "\u{1f600}".repeat(1_000);
    let mut at = row.len();
    while at > 0 {
        let start = before(&row, at);
        assert_eq!(at - start, 4);
        at = start;
    }
}
