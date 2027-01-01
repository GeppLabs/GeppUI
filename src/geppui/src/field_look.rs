//! How the text of a field is drawn: the part that is selected and the word that is being composed.
use std::ops::Range;

use gpui::{Bounds, Font, Hsla, Pixels, TextRun, UnderlineStyle, Window, fill, px, rgb, white};

/// The looks of a text of `len` bytes in `color`: what is `selected` in white, for its background
/// ([`paint_selection`]), and what is `composed` with a line of colour `line` under it.
pub(crate) fn runs(
    len: usize,
    font: &Font,
    (color, line): (Hsla, Hsla),
    selected: Option<&Range<usize>>,
    composed: Option<&Range<usize>>,
) -> Vec<TextRun> {
    let mut cuts = vec![0, len];
    for part in selected.iter().chain(composed.iter()) {
        cuts.extend([part.start, part.end]);
    }
    cuts.sort_unstable();
    cuts.dedup();
    let parts = cuts.windows(2).filter(|part| part[1] > part[0]);
    parts
        .map(|part| {
            let inside = |of: Option<&Range<usize>>| {
                of.is_some_and(|of| of.start <= part[0] && part[1] <= of.end)
            };
            TextRun {
                len: part[1] - part[0],
                font: font.clone(),
                color: if inside(selected) { white() } else { color },
                background_color: None,
                underline: inside(composed).then_some(UnderlineStyle {
                    thickness: px(1.0),
                    color: Some(line),
                    wavy: false,
                }),
                strikethrough: None,
            }
        })
        .collect()
}

/// Paints what is behind the selected text, which is where `places` tell.
pub(crate) fn paint_selection(places: &[Bounds<Pixels>], window: &mut Window) {
    for place in places {
        window.paint_quad(fill(*place, rgb(0x0078d7)));
    }
}
