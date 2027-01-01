//! What a press in the frame does, and what gives way in a low place.
use gpui::{
    AppContext, Context, Entity, Focusable, IntoElement, Modifiers, ParentElement, Pixels, Point,
    Render, Styled, TestAppContext, Window, div, point, px,
};

use super::area_frame;
use crate::testing::ViewTest;
use crate::{AutomationId, TextArea, button};

struct Page {
    area: Entity<TextArea>,
    height: Pixels,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let above = div()
            .automation_id("above")
            .h(px(24.0))
            .child("what goes with it");
        let send = button("send").label("Send").on_click(|_, _, _| {});
        let off = button("off").label("Off").disabled(true);
        let below = div()
            .automation_id("below")
            .h(px(32.0))
            .flex()
            .gap(px(40.0));
        let frame = area_frame(&self.area)
            .above(above)
            .below(below.child(send).child(off));
        let place = div().w(px(400.0)).h(self.height).flex().flex_col();
        div()
            .child(
                place.child(
                    div()
                        .automation_id("frame")
                        .flex()
                        .flex_col()
                        .min_h_0()
                        .child(frame),
                ),
            )
            .child(button("other").label("Other"))
    }
}

fn open(cx: &mut TestAppContext) -> ViewTest<Page> {
    let mut view = ViewTest::open(cx, (640.0, 480.0), |_, cx| Page {
        area: cx.new(|cx| TextArea::new("area", cx).label("Message")),
        height: px(400.0),
    });
    view.activate();
    view.click("other");
    assert!(!focused(&mut view));
    view
}

fn focused(view: &mut ViewTest<Page>) -> bool {
    view.update(|page, window, cx| page.area.focus_handle(cx).is_focused(window))
}

fn press(view: &mut ViewTest<Page>, at: Point<Pixels>) {
    view.cx().simulate_click(at, Modifiers::none());
    view.settle();
}

fn disable(view: &mut ViewTest<Page>, disabled: bool) {
    view.update(|page, _, cx| {
        page.area
            .update(cx, |area, cx| area.set_disabled(disabled, cx));
        cx.notify();
    });
}

#[gpui::test]
fn a_press_in_the_frame_goes_to_the_text(cx: &mut TestAppContext) {
    let mut view = open(cx);
    let frame = view.bounds("frame");
    let above = view.bounds("above");
    let below = view.bounds("below");
    // Its edge, the rows, and the text.
    let places = [
        frame.origin + point(px(4.0), px(4.0)),
        above.center(),
        point(below.right() - px(4.0), below.center().y),
        view.bounds("area").center(),
    ];
    for at in places {
        press(&mut view, at);
        assert!(focused(&mut view), "a press at {at:?}");
        view.click("other");
        assert!(!focused(&mut view));
    }
}

#[gpui::test]
fn a_control_in_a_row_keeps_its_press(cx: &mut TestAppContext) {
    let mut view = open(cx);
    view.click("send");
    assert_eq!(view.focused_control().as_deref(), Some("send"));
    let off = view.bounds("off").center();
    press(&mut view, off);
    assert_eq!(
        view.focused_control().as_deref(),
        Some("send"),
        "one that is off is no way to the text"
    );
}

#[gpui::test]
fn the_frame_of_an_area_that_is_off_takes_nothing(cx: &mut TestAppContext) {
    let mut view = open(cx);
    let ring = |view: &mut ViewTest<Page>| {
        view.update(|page, window, cx| super::ring_of(page.area.read(cx), window, cx).is_on())
    };
    let above = view.bounds("above").center();
    press(&mut view, above);
    assert!(ring(&mut view));
    disable(&mut view, true);
    assert!(!ring(&mut view), "though it had the focus");
    view.click("other");
    press(&mut view, above);
    assert!(!focused(&mut view));
}

/// Of a long text in a low place, the text scrolls: the rows are whole and in the frame.
#[gpui::test]
fn the_rows_stay_when_the_place_is_low(cx: &mut TestAppContext) {
    let mut view = open(cx);
    view.update(|page, _, cx| {
        page.height = px(140.0);
        page.area
            .update(cx, |area, cx| area.set_text(&"line\n".repeat(30), cx));
        cx.notify();
    });
    let (frame, above, area, below) = (
        view.bounds("frame"),
        view.bounds("above"),
        view.bounds("area"),
        view.bounds("below"),
    );
    assert_eq!(frame.size.height, px(140.0));
    assert_eq!((above.size.height, below.size.height), (px(24.0), px(32.0)));
    assert_eq!(area.top() - above.bottom(), px(8.0));
    assert_eq!(below.top() - area.bottom(), px(8.0));
    assert!(below.bottom() < frame.bottom());
}
