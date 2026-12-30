//! The signs inside a paragraph or a heading: emphasis, code and links.
//!
//! One pass writes what is shown and remembers which signs of it did something; a second one leaves
//! those out and makes the spans. A sign that nothing closes is shown, so no word and no sign of the
//! text is lost.
use std::collections::VecDeque;
use std::ops::Range;

use super::address;
use super::limits::{BACKTICKS_MAX, LOOKS_MAX, OPEN_MAX, SIGNS_MAX, looked_at};
use super::{Look, Span};
use crate::editor::words::turns;

/// What is shown of `text`, and the parts of it with a look of their own.
pub(super) fn read(text: &str) -> (String, Vec<Span>) {
    looked_at(text.len());
    if !text.contains(['\\', '`', '*', '_', '[', '<']) {
        return (text.to_owned(), Vec::new());
    }
    Inline::pass(text).finish()
}

/// Where in `text` the codes between backticks are, in their order.
pub(super) fn codes(text: &str) -> Vec<Range<usize>> {
    looked_at(text.len());
    if !text.contains('`') {
        return Vec::new();
    }
    Inline::pass(text).codes
}

/// A look that a part of the text has.
#[derive(Clone, Copy)]
enum Part {
    Strong,
    Emphasis,
    Code,
    Address,
}

/// A place in what is shown where a look begins or ends.
struct Change {
    at: usize,
    part: Part,
    by: i32,
}

/// What an address is shown after: the text of its link, that text in its brackets, or nothing, where
/// the address is all there is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum After {
    Text,
    Brackets,
    Nothing,
}

/// Signs of emphasis in a row that wait for their end.
struct Signs {
    sign: u8,
    /// Where they are in what is shown, and how many of them did nothing yet.
    at: usize,
    count: usize,
    /// How many there were, and whether they could also end something.
    whole: usize,
    ends: bool,
}

/// A `[`, or a `![`, that waits for its end.
struct Bracket {
    /// Where it is in the text and in what is shown.
    from: usize,
    at: usize,
    /// It goes on with the word before it.
    in_word: bool,
    /// What there was before it.
    changes: usize,
    dropped: usize,
}

struct Inline<'a> {
    text: &'a str,
    /// Whether the text has a letter that is written from the right to the left.
    turned: bool,
    ticks: Ticks,
    shown: String,
    /// The codes, in the text.
    codes: Vec<Range<usize>>,
    changes: Vec<Change>,
    /// The signs in `shown` that did something.
    dropped: Vec<Range<usize>>,
    looks: usize,
    /// The last word of `shown` has an address in it, or is one.
    in_address: bool,
    signs: VecDeque<Signs>,
    brackets: VecDeque<Bracket>,
}

impl<'a> Inline<'a> {
    fn pass(text: &'a str) -> Self {
        let mut line = Self {
            text,
            turned: text.contains(turns),
            ticks: Ticks::of(text),
            shown: String::with_capacity(text.len()),
            codes: Vec::new(),
            changes: Vec::new(),
            dropped: Vec::new(),
            looks: 0,
            in_address: false,
            signs: VecDeque::new(),
            brackets: VecDeque::new(),
        };
        line.read();
        line
    }

    fn read(&mut self) {
        let text = self.text;
        let mut at = 0;
        while at < text.len() {
            if self.looks >= LOOKS_MAX {
                self.shown.push_str(&text[at..]);
                return;
            }
            let rest = &text[at..];
            at += match rest.as_bytes()[0] {
                b'\\' => self.backslash(at),
                b'`' => self.code(at),
                b'*' | b'_' => self.emphasis(at),
                b'[' => self.bracket(at, "["),
                b'!' if rest.starts_with("![") => self.bracket(at, "!["),
                b']' => self.link(at),
                b'<' => self.angle(at),
                _ => self.plain(rest),
            };
        }
    }

    /// The letters up to the next sign, or a sign that means nothing here. An address that stands by
    /// itself, or a path, goes on to its end: no sign in it means anything.
    fn plain(&mut self, rest: &str) -> usize {
        let sign = |b: &u8| matches!(b, b'\\' | b'`' | b'*' | b'_' | b'[' | b'!' | b']' | b'<');
        let end = rest.bytes().skip(1).position(|b| sign(&b));
        let end = end.map_or(rest.len(), |end| end + 1);
        let whole = address::begins(&rest[..end], &rest[end..]).map_or(end, |from| {
            end.max(from + address::by_itself(&rest[from..]))
        });
        self.push(&rest[..whole])
    }

    fn push(&mut self, text: &str) -> usize {
        looked_at(text.len());
        let word = text.rfind(char::is_whitespace);
        self.in_address &= word.is_none();
        self.in_address |= text[word.unwrap_or(0)..].contains("://");
        self.shown.push_str(text);
        text.len()
    }

    /// A backslash takes the meaning from the sign after it. Before anything else it is itself, so
    /// that a path keeps most of its own; one that begins with two keeps all.
    fn backslash(&mut self, at: usize) -> usize {
        let rest = &self.text[at..];
        let begins = !self.text[..at].ends_with(|c: char| c.is_alphanumeric() || c == '\\');
        let named = |name: &str| name.starts_with(char::is_alphanumeric);
        if begins && rest.strip_prefix("\\\\").is_some_and(named) {
            return self.push(&rest[..address::by_itself(rest)]);
        }
        match rest.as_bytes().get(1) {
            Some(b'*' | b'_' | b'`' | b'[' | b']' | b'<' | b'>' | b'#' | b'|' | b'~') => {
                self.push(&rest[1..2]) + 1
            }
            _ => self.push("\\"),
        }
    }

    fn look(&mut self, part: Part, range: Range<usize>) {
        self.changes.push(Change {
            at: range.start,
            part,
            by: 1,
        });
        self.changes.push(Change {
            at: range.end,
            part,
            by: -1,
        });
        self.looks += 1;
    }

    /// Code in a line, if the backticks at `at` have as many others after them.
    fn code(&mut self, at: usize) -> usize {
        let (count, end) = self.ticks.at(at);
        let from = at + count;
        let Some(end) = end else {
            return self.push(&self.text[at..from]);
        };
        self.codes.push(from..end);
        let code = &self.text[from..end];
        // One space at each side is for code that begins or ends with a backtick.
        let inner = code.strip_prefix(' ').and_then(|c| c.strip_suffix(' '));
        let code = inner.filter(|c| !c.trim().is_empty()).unwrap_or(code);
        let start = self.shown.len();
        self.push(code);
        self.look(Part::Code, start..self.shown.len());
        end + count - at
    }

    fn emphasis(&mut self, at: usize) -> usize {
        let rest = &self.text[at..];
        let sign = rest.as_bytes()[0];
        let whole = rest.bytes().take_while(|b| *b == sign).count();
        let before = self.text[..at].chars().next_back();
        let after = rest[whole..].chars().next();
        let mut start = self.shown.len();
        self.push(&rest[..whole]);
        if whole > SIGNS_MAX {
            return whole;
        }
        let space = |c: Option<char>| c.is_none_or(char::is_whitespace);
        // Between two letters this one is a part of a name.
        let in_word = |c: Option<char>| sign == b'_' && c.is_some_and(char::is_alphanumeric);
        let begins = !space(after) && !in_word(before);
        let ends = !space(before) && !in_word(after);
        let mut count = whole;
        while ends && count > 0 && self.looks < LOOKS_MAX {
            let Some(used) = self.end_emphasis(sign, start, count, whole, begins) else {
                break;
            };
            start += used;
            count -= used;
        }
        if begins && count > 0 {
            if self.signs.len() == OPEN_MAX {
                self.signs.pop_front();
            }
            self.signs.push_back(Signs {
                sign,
                at: start,
                count,
                whole,
                ends,
            });
        }
        whole
    }

    /// Ends the last emphasis that the signs at `start` of what is shown can end, `count` of them
    /// that did nothing yet. Gives how many of them that took: two for strong, or one.
    fn end_emphasis(
        &mut self,
        sign: u8,
        start: usize,
        count: usize,
        whole: usize,
        begins: bool,
    ) -> Option<usize> {
        // Where one could both begin and end something, `**a*b**` has no emphasis within.
        let fits = |open: &Signs| {
            looked_at(1);
            let both = (open.ends || begins) && (open.whole + whole).is_multiple_of(3);
            open.sign == sign && (!both || whole.is_multiple_of(3))
        };
        let index = self.signs.iter().rposition(fits)?;
        // What began within and has no end is text.
        self.signs.truncate(index + 1);
        let open = self.signs.back_mut()?;
        let used = if open.count >= 2 && count >= 2 { 2 } else { 1 };
        let end = open.at + open.count;
        open.count -= used;
        if open.count == 0 {
            self.signs.pop_back();
        }
        self.dropped.push(end - used..end);
        self.dropped.push(start..start + used);
        let part = if used == 2 {
            Part::Strong
        } else {
            Part::Emphasis
        };
        self.look(part, end..start);
        Some(used)
    }

    fn bracket(&mut self, from: usize, sign: &str) -> usize {
        if self.brackets.len() == OPEN_MAX {
            self.brackets.pop_front();
        }
        let before = self.text[..from].trim_end_matches(['*', '_']);
        looked_at(from - before.len());
        let goes_on = |c: char| c.is_ascii_graphic() && !matches!(c, '(' | '"' | '\'');
        let in_word = self.in_address || before.ends_with(goes_on);
        self.brackets.push_back(Bracket {
            from,
            at: self.shown.len(),
            in_word,
            changes: self.changes.len(),
            dropped: self.dropped.len(),
        });
        self.push(sign)
    }

    /// A `]`, which ends the text of a link if an address comes after it.
    fn link(&mut self, at: usize) -> usize {
        let Some(open) = self.brackets.pop_back() else {
            return self.push("]");
        };
        let Some(rest) = self.text[at..].strip_prefix("](") else {
            return self.push("]");
        };
        let Some(length) = address::in_parentheses(rest) else {
            return self.push("]");
        };
        let end = at + "](".len() + length + ")".len();
        let address = address::shown(&rest[..length]);
        let sign = if self.text[open.from..].starts_with('!') {
            2
        } else {
            1
        };
        let text = self.shown_from(&open, open.at + sign);
        let same = address == text || address.strip_suffix('/') == Some(text.as_str());
        let same = same || address == address::shown(&text);
        // No link is in another one, so the brackets that still wait are text.
        self.brackets.clear();
        self.end_signs_from(open.at);
        // Of a text without a word, or with room in it, a person may not see that an address follows.
        let is_apart = text.trim().is_empty() || has_room(&text);
        if !same && (open.in_word || text.contains("://") || is_apart) {
            // The text of the link looks like an address and is not the one it leads to, or would be
            // the end of one: its signs are shown too.
            self.undo(&open);
            let start = self.shown.len();
            self.push(&self.text[open.from..=at]);
            if self.turned {
                // By its look the words of a code keep their order, whatever is beside them.
                let inside = self.codes.iter().rev();
                let inside = inside.take_while(|code| code.start >= open.from);
                let place = |at: usize| start + at - open.from;
                let inside = inside.map(|code| place(code.start)..place(code.end));
                for code in inside.collect::<Vec<_>>() {
                    self.look(Part::Code, code);
                }
            }
            self.address(&address, After::Brackets, end);
        } else if same {
            self.undo(&open);
            self.address(&address, After::Nothing, end);
        } else {
            self.dropped.push(open.at..open.at + sign);
            self.address(&address, After::Text, end);
        }
        end - at
    }

    /// What a person sees from `start` on, without the signs that did something after `open`.
    fn shown_from(&self, open: &Bracket, start: usize) -> String {
        let mut dropped: Vec<_> = self.dropped[open.dropped..].to_vec();
        dropped.sort_unstable_by_key(|range| range.start);
        let mut text = String::new();
        let mut at = start;
        for range in dropped.into_iter().filter(|range| range.start >= start) {
            text.push_str(&self.shown[at..range.start]);
            at = range.end;
        }
        text.push_str(&self.shown[at..]);
        looked_at(self.shown.len() - start);
        text
    }

    /// The signs of emphasis from `at` on end with the text of their link: they are text.
    fn end_signs_from(&mut self, at: usize) {
        while self.signs.back().is_some_and(|signs| signs.at >= at) {
            self.signs.pop_back();
        }
    }

    /// Takes away what was shown since `open`, and what the signs since then did.
    fn undo(&mut self, open: &Bracket) {
        self.shown.truncate(open.at);
        self.changes.truncate(open.changes);
        self.dropped.truncate(open.dropped);
    }

    /// An address between `<` and `>`. Anything else there is text, such as the raw mark-up of a
    /// page.
    fn angle(&mut self, at: usize) -> usize {
        let rest = &self.text[at + 1..];
        let Some(length) = address::in_angles(rest) else {
            return self.push("<");
        };
        let whole = "<".len() + length + ">".len();
        self.address(&address::shown(&rest[..length]), After::Nothing, at + whole);
        whole
    }

    /// Shows `address`, after the text of its link in parentheses or by itself. Beside a letter that
    /// is written from the right to the left it has a line of its own: the parts of the line would
    /// trade places, and a text would stand beside the address of another one. `end` is where the
    /// text goes on.
    fn address(&mut self, address: &str, after: After, end: usize) {
        if self.turned && !self.shown.is_empty() && !self.shown.ends_with('\n') {
            self.shown.push('\n');
        } else if after == After::Text {
            self.shown.push(' ');
        }
        if after != After::Nothing {
            self.shown.push('(');
        }
        let start = self.shown.len();
        self.push(address);
        // Without a scheme it reads as words, and the look would be that of what the program says.
        if after != After::Nothing || address.contains("://") {
            self.look(Part::Address, start..self.shown.len());
        }
        if after != After::Nothing {
            self.shown.push(')');
            self.in_address = false;
        }
        if self.turned && self.text[end..].chars().next().is_some_and(|c| c != '\n') {
            self.shown.push('\n');
        }
    }

    /// Leaves out the signs that did something, and makes the spans.
    fn finish(mut self) -> (String, Vec<Span>) {
        self.dropped.sort_unstable_by_key(|range| range.start);
        self.changes.sort_unstable_by_key(|change| change.at);
        looked_at(self.dropped.len() + self.changes.len());
        let mut dropped = self.dropped.into_iter().peekable();
        let mut changes = self.changes.into_iter().peekable();
        let mut text = String::with_capacity(self.shown.len());
        let mut spans: Vec<Span> = Vec::new();
        let mut parts = [0; 4];
        let mut at = 0;
        while at < self.shown.len() {
            while let Some(change) = changes.next_if(|change| change.at <= at) {
                parts[change.part as usize] += change.by;
            }
            if let Some(range) = dropped.next_if(|range| range.start <= at) {
                at = range.end;
                continue;
            }
            let end = dropped.peek().map_or(self.shown.len(), |range| range.start);
            let end = changes.peek().map_or(end, |change| change.at.min(end));
            let start = text.len();
            text.push_str(&self.shown[at..end]);
            at = end;
            let [strong, emphasis, code, address] = parts.map(|count| count > 0);
            let look = Look {
                strong,
                emphasis,
                code,
                address,
            };
            match spans.last_mut() {
                _ if look == Look::default() => {}
                Some(last) if last.look == look && last.range.end == start => {
                    last.range.end = text.len();
                }
                _ => spans.push(Span {
                    range: start..text.len(),
                    look,
                }),
            }
        }
        (text, spans)
    }
}

/// The backticks of a text: each row of them, and the next one that is as long. They are looked for
/// once, from the end, so many that open nothing cost no more than a few.
struct Ticks {
    /// Where each row begins, its length and where the next one of the same length begins, from the
    /// last to the first.
    rows: Vec<(usize, usize, Option<usize>)>,
}

impl Ticks {
    fn of(text: &str) -> Ticks {
        let mut rows = Vec::new();
        let mut row: Option<(usize, usize)> = None;
        for (at, b) in text.bytes().enumerate() {
            match &mut row {
                Some((_, count)) if b == b'`' => *count += 1,
                _ if b == b'`' => row = Some((at, 1)),
                _ => rows.extend(row.take()),
            }
        }
        rows.extend(row);
        let mut next = [None; BACKTICKS_MAX + 1];
        let with_end = |(at, count): (usize, usize)| {
            let end = next.get_mut(count).and_then(|next| next.replace(at));
            (at, count, end)
        };
        Ticks {
            rows: rows.into_iter().rev().map(with_end).collect(),
        }
    }

    /// The length of the row at `at` and where the one that ends its code begins. The rest of a row
    /// whose first backtick lost its meaning opens nothing.
    fn at(&mut self, at: usize) -> (usize, Option<usize>) {
        while let Some((start, count, end)) = self.rows.pop() {
            if start == at {
                return (count, end);
            }
            if start < at && at < start + count {
                return (start + count - at, None);
            }
        }
        (1, None)
    }
}

/// Whether `text` has a line break in it, or more room between two words than one blank.
fn has_room(text: &str) -> bool {
    let mut blanks = 0;
    text.chars().any(|c| {
        blanks = if c.is_whitespace() { blanks + 1 } else { 0 };
        blanks > 1 || matches!(c, '\n' | '\t')
    })
}
