//! A text whose lines are held for as long as it is drawn ([`kept_text`]).
//!
//! The framework has a line without laying it out again when the frame before asked for it, or when
//! somebody holds it. A view that did not change asks for nothing, so after a frame in which only
//! another view was drawn every line of it is laid out again, and a text that is cut twice: whole,
//! to see whether it fits, and as it was cut. Here the state of the element holds them. The
//! framework carries that on from frame to frame while the view shows the text, and drops it then.
//!
//! A text on one line that is cut at its end is cut where the framework would, in its whole line,
//! which is already laid out ([`line`]): so another width lays out nothing, where the line is in one
//! font.
use std::panic::Location;
use std::rc::Rc;

use gpui::{
    AnyElement, App, AvailableSpace, Bounds, Element, ElementId, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, Pixels, SharedString, Size, Style, StyledText,
    TextOverflow, TextRun, TextStyle, WhiteSpace, Window,
};

use crate::editor::words::turns;
use line::{Line, Look};

mod line;

/// A text whose lines are held while it is drawn; build it with [`kept_text`].
pub struct KeptText {
    id: ElementId,
    text: SharedString,
    runs: Option<Vec<TextRun>>,
}

/// `text`, for a view that is drawn again while most of its texts stay what they were: only those
/// that changed are laid out again. It is drawn as the framework draws a text there.
///
/// `id` is its name among the texts of the element that it is in. Each needs one of its own: two with
/// the same name gain nothing, and may be cut by the width of each other's place.
///
/// It holds the lines that it was drawn with and, where it may be cut (`truncate`,
/// `text_ellipsis`), the whole of it on one line, however little of it is seen: a text that is far
/// longer than its place is better cut before. It lets go of that when the text or its looks change,
/// and when it is no longer shown. With `truncate`, a text in one font lays nothing out for another
/// width: the framework is only asked how wide a letter is that it did not measure yet. Where the font
/// moves some letters closer to each other, which on Windows it does only when it is asked to, the
/// sign that ends the text may stand a pixel or two beside where the framework puts it.
///
/// What the framework cuts itself, as a text on a number of lines or one with a letter that is written
/// from the right, it may try at another width first, in an element that is as wide as its text. Only
/// the lines that were drawn are held then.
///
/// A text that is drawn once needs none of this, and one that a person selects, one that has parts
/// to click and one that assistive technology is to find have elements of their own.
pub fn kept_text(id: impl Into<ElementId>, text: impl Into<SharedString>) -> KeptText {
    KeptText {
        id: id.into(),
        text: text.into(),
        runs: None,
    }
}

impl KeptText {
    /// The looks of its parts, one after the other, as [`StyledText::with_runs`] takes them. Their
    /// lengths are those of the parts, in bytes, and have to add up to that of the text.
    pub fn runs(mut self, runs: Vec<TextRun>) -> Self {
        self.runs = Some(runs);
        self
    }

    fn looks(&self, style: &TextStyle) -> Vec<TextRun> {
        let one = || vec![style.to_run(self.text.len())];
        self.runs.clone().unwrap_or_else(one)
    }

    /// How it looks when it is one line that is cut at its end, whose letters go from the left to
    /// the right: that one is cut here. The framework cuts any other.
    fn line(&self, style: &TextStyle, window: &Window) -> Option<Look> {
        let Some(TextOverflow::Truncate(sign)) = &style.text_overflow else {
            return None;
        };
        // Where the text may go on in another line the framework makes lines of what it cut too.
        let is_one = style.white_space == WhiteSpace::Nowrap && style.line_clamp.is_none();
        if !is_one || self.text.contains(|own| own == '\n' || turns(own)) {
            return None;
        }
        let rem = window.rem_size();
        let font_size = style.font_size.to_pixels(rem);
        let line_height = style.line_height.to_pixels(font_size.into(), rem);
        Some(Look {
            text: self.text.clone(),
            runs: self.looks(style),
            font: style.font(),
            sign: sign.clone(),
            font_size,
            line_height: window.pixel_snap(line_height),
        })
    }
}

impl IntoElement for KeptText {
    type Element = AnyElement;

    fn into_element(self) -> AnyElement {
        Held(self).into_any_element()
    }
}

/// The element of a [`KeptText`].
struct Held(KeptText);

/// A line, which is another one when anything of it is: its size is asked for once.
struct Same(Rc<Line>);

impl PartialEq for Same {
    fn eq(&self, other: &Same) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// What an element of [`Held`] draws in a frame.
enum Drawn {
    /// One line, cut here where it does not fit.
    Line(Rc<Line>),
    /// The framework's text, with what the whole of it is laid out by where that may be cut.
    Text(StyledText, Option<(Pixels, Vec<TextRun>)>),
}

impl Element for Held {
    type RequestLayoutState = Drawn;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.0.id.clone())
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Drawn) {
        let own = &self.0;
        let style = window.text_style();
        let line = own.line(&style, window).zip(id).and_then(|(look, id)| {
            let whole = look.whole(window)?;
            Some(window.with_element_state(id, |kept: Option<Rc<Line>>, _| {
                let kept = kept.filter(|line| line.is(&look, &whole));
                let line = kept.unwrap_or_else(|| Rc::new(Line::new(look, whole)));
                (line.clone(), line)
            }))
        });
        if let Some(line) = line {
            let (key, own) = (Same(line.clone()), line.clone());
            let measure =
                move |known: Size<Option<Pixels>>, room: Size<_>, window: &mut _, _: &mut _| {
                    let room = match room.width {
                        AvailableSpace::Definite(width) => Some(width),
                        AvailableSpace::MinContent | AvailableSpace::MaxContent => None,
                    };
                    own.size(known.width.or(room), window)
                };
            let layout = window.request_keyed_measured_layout(Style::default(), key, measure);
            return (layout, Drawn::Line(line));
        }
        // On a number of lines the framework cuts a text by the widths of its letters, and never lays
        // it out whole.
        let counts = style.line_clamp.is_some() && style.white_space == WhiteSpace::Normal;
        let whole = (style.text_overflow.is_some() && !counts).then(|| {
            let font_size = style.font_size.to_pixels(window.rem_size());
            (font_size, own.looks(&style))
        });
        let mut text = StyledText::new(own.text.clone());
        if let Some(runs) = own.runs.clone() {
            text = text.with_runs(runs);
        }
        let layout = text.request_layout(None, None, window, cx).0;
        (layout, Drawn::Text(text, whole))
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        drawn: &mut Drawn,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Drawn::Text(text, whole) = drawn else {
            return;
        };
        text.prepaint(None, None, bounds, &mut (), window, cx);
        let Some(id) = id else { return };
        let (lines, own) = (text.layout().line_layouts(), self.0.text.clone());
        window.with_element_state(id, |_: Option<_>, window| {
            // The framework has just looked for this one, or it was held since it did.
            let whole = whole.take().and_then(|(size, runs)| {
                let system = window.text_system();
                system.shape_text(own, size, &runs, None, None).ok()
            });
            ((), (lines, whole))
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        drawn: &mut Drawn,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        match drawn {
            Drawn::Line(line) => line.paint(bounds, window, cx),
            Drawn::Text(text, _) => text.paint(None, None, bounds, &mut (), &mut (), window, cx),
        }
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_looks;
