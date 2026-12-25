use gpui::{
    Context, IntoElement, ParentElement, Pixels, Render, Role, SharedString, Styled,
    TestAppContext, Window, div, px,
};

use crate::badge;
use crate::testing::ViewTest;

/// Two badges in a row as wide as the test says.
struct Row {
    texts: [SharedString; 2],
    width: Pixels,
}

impl Render for Row {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let [first, second] = self.texts.clone();
        div()
            .flex()
            .w(self.width)
            .child(badge(first).id("first"))
            .child(badge(second).id("second"))
    }
}

fn open(cx: &mut TestAppContext, texts: [&'static str; 2], width: f32) -> ViewTest<Row> {
    ViewTest::open(cx, (640.0, 80.0), |_, _| Row {
        texts: texts.map(SharedString::from),
        width: px(width),
    })
}

fn width(view: &mut ViewTest<Row>, id: &'static str) -> f32 {
    f32::from(view.bounds(id).size.width)
}

/// A badge is as wide as its text and no wider than its limit, and assistive technology reads
/// all of it.
#[gpui::test]
fn a_badge_takes_the_room_of_its_text(cx: &mut TestAppContext) {
    let long = "A state that somebody described with a whole sentence";
    let mut view = open(cx, ["New", long], 600.0);
    let (short, cut) = (width(&mut view, "first"), width(&mut view, "second"));
    assert!(short < 60.0, "{short}");
    assert_eq!(cut, 160.0);
    let shown = view.elements();
    let of = |id: &str| shown.iter().find(|own| own.id == id).expect("it is drawn");
    assert_eq!(of("second").role, Some(Role::Label));
    assert_eq!(of("second").name.as_deref(), Some(long));
}

/// Two badges in a row too narrow for both get narrower, and neither leaves it.
#[gpui::test]
fn a_badge_shrinks_with_its_row(cx: &mut TestAppContext) {
    let long = "A state that somebody described with a whole sentence";
    let mut view = open(cx, [long, long], 200.0);
    let row = 200.0;
    let (first, second) = (view.bounds("first"), view.bounds("second"));
    assert!(f32::from(second.right()) <= row, "{second:?}");
    assert!(f32::from(first.size.width) < 160.0, "{first:?}");
}
