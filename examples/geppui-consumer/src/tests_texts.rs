//! What is painted of a held text with the fonts of the system, beside the framework's own text: how
//! far each part of it goes, on which line, and how many letters of it are there.
use std::rc::Rc;

use geppui::kept_text;
use geppui::testing::ViewTest;
use gpui::{
    AnyElement, Context, IntoElement, ParentElement, Render, SharedString, Styled, StyledText,
    TestAppContext, TextRun, UnderlineStyle, Window, div, font, hsla, px, relative,
};

/// The fonts of the texts: one for reading, and one whose letters are all as wide and stand otherwise
/// on their line.
const FONTS: [&str; 2] = ["Segoe UI", "Consolas"];

/// A text in a place of its own.
#[derive(Clone, Debug)]
struct Case {
    text: SharedString,
    /// The parts of it, each so many bytes in one of the fonts.
    parts: Vec<(usize, usize)>,
    width: f32,
}

/// How wide the window is.
const ROOM: f32 = 600.0;

/// The view of a case, with the text of the library or the framework's.
struct Shown {
    case: Case,
    kept: bool,
}

impl Case {
    fn runs(&self) -> Vec<TextRun> {
        let looks = self.parts.iter().enumerate().map(|(at, (len, own))| {
            let hue = at as f32 / self.parts.len() as f32;
            TextRun {
                len: *len,
                font: font(FONTS[*own]),
                color: hsla(hue, 1.0, 0.3, 1.0),
                background_color: Some(hsla(hue, 1.0, 0.9, 1.0)),
                underline: Some(UnderlineStyle {
                    thickness: px(1.0),
                    ..UnderlineStyle::default()
                }),
                strikethrough: None,
            }
        });
        looks.collect()
    }
}

impl Render for Shown {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (text, runs) = (self.case.text.clone(), self.case.runs());
        let text: AnyElement = if self.kept {
            kept_text("text", text).runs(runs).into_any_element()
        } else {
            StyledText::new(text).with_runs(runs).into_any_element()
        };
        // The framework takes a width that is said in pixels to the next whole one.
        let wide = |width: f32| div().flex_none().w(relative(width / ROOM));
        let place = wide(self.case.width).truncate().line_height(px(20.0));
        let place = place.font_family(FONTS[0]).text_size(px(13.0));
        let row = div().size_full().flex().items_start();
        row.child(wide(3.3)).child(place.child(text))
    }
}

/// A program that shows the text of the library, and one that shows the framework's.
struct Both([ViewTest<Shown>; 2]);

impl Both {
    fn open(cx: &TestAppContext, case: &Case, scale: f32) -> Self {
        let platform = Rc::new(gpui_platform::current_platform(false));
        let open = |kept| {
            let mut cx = TestAppContext::build_with_text_system(
                cx.dispatcher.clone(),
                cx.test_function_name(),
                platform.text_system(),
            );
            let case = case.clone();
            let mut view = ViewTest::open(&mut cx, (ROOM, 60.0), |_, _| Shown { case, kept });
            view.cx().simulate_scale_factor_change(scale);
            view
        };
        Self([true, false].map(open))
    }

    /// The colors and the lines that each of them paints for this text.
    fn painted(&mut self, case: &Case) -> [Vec<String>; 2] {
        self.0.each_mut().map(|view| {
            view.update(|shown, _, cx| {
                shown.case = case.clone();
                cx.notify();
            });
            view.update(|_, window, _| {
                let colors = window.painted_quads().into_iter();
                let colors = colors.map(|own| format!("{:?} {:?}", own.bounds, own.background));
                let lines = window.painted_underlines().into_iter();
                let lines = lines.map(|own| format!("{:?} {:?}", own.bounds, own.color));
                colors.chain(lines).collect()
            })
        })
    }
}

/// How wide the whole of a text is.
fn whole(both: &mut Both, case: &Case) -> f32 {
    both.0[0].update(|_, window, _| {
        let runs = case.runs();
        let system = window.text_system();
        let line = system.shape_line(case.text.clone(), px(13.0), &runs, None);
        line.width().as_f32()
    })
}

#[gpui::test]
fn it_is_painted_as_the_frameworks_own(cx: &mut TestAppContext) {
    let texts = [
        "Open the file, then: close it (now)... and wait for it to end.",
        "To Yes, AV. Type a filling, an office; waffles 'for' \"all\" - WAVE",
        "Cafe\u{301} re\u{301}sume\u{301} e\u{301}te\u{301} nai\u{308}ve coo\u{308}perate a\u{30a}ngstrom",
        "A family \u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466} and \u{1f1e7}\u{1f1f7}\u{1f1f5}\u{1f1f9} flags \u{1f44d}\u{1f3fd} here",
        "\u{4e2d}\u{6587}\u{5b57}\u{7b26}\u{4e2d}\u{6587}\u{5b57}\u{7b26} and more words after them",
    ];
    let mut differ = Vec::new();
    let mut count = 0;
    for scale in [1.0, 1.25, 1.5] {
        let mut both: Option<Both> = None;
        for text in texts {
            let half = text.char_indices().nth(12).map_or(0, |(at, _)| at);
            let each = text.chars().map(|own| (own.len_utf8(), 0));
            for parts in [
                vec![(text.len(), 0)],
                vec![(half, 0), (text.len() - half, 0)],
                vec![(half, 0), (text.len() - half, 1)],
                each.collect(),
            ] {
                let mut case = Case {
                    text: text.into(),
                    parts,
                    width: 100.0,
                };
                let both = both.get_or_insert_with(|| Both::open(cx, &case, scale));
                let whole = whole(both, &case);
                let steps = (0..40).map(|step| 4.0 + 9.7 * step as f32);
                let steps = steps.filter(|width| *width < whole - 2.0);
                for width in steps.chain([whole - 1.2, whole - 0.4, whole.ceil()]) {
                    case.width = width;
                    let [ours, own] = both.painted(&case);
                    count += 1;
                    if ours != own {
                        differ.push(format!(
                            "{case:?} of {whole} at {scale}:\n  {ours:?}\n  {own:?}"
                        ));
                    }
                }
            }
        }
    }
    assert!(
        differ.is_empty(),
        "{} of {count}:\n{}",
        differ.len(),
        differ.join("\n")
    );
}
