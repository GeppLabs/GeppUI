use gpui::{
    Context, IntoElement, ParentElement, Render, Role, Styled, TestAppContext, Window, div, px,
};

use super::progress_bar;
use crate::testing::ViewTest;

struct Half(f32);

impl Render for Half {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(200.0))
            .child(progress_bar("bar", "Reading", self.0))
    }
}

#[gpui::test]
fn it_says_how_much_is_done(cx: &mut TestAppContext) {
    let mut view = ViewTest::open(cx, (300.0, 100.0), |_, _| Half(0.0));
    for (done, says) in [
        (0.0, "0%"),
        (0.5, "50%"),
        // Not all of it yet.
        (0.999, "99%"),
        (1.0, "100%"),
        (7.0, "100%"),
        (-1.0, "0%"),
        (f32::NAN, "0%"),
    ] {
        view.update(|page, _, cx| {
            page.0 = done;
            cx.notify();
        });
        let shown = view.elements();
        let bar = shown.iter().find(|own| own.id == "bar").expect("shown");
        assert_eq!(bar.value.as_deref(), Some(says));
        assert_eq!(bar.role, Some(Role::ProgressIndicator));
        assert_eq!(bar.name.as_deref(), Some("Reading"));
        assert_eq!(
            (bar.bounds.size.width, bar.bounds.size.height),
            (px(200.0), px(4.0))
        );
    }
    view.assert_quiet();
}
