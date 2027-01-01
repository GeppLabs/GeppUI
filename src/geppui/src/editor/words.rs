//! Word and column rules of a code editor: character classes, words on a
//! line, word motions and deletions, and visible columns (tab stops, wide characters).
//! Columns here are byte offsets inside one line.
use std::cell::LazyCell;

use crate::signs;

/// The default word separators.
pub const WORD_SEPARATORS: &str = "`~!@#$%^&*()-=+[{]}\\|;:'\",.<>/?";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CharClass {
    Regular,
    Separator,
    Whitespace,
}

/// Space and tab are whitespace, the separators above are separators, everything else is a
/// word character.
pub fn class(c: char) -> CharClass {
    if c == ' ' || c == '\t' {
        CharClass::Whitespace
    } else if WORD_SEPARATORS.contains(c) {
        CharClass::Separator
    } else {
        CharClass::Regular
    }
}

/// A word on a line: a run of word characters or a run of separators.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Word {
    pub start: usize,
    pub end: usize,
    pub kind: CharClass,
    /// The class next to the word on the side the search came from (before it for a
    /// previous word, after it for a next word).
    pub outer: CharClass,
}

fn prev(line: &str, at: usize) -> Option<(usize, char)> {
    line[..at].char_indices().next_back()
}

fn ends_word(kind: CharClass, c: CharClass) -> bool {
    c == CharClass::Whitespace
        || (kind == CharClass::Regular && c == CharClass::Separator)
        || (kind == CharClass::Separator && c == CharClass::Regular)
}

fn word_end(line: &str, kind: CharClass, start: usize) -> usize {
    line[start..]
        .char_indices()
        .find(|&(_, c)| ends_word(kind, class(c)))
        .map_or(line.len(), |(at, _)| start + at)
}

fn word_start(line: &str, kind: CharClass, end: usize) -> usize {
    let mut i = end;
    while let Some((at, c)) = prev(line, i) {
        if ends_word(kind, class(c)) {
            return i;
        }
        i = at;
    }
    0
}

/// The word before column `column` (it may extend past the column).
pub fn previous_word(line: &str, column: usize) -> Option<Word> {
    let mut kind: Option<CharClass> = None;
    let mut i = column.min(line.len());
    while let Some((at, c)) = prev(line, i) {
        let cls = class(c);
        match (cls, kind) {
            (CharClass::Regular, Some(CharClass::Separator))
            | (CharClass::Separator, Some(CharClass::Regular))
            | (CharClass::Whitespace, Some(_)) => {
                let k = kind.unwrap_or(cls);
                return Some(Word {
                    start: i,
                    end: word_end(line, k, i),
                    kind: k,
                    outer: cls,
                });
            }
            (CharClass::Whitespace, None) => {}
            _ => kind = Some(cls),
        }
        i = at;
    }
    kind.map(|k| Word {
        start: 0,
        end: word_end(line, k, 0),
        kind: k,
        outer: CharClass::Whitespace,
    })
}

/// The word after column `column` (it may start before the column).
pub fn next_word(line: &str, column: usize) -> Option<Word> {
    let mut kind: Option<CharClass> = None;
    let start = column.min(line.len());
    for (at, c) in line[start..].char_indices() {
        let i = start + at;
        let cls = class(c);
        match (cls, kind) {
            (CharClass::Regular, Some(CharClass::Separator))
            | (CharClass::Separator, Some(CharClass::Regular))
            | (CharClass::Whitespace, Some(_)) => {
                let k = kind.unwrap_or(cls);
                return Some(Word {
                    start: word_start(line, k, i),
                    end: i,
                    kind: k,
                    outer: cls,
                });
            }
            (CharClass::Whitespace, None) => {}
            _ => kind = Some(cls),
        }
    }
    kind.map(|k| Word {
        start: word_start(line, k, line.len()),
        end: line.len(),
        kind: k,
        outer: CharClass::Whitespace,
    })
}

fn single_separator(word: &Word) -> bool {
    word.kind == CharClass::Separator
        && word.end - word.start == 1
        && word.outer == CharClass::Regular
}

/// Ctrl+Left on one line (`cursorWordLeft`): the start of the previous word, skipping a
/// lone separator glued to a word (`foo.|bar` goes to `|foo.bar`).
pub fn word_left(line: &str, column: usize) -> usize {
    let mut word = previous_word(line, column);
    if let Some(w) = word.filter(single_separator) {
        word = previous_word(line, w.start);
    }
    word.map_or(0, |w| w.start)
}

/// Ctrl+Right on one line (`cursorWordEndRight`): the end of the next word, skipping a lone
/// separator glued to a word.
pub fn word_right(line: &str, column: usize) -> usize {
    let mut word = next_word(line, column);
    if let Some(w) = word.filter(single_separator) {
        word = next_word(line, w.end);
    }
    word.map_or(line.len(), |w| w.end)
}

/// Ctrl+Backspace on one line (`deleteWordLeft`): where the deletion starts, or `None` at
/// the line start. Two or more spaces before the caret delete only that whitespace.
pub fn delete_word_left(line: &str, column: usize) -> Option<usize> {
    if column == 0 {
        return None;
    }
    let before = &line[..column];
    let kept = before.trim_end_matches([' ', '\t']).len();
    if column - kept >= 2 {
        return Some(kept);
    }
    Some(previous_word(line, column).map_or(0, |w| w.start))
}

/// Ctrl+Delete on one line (`deleteWordRight`): where the deletion ends, or `None` at the
/// line end. Two or more spaces after the caret delete only that whitespace.
pub fn delete_word_right(line: &str, column: usize) -> Option<usize> {
    if column >= line.len() {
        return None;
    }
    let after = &line[column..];
    let space = after.len() - after.trim_start_matches([' ', '\t']).len();
    if space >= 2 {
        return Some(column + space);
    }
    Some(next_word(line, column).map_or(line.len(), |w| w.end))
}

/// The run of one class around `column` (double-click selection): the character after the
/// column decides, or the one before it at the line end.
pub fn word_at(line: &str, column: usize) -> (usize, usize) {
    let column = column.min(line.len());
    let probe = line[column..]
        .chars()
        .next()
        .or_else(|| line[..column].chars().next_back());
    let Some(c) = probe else {
        return (column, column);
    };
    let kind = class(c);
    let same = |c: char| class(c) == kind;
    let mut start = column;
    while let Some((at, c)) = prev(line, start) {
        if !same(c) {
            break;
        }
        start = at;
    }
    let end = line[column..]
        .char_indices()
        .find(|&(_, c)| !same(c))
        .map_or(line.len(), |(at, _)| column + at);
    (start, end)
}

/// Wide characters take two columns (including emoji).
pub fn is_wide(c: char) -> bool {
    let x = c as u32;
    (0x2e80..=0xd7af).contains(&x)
        || (0xf900..=0xfaff).contains(&x)
        || (0xff01..=0xff5e).contains(&x)
        || (0x1f1e6..=0x1f1ff).contains(&x)
        || matches!(x, 8986 | 8987 | 9200 | 9203 | 11088 | 11093)
        || (9728..=10175).contains(&x)
        || (127744..=128591).contains(&x)
        || (128640..=128764).contains(&x)
        || (128992..=129008).contains(&x)
        || (129280..=129535).contains(&x)
        || (129648..=129782).contains(&x)
}

/// Whether a line with `c` in it can have text that goes from the right to the left: `c` is of a
/// script that does, or a control character that turns the direction.
pub fn turns(c: char) -> bool {
    matches!(
        c,
        '\u{590}'..='\u{8ff}'
            | '\u{200f}'
            | '\u{202b}'
            | '\u{202e}'
            | '\u{2067}'
            | '\u{fb1d}'..='\u{fdff}'
            | '\u{fe70}'..='\u{fefc}'
            | '\u{10800}'..='\u{10fff}'
            | '\u{1e800}'..='\u{1efff}'
    )
}

/// Whether `c` changes the order in which a text is shown, without being seen: it turns the
/// direction of the text after it, or it is a letter of one direction that is not drawn (U+200E,
/// U+200F, U+061C, and U+070F of the Syriac script), after which numbers and signs can stand in
/// other places. So are U+206A to U+206F, which asked for other digits and other shapes of the
/// letters after them, and which nothing is to use any more, and U+FFF9 to U+FFFB, which set a
/// note between the lines: in a text of one line they part a number.
pub fn reorders(c: char) -> bool {
    matches!(
        c,
        '\u{61c}'
            | '\u{70f}'
            | '\u{200e}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2066}'..='\u{206f}'
            | '\u{fff9}'..='\u{fffb}'
    )
}

/// Whether `c` is a letter that goes from the left to the right and of which nothing is seen: the
/// fillers of the Korean script, the empty pattern of Braille and the empty note. In a line with a
/// right-to-left letter it does what U+200E does. In any other one it moves nothing, and has its
/// uses.
pub fn blank(c: char) -> bool {
    matches!(
        c,
        '\u{115f}' | '\u{1160}' | '\u{2800}' | '\u{3164}' | '\u{ffa0}' | '\u{1d159}'
    )
}

/// Whether `c` is a control character, or separates lines or paragraphs (U+2028, U+2029). Nothing
/// is drawn for one, and the system puts what follows some of them on a new line: where the text
/// has one line, that is over its beginning.
pub fn control(c: char) -> bool {
    c.is_control() || matches!(c, '\u{2028}' | '\u{2029}')
}

/// Whether a text from outside is not to be drawn with `c` as it is: `c` [`reorders`] it, or is a
/// [`control`]. Who draws the text says what becomes of a tab and of a line break.
pub fn unseen(c: char) -> bool {
    control(c) || reorders(c)
}

/// Which characters of `line`, a text from outside, are not to be drawn as they are: those that
/// are [`unseen`], and the [`blank`] ones if it has a right-to-left letter. It is looked through
/// for such a letter once, and only for a blank one.
pub fn unseen_in(line: &str) -> impl Fn(char) -> bool {
    let turned = LazyCell::new(|| line.contains(turns));
    move |c| unseen(c) || (blank(c) && *turned)
}

/// What stands for a character that is not drawn as it is: the picture of a control character that
/// has one, and a mark for any other one that is [`unseen`].
pub fn picture(c: char) -> Option<char> {
    match c {
        // Control Pictures: U+2400 + code, and U+2421 for DEL.
        '\0'..='\u{1f}' => char::from_u32(0x2400 + c as u32),
        '\u{7f}' => Some('\u{2421}'),
        c if unseen(c) => Some(char::REPLACEMENT_CHARACTER),
        _ => None,
    }
}

/// [`picture`] for the characters of `line`: a [`blank`] one that is not to be drawn there
/// ([`unseen_in`]) has a mark too.
pub fn pictures(line: &str) -> impl Fn(char) -> Option<char> {
    let unseen = unseen_in(line);
    move |c| picture(c).or_else(|| unseen(c).then_some(char::REPLACEMENT_CHARACTER))
}

/// Whether `c` is another blank than a space, a tab or what separates lines. It looks like a space, and
/// what reads code takes it for a part of a word, or for an error.
pub fn other_blank(c: char) -> bool {
    c.is_whitespace() && !control(c) && c != ' '
}

/// Whether `c` is of a script whose space is U+3000: Han, or one of the two of kana.
fn has_wide_space(c: char) -> bool {
    matches!(
        c,
        '\u{3005}'..='\u{3007}'
            | '\u{3041}'..='\u{30ff}'
            | '\u{31f0}'..='\u{31ff}'
            | '\u{3400}'..='\u{4dbf}'
            | '\u{4e00}'..='\u{9fff}'
            | '\u{f900}'..='\u{faff}'
            | '\u{ff66}'..='\u{ff9f}'
            | '\u{20000}'..='\u{3ffff}'
    )
}

/// How many U+3000 in a row are looked past, for what they stand beside.
const WIDE_SPACES: usize = 8;

/// Whether the first of `letters` that is no U+3000 is of a script with that space; `None` when nothing
/// else stands on that side.
fn beside(mut letters: impl Iterator<Item = char>) -> Option<bool> {
    let mut near = letters.by_ref().take(WIDE_SPACES);
    let other = near.find(|c| *c != '\u{3000}');
    other
        .map(has_wide_space)
        .or_else(|| letters.next().map(|_| false))
}

/// Whether `c`, an [`other_blank`] of a text in which it may be the right one, is not seen or counted where it
/// stands: beside another blank, or at an end of its line. One U+3000 is seen beside another, and where the
/// line begins with it, as a paragraph can.
pub(crate) fn lost_blank(before: Option<char>, c: char, after: Option<char>) -> bool {
    let is_wide = c == '\u{3000}';
    let is_lost = |beside: char| beside.is_whitespace() && !(is_wide && beside == c);
    let before = before.filter(|c| *c != '\n');
    other_blank(c) && (before.map_or(!is_wide, is_lost) || after.is_none_or(is_lost))
}

/// What stands for the character at a byte of `line`, a line of a document that a person edits, when it
/// is not drawn as it is: [`pictures`], and a mark for each [`other_blank`] and, but in prose, for each
/// [`blank`] letter: in prose it has one beside a letter that is written from the right alone, as in
/// [`pictures`]. Some blanks stay where they are the right one: in prose U+00A0 and U+202F, which keep a
/// line from being parted there, but not beside another blank or at an end of the line, and U+3000 beside
/// Han or kana. In code it is so between two of them alone, or between one and an end of the line, and up to
/// seven in a row.
///
/// A character without a width is a mark too, but where it does what it is for: it joins the parts of a
/// picture, or joins or parts two letters of a script that joins them, or says which look a picture or a key
/// has, or is of the flag of a region. In prose U+00AD and U+200B have none either where one stands alone
/// between two letters: it says where the word may go on in the next line.
///
/// Four marks over or under one letter are drawn. The fifth, and each after it, has a mark of its own, since
/// the lines are not cut off from each other: it would be drawn over the ones around.
pub fn document_pictures(line: &str, is_prose: bool) -> impl Fn(usize, char) -> Option<char> {
    let own = pictures(line);
    let has_its_place = move |at: usize, c: char| match c {
        '\u{a0}' | '\u{202f}' => {
            let (before, rest) = (&line[..at], &line[at + c.len_utf8()..]);
            is_prose && !lost_blank(before.chars().next_back(), c, rest.chars().next())
        }
        '\u{3000}' => {
            let sides = [beside(line[..at].chars().rev()), beside(line[at..].chars())];
            sides.contains(&Some(true)) && (is_prose || !sides.contains(&Some(false)))
        }
        _ => false,
    };
    move |at, c| {
        if c.is_ascii() {
            return picture(c);
        }
        let parts_a_word = || {
            let (before, rest) = (&line[..at], &line[at + c.len_utf8()..]);
            signs::parts(before.chars().next_back(), c, rest.chars().next())
        };
        let has_a_use = || signs::has_its_use(line, at) || (is_prose && parts_a_word());
        let is_marked = (other_blank(c) && !has_its_place(at, c))
            || (!is_prose && blank(c))
            || (signs::no_width(c) && !has_a_use())
            || (signs::over(c) && has_the_most(line[..at].chars().rev()));
        own(c).or_else(|| is_marked.then_some(char::REPLACEMENT_CHARACTER))
    }
}

/// How many characters before a mark are looked at for the letter that it is over.
const FAR: usize = 32;

/// Whether the letter that the characters `before` a mark, from the nearest on, lead back to has
/// [`signs::OVER_MAX`] marks already: one more would be drawn over the lines around. What nobody sees begins no
/// other letter. Where so much of it stands before the mark that the letter is further away than [`FAR`], the
/// answer is yes: no text has that, and a line of it would be read again for each of its marks.
fn has_the_most(before: impl Iterator<Item = char>) -> bool {
    let mut marks = 0;
    for (steps, c) in before.enumerate() {
        let is_over = signs::over(c);
        marks += usize::from(is_over);
        if marks == signs::OVER_MAX || steps == FAR {
            return true;
        }
        if !(is_over || signs::no_width(c) || blank(c)) {
            return false;
        }
    }
    false
}

/// The first `end` bytes of `line` as the editor shows them there, but for its tabs: with what
/// stands for each character that is not drawn as it is ([`document_pictures`]).
pub fn shown(line: &str, end: usize, is_prose: bool) -> String {
    let picture = document_pictures(line, is_prose);
    let shown = |(at, c)| picture(at, c).filter(|_| c != '\t').unwrap_or(c);
    line[..end].char_indices().map(shown).collect()
}

/// The visible column after `c` at visible column `column`.
pub fn next_visible(c: char, column: usize, tab: usize) -> usize {
    if c == '\t' {
        (column / tab.max(1) + 1) * tab.max(1)
    } else if is_wide(c) {
        column + 2
    } else {
        column + 1
    }
}

/// The visible column of byte column `column` of `line`.
pub fn visible_column(line: &str, column: usize, tab: usize) -> usize {
    let column = column.min(line.len());
    if !line.as_bytes()[..column].contains(&b'\t') && line[..column].is_ascii() {
        return column;
    }
    line[..column]
        .chars()
        .fold(0, |v, c| next_visible(c, v, tab))
}

/// The byte column whose visible column is closest to `visible` (ties go left), or the line
/// end past it.
pub fn column_for_visible(line: &str, visible: usize, tab: usize) -> usize {
    // One column per byte: the common case, and the hot one on minified megabyte lines.
    if line.is_ascii() && !line.as_bytes().contains(&b'\t') {
        return visible.min(line.len());
    }
    let mut before = 0;
    for (at, c) in line.char_indices() {
        let after = next_visible(c, before, tab);
        if after >= visible {
            return if after - visible < visible - before {
                at + c.len_utf8()
            } else {
                at
            };
        }
        before = after;
    }
    line.len()
}

/// The visible columns of `line` (its displayed width in cells).
pub fn line_width(line: &str, tab: usize) -> usize {
    visible_column(line, line.len(), tab)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first bytes of a line, as they are drawn, in code and in prose.
    fn drawn(line: &str) -> String {
        let [code, prose] = [false, true].map(|is_prose| shown(line, line.len(), is_prose));
        assert_eq!(code, prose, "{line:?}");
        code
    }

    #[test]
    fn a_letter_in_the_editor_has_at_most_four_marks() {
        let four = "\u{301}\u{323}\u{302}\u{304}";
        assert_eq!(
            drawn(&format!("e{four} e{four}")),
            format!("e{four} e{four}")
        );
        let more = format!("e{four}{four}x\u{301} = 1");
        let marks = "\u{fffd}".repeat(4);
        assert_eq!(drawn(&more), format!("e{four}{marks}x\u{301} = 1"));
        // A word of Burmese has four.
        let word = "\u{101b}\u{103d}\u{103e}\u{1036}\u{1037}";
        assert_eq!(drawn(word), word);
        // A line that begins with marks has them over what is before it.
        assert_eq!(drawn(&format!("{four}\u{301}")), format!("{four}\u{fffd}"));
        // What nobody sees begins no other letter, whether it has a mark itself or not.
        let filled = format!("e{four}\u{3164}\u{301}");
        assert_eq!(
            shown(&filled, filled.len(), true),
            format!("e{four}\u{3164}\u{fffd}")
        );
        assert_eq!(
            drawn(&format!("e{four}\u{2060}\u{301}")),
            format!("e{four}\u{fffd}\u{fffd}")
        );
    }

    /// No mark looks back further than it has to, however many a line has.
    #[test]
    fn marks_are_counted_without_another_walk_through_the_line() {
        let looked_at = |line: &str| {
            let looked_at = std::cell::Cell::new(0);
            for (at, _) in line.char_indices().filter(|(_, c)| signs::over(*c)) {
                let before = line[..at].chars().rev();
                has_the_most(before.inspect(|_| looked_at.set(looked_at.get() + 1)));
            }
            looked_at.get()
        };
        assert_eq!(looked_at(&"let \u{e9} = \u{4e2d}\u{6587}; ".repeat(100)), 0);
        // One over each letter, and very many over one.
        assert_eq!(looked_at(&"e\u{301}".repeat(1_000)), 1_000);
        let line = format!("e{}", "\u{301}".repeat(1_000));
        assert_eq!(looked_at(&line), 1 + 2 + 3 + 997 * 4);
        // Past what nobody sees no mark looks far.
        let line = format!("e{}\u{301}", "\u{2060}".repeat(1_000)).repeat(10);
        assert_eq!(looked_at(&line), 10 * (FAR + 1));
    }

    /// A mark whose letter is too far away is one of its own.
    #[test]
    fn a_mark_far_from_its_letter_is_shown_as_one() {
        for (count, own) in [(FAR - 1, '\u{301}'), (FAR, '\u{fffd}'), (1_000, '\u{fffd}')] {
            let line = format!("e{}\u{301}", "\u{2060}".repeat(count));
            assert_eq!(drawn(&line).chars().last(), Some(own), "{count}");
        }
    }

    #[test]
    fn word_motions_stop_at_word_boundaries() {
        let line = "foo.bar baz";
        assert_eq!(word_left(line, 7), 4);
        assert_eq!(
            word_left(line, 4),
            0,
            "a lone separator glued to a word is skipped"
        );
        assert_eq!(word_left(line, 8), 4);
        assert_eq!(word_left(line, 11), 8);
        assert_eq!(word_left("  x", 1), 0);
        assert_eq!(word_right(line, 0), 3);
        assert_eq!(word_right(line, 3), 7);
        assert_eq!(word_right(line, 7), 11);
        assert_eq!(word_right("a -> b", 1), 4, "a separator run is a word");
        assert_eq!(word_right("", 0), 0);
        assert_eq!(
            word_left("año😀 world", 8),
            0,
            "non-ASCII characters are word characters"
        );
        assert_eq!(word_left("año😀 world", 10), 9);
    }

    #[test]
    fn word_deletions_and_double_click() {
        assert_eq!(delete_word_left("foo bar", 7), Some(4));
        assert_eq!(
            delete_word_left("foo   ", 6),
            Some(3),
            "whitespace heuristics"
        );
        assert_eq!(delete_word_left("foo ", 4), Some(0));
        assert_eq!(delete_word_left("x", 0), None);
        assert_eq!(delete_word_right("foo bar", 0), Some(3));
        assert_eq!(delete_word_right("foo   bar", 3), Some(6));
        assert_eq!(delete_word_right("foo", 3), None);
        assert_eq!(word_at("let value = 1;", 6), (4, 9));
        assert_eq!(word_at("a  b", 1), (1, 3));
        assert_eq!(word_at("ab", 2), (0, 2));
        assert_eq!(word_at("", 0), (0, 0));
    }

    #[test]
    fn a_character_that_nobody_sees_has_a_picture_or_a_mark() {
        for (c, shown) in [
            ('\u{1}', Some('\u{2401}')),
            ('\u{7f}', Some('\u{2421}')),
            ('\u{85}', Some('\u{fffd}')),
            ('\u{202e}', Some('\u{fffd}')),
            ('\u{3164}', None),
            ('a', None),
        ] {
            assert_eq!(picture(c), shown, "{c:?}");
        }
    }

    #[test]
    fn a_blank_that_is_no_space_has_a_mark_but_where_it_is_the_right_one() {
        for (line, code, prose) in [
            // Between two words of a command each looks like a space.
            ("rm\u{a0}-r", "rm\u{fffd}-r", "rm\u{a0}-r"),
            ("10\u{202f}%", "10\u{fffd}%", "10\u{202f}%"),
            ("a\u{2003}b", "a\u{fffd}b", "a\u{fffd}b"),
            // Nobody sees how many there are in a row, or that there is one at an end.
            (
                "\u{a0}a\u{a0}\u{202f}b \u{a0}c\t\u{202f}d\u{a0}",
                "\u{fffd}a\u{fffd}\u{fffd}b \u{fffd}c\t\u{fffd}d\u{fffd}",
                "\u{fffd}a\u{fffd}\u{fffd}b \u{fffd}c\t\u{fffd}d\u{fffd}",
            ),
            ("a\u{3000}b", "a\u{fffd}b", "a\u{fffd}b"),
            // It is the space of these.
            ("\u{3000}\u{6f22}", "\u{3000}\u{6f22}", "\u{3000}\u{6f22}"),
            (
                "\u{30ab}\u{3000}\u{30ab}\u{3000}",
                "\u{30ab}\u{3000}\u{30ab}\u{3000}",
                "\u{30ab}\u{3000}\u{30ab}\u{3000}",
            ),
            // In code it may be taken for the space between two words of a command.
            (
                "\u{30ab}\u{3000}b\u{3000}\u{30ab}",
                "\u{30ab}\u{fffd}b\u{fffd}\u{30ab}",
                "\u{30ab}\u{3000}b\u{3000}\u{30ab}",
            ),
            ("\u{3000}", "\u{fffd}", "\u{fffd}"),
            // Letters of which nothing is seen.
            (
                "a\u{115f}\u{1160}\u{2800}\u{3164}\u{ffa0}\u{1d159}b",
                "a\u{fffd}\u{fffd}\u{fffd}\u{fffd}\u{fffd}\u{fffd}b",
                "a\u{115f}\u{1160}\u{2800}\u{3164}\u{ffa0}\u{1d159}b",
            ),
            (
                "\u{3000}\u{3000}\u{4e00}",
                "\u{3000}\u{3000}\u{4e00}",
                "\u{3000}\u{3000}\u{4e00}",
            ),
            ("a\tb c", "a\tb c", "a\tb c"),
        ] {
            assert_eq!(shown(line, line.len(), false), code, "{line:?}");
            assert_eq!(shown(line, line.len(), true), prose, "{line:?}");
        }
        // However many there are, few are looked past for one of them.
        let many = "\u{3000}".repeat(20) + "\u{4e00}";
        let marks = shown(&many, many.len(), true);
        assert_eq!(marks.matches('\u{fffd}').count(), 20 - (WIDE_SPACES - 1));
        let marks = shown(&many, many.len(), false);
        assert_eq!(marks.matches('\u{fffd}').count(), 20);
    }

    /// A text can be said with characters of which nothing is seen, and a program reads it.
    #[test]
    fn a_character_without_a_width_has_a_mark_but_where_it_has_a_use() {
        let hidden = "a\u{e0072}\u{e006d}b\u{fe00}\u{fe01}\u{e0101}c";
        let marks = "a\u{fffd}\u{fffd}b\u{fffd}\u{fffd}\u{fffd}c";
        for (line, code, prose) in [
            (hidden, marks, marks),
            // In prose one of two alone between two letters says where the word may go on.
            (
                "a\u{200b}b\u{ad}c\u{2060}d\u{feff}",
                "a\u{fffd}b\u{fffd}c\u{fffd}d\u{fffd}",
                "a\u{200b}b\u{ad}c\u{fffd}d\u{fffd}",
            ),
            // Not where more stand together, or at the edge of a word.
            (
                "a\u{200b}\u{ad}b \u{200b}c\u{200b}",
                "a\u{fffd}\u{fffd}b \u{fffd}c\u{fffd}",
                "a\u{fffd}\u{fffd}b \u{fffd}c\u{fffd}",
            ),
            (
                "a\u{200c}b\u{200d}\u{34f}\u{180e}\u{fff0}\u{1d173}",
                "a\u{fffd}b\u{fffd}\u{fffd}\u{fffd}\u{fffd}\u{fffd}",
                "a\u{fffd}b\u{fffd}\u{fffd}\u{fffd}\u{fffd}\u{fffd}",
            ),
            // One of the ways to write a letter of Han.
            (
                "\u{845b}\u{e0100}\u{57ce}\u{fe00}",
                "\u{845b}\u{fffd}\u{57ce}\u{fffd}",
                "\u{845b}\u{fffd}\u{57ce}\u{fffd}",
            ),
        ] {
            assert_eq!(shown(line, line.len(), false), code, "{line:?}");
            assert_eq!(shown(line, line.len(), true), prose, "{line:?}");
        }
        for line in [
            "\u{2764}\u{fe0f} \u{1f468}\u{200d}\u{1f467} 1\u{fe0f}\u{20e3}",
            "\u{6cc}\u{200c}\u{62e}",
            "\u{1f3f4}\u{e0067}\u{e0062}\u{e0065}\u{e006e}\u{e0067}\u{e007f}",
            // What a font of icons draws has a width.
            "\u{e0b0} \u{f0001}",
        ] {
            assert_eq!(shown(line, line.len(), false), line);
            assert_eq!(shown(line, line.len(), true), line);
        }
    }

    #[test]
    fn visible_columns_expand_tabs_and_wide_characters() {
        assert_eq!(visible_column("\tx", 1, 4), 4);
        assert_eq!(visible_column("ab\tx", 3, 4), 4);
        assert_eq!(visible_column("中a", 3, 4), 2);
        assert_eq!(visible_column("😀a", 4, 4), 2);
        assert_eq!(column_for_visible("\tx", 2, 4), 0, "ties go left");
        assert_eq!(column_for_visible("\tx", 3, 4), 1);
        assert_eq!(column_for_visible("abc", 9, 4), 3);
        assert_eq!(column_for_visible("中中", 3, 4), 3);
        assert_eq!(line_width("a\tb", 4), 5);
    }
}
