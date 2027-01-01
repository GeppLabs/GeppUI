//! The address of a link: where it ends, and how it is shown.
use super::characters::{MARK, no_code};
use super::limits::{ADDRESS_MAX, PARENTHESES_MAX, looked_at};

/// The address at the start of `text`, which begins after the `(` of a link: its length, before the
/// `)` that ends the link. `None` if this is no link: the address is empty or too long, or has a
/// space, a marked character or parentheses that are too deep.
pub(super) fn in_parentheses(text: &str) -> Option<usize> {
    let mut depth = 0;
    let mut shown = 0;
    for (at, c) in text.char_indices() {
        looked_at(1);
        match c {
            ')' if depth == 0 => return (at > 0).then_some(at),
            ')' => depth -= 1,
            '(' if depth == PARENTHESES_MAX => return None,
            '(' => depth += 1,
            _ => {}
        }
        shown += shown_letters(c)?;
        if shown > ADDRESS_MAX {
            return None;
        }
    }
    None
}

/// The address at the start of `text`, which begins after a `<`: its length, before the `>`. It
/// names its scheme (`https://`), or it is no address but the raw mark-up of a page.
pub(super) fn in_angles(text: &str) -> Option<usize> {
    let scheme = |b: &u8| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.');
    let name = text.bytes().take(32).take_while(scheme).count();
    looked_at(name);
    if name == 0 || !text[name..].starts_with("://") {
        return None;
    }
    let mut shown = 0;
    for (at, c) in text.char_indices() {
        looked_at(1);
        match c {
            '>' => return (at > name + "://".len()).then_some(at),
            _ => shown += shown_letters(c)?,
        }
        if shown > ADDRESS_MAX {
            return None;
        }
    }
    None
}

/// Whether an address that stands by itself ends before `c`, and none is on both sides of it.
fn ends(c: char) -> bool {
    c.is_whitespace() || matches!(c, '`' | '[' | ']' | '<' | '>' | '"')
}

/// Where the address that `text` ends in begins, or the path of a drive, when it stands by itself. `rest`
/// is what comes after `text`.
pub(super) fn begins(text: &str, rest: &str) -> Option<usize> {
    looked_at(text.len());
    let word = text.rfind(ends).map_or(0, |end| {
        end + text[end..].chars().next().map_or(0, char::len_utf8)
    });
    if text[word..].contains("://") {
        return Some(word);
    }
    let before = text.strip_suffix(':')?;
    let before = before.strip_suffix(|c: char| c.is_ascii_alphabetic())?;
    let is_drive = rest.starts_with('\\') && !before.ends_with(char::is_alphanumeric);
    is_drive.then_some(before.len())
}

/// How much of `text` belongs to the address or the path that it begins with. What ends a sentence, or
/// emphasis around the address, does not.
pub(super) fn by_itself(text: &str) -> usize {
    let whole = &text[..text.find(ends).unwrap_or(text.len())];
    looked_at(whole.len());
    whole
        .trim_end_matches(['*', '_', '.', ',', ';', ':', '!', '?', ')', '\''])
        .len()
}

/// How many letters `c` is in an address that is shown ([`shown`]); `None` if no address has it.
fn shown_letters(c: char) -> Option<usize> {
    match c {
        // No address has these two either: they are around one.
        MARK | '<' | '>' => None,
        c if no_code(c) || c.is_whitespace() || c.is_control() => None,
        c if c.is_ascii() => Some(1),
        c => Some(3 * c.len_utf8()),
    }
}

/// `address` as it is shown: what is not a plain letter, digit or sign is written as its bytes. So
/// no letter of it is read from the right to the left, and none stands for another one.
pub(super) fn shown(address: &str) -> String {
    const DIGITS: &[u8; 16] = b"0123456789ABCDEF";
    let mut shown = String::with_capacity(address.len());
    for b in address.bytes() {
        if b.is_ascii_graphic() {
            shown.push(char::from(b));
        } else {
            shown.push('%');
            shown.push(char::from(DIGITS[usize::from(b >> 4)]));
            shown.push(char::from(DIGITS[usize::from(b & 15)]));
        }
    }
    shown
}
