//! The signs at the beginning of a line, each by itself. A line is the rest of one here: what it
//! stands in was taken from it before.
use super::Mark;
use super::limits::{NUMBER_MAX, looked_at};

/// The columns of a tab where a line begins.
const TAB: usize = 4;

/// The columns of white space that `line` begins with.
pub(super) fn indentation(line: &str) -> usize {
    let mut columns = 0;
    for b in line.bytes() {
        looked_at(1);
        match b {
            b' ' => columns += 1,
            b'\t' => columns += TAB,
            _ => break,
        }
    }
    columns
}

/// `line` without at most `columns` of the white space that it begins with; a tab goes whole.
pub(super) fn unindented(line: &str, columns: usize) -> &str {
    let mut taken = 0;
    for (at, b) in line.bytes().enumerate() {
        looked_at(1);
        match b {
            _ if taken >= columns => return &line[at..],
            b' ' => taken += 1,
            b'\t' => taken += TAB,
            _ => return &line[at..],
        }
    }
    ""
}

/// `line` without the white space that it begins with.
pub(super) fn trimmed(line: &str) -> &str {
    unindented(line, usize::MAX)
}

/// What is after the sign of a quotation, and after one space.
pub(super) fn quoted(line: &str) -> Option<&str> {
    let rest = trimmed(line).strip_prefix('>')?;
    Some(rest.strip_prefix([' ', '\t']).unwrap_or(rest))
}

/// The fence that code begins with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Fence {
    sign: char,
    count: usize,
    /// How far in it stands: the code may stand as far in, and that goes.
    pub(super) indentation: usize,
}

impl Fence {
    /// That of a code that no line ends.
    pub(super) const ENDLESS: Self = Self {
        sign: '`',
        count: usize::MAX,
        indentation: 0,
    };

    /// The fence of `line`, and what is after it. Backticks with another one later on the line are
    /// code in a line.
    pub(super) fn of(line: &str) -> Option<(Fence, &str)> {
        let text = trimmed(line);
        let sign = text.chars().next().filter(|c| matches!(c, '`' | '~'))?;
        let rest = text.trim_start_matches(sign);
        let count = text.len() - rest.len();
        looked_at(text.len());
        if count < 3 || (sign == '`' && rest.contains('`')) {
            return None;
        }
        let fence = Fence {
            sign,
            count,
            indentation: indentation(line),
        };
        Some((fence, rest.trim()))
    }

    /// Whether `line` ends the code: the same sign, as often or more, alone on the line.
    pub(super) fn ends_at(self, line: &str) -> bool {
        let text = trimmed(line);
        let rest = text.trim_start_matches(self.sign);
        looked_at(text.len());
        text.len() - rest.len() >= self.count && rest.trim().is_empty()
    }
}

/// Whether `line` is a rule between two parts: three signs or more, alike and alone on the line.
pub(super) fn is_rule(line: &str) -> bool {
    let text = trimmed(line);
    let Some(sign) = text
        .bytes()
        .next()
        .filter(|b| matches!(b, b'-' | b'*' | b'_'))
    else {
        return false;
    };
    let mut count = 0;
    for b in text.bytes() {
        looked_at(1);
        match b {
            b' ' | b'\t' => {}
            b if b == sign => count += 1,
            _ => return false,
        }
    }
    count >= 3
}

/// The level of the heading that `line` is, and its text.
pub(super) fn heading(line: &str) -> Option<(u8, &str)> {
    let text = trimmed(line);
    let level = text.bytes().take(7).take_while(|b| *b == b'#').count();
    let rest = trimmed(text[level..].strip_prefix([' ', '\t'])?);
    looked_at(text.len());
    let level = u8::try_from(level).ok().filter(|l| (1..=6).contains(l))?;
    (!rest.is_empty()).then_some((level, rest))
}

/// Whether `line` is a line of a table.
pub(super) fn is_table(line: &str) -> bool {
    trimmed(line).starts_with('|')
}

/// The mark of the list item that begins at `line`, and what is after it and one space.
pub(super) fn item(line: &str) -> Option<(Mark, &str)> {
    let text = trimmed(line);
    let digits = text.bytes().take(NUMBER_MAX + 1);
    let digits = digits.take_while(u8::is_ascii_digit).count();
    let (mark, rest) = match digits {
        0 => (Mark::Bullet, text.strip_prefix(['-', '*', '+'])?),
        1..=NUMBER_MAX => {
            let number = text[..digits].parse().ok()?;
            let rest = text[digits..].strip_prefix(['.', ')'])?;
            (Mark::Number(number), rest)
        }
        _ => return None,
    };
    if rest.is_empty() {
        return Some((mark, rest));
    }
    Some((mark, rest.strip_prefix([' ', '\t'])?))
}

/// Whether nothing but white space is in `line`.
pub(super) fn is_blank(line: &str) -> bool {
    trimmed(line).is_empty()
}
