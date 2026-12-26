//! A view that is in a box of the window or, enlarged, over all of it: a field for a note above a
//! list that scrolls. The text and the caret stay as they are when it moves, and so does the scroll
//! where the larger list has as much left to scroll.
use geppui::views::{ModalView, View, in_place, modal};
use geppui::{Metrics, TextField, Theme, button, scroll_area};
use gpui::{
    App, AppContext, Context, Entity, IntoElement, ParentElement, Render, ScrollHandle, Styled,
    Window, div,
};

/// The name of the box in the window.
const BOX: &str = "box";

/// What the view shows.
struct Items {
    note: Entity<TextField>,
    scroll: ScrollHandle,
}

impl Render for Items {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (t, m) = (geppui::theme(cx), geppui::metrics(window, cx));
        let row = || div().px(m.px(11.0)).py(m.px(6.0));
        let note = row().flex_none().border_b(m.border(1.0));
        let items = (1..=20).map(|at| row().child(format!("Item {at}")));
        let list = scroll_area("list", &self.scroll).children(items);
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(note.border_color(t.border).child(self.note.clone()))
            .child(div().flex_1().min_h_0().child(list))
    }
}

/// The view, in its box.
pub fn view(cx: &mut App) -> View {
    let content = cx.new(|cx| Items {
        note: cx.new(|cx| {
            let note = TextField::new("note", cx);
            note.placeholder("Anotação").label("Anotação")
        }),
        scroll: ScrollHandle::new(),
    });
    View::new("items", "Itens", content, BOX, cx)
}

/// The box of the view in the window, over the button that enlarges the view.
pub fn area(view: &View, m: Metrics, t: &Theme) -> impl IntoElement + use<> {
    let muted = t.text_muted;
    let place = in_place(view, BOX).elsewhere(move |_, _, _| {
        let absent = div().p(m.px(11.0)).text_color(muted);
        absent.child("Os itens estão por cima da janela.")
    });
    let view = view.clone();
    let enlarge = button("enlarge").label("Ampliar os itens");
    div()
        .flex()
        .flex_col()
        .items_start()
        .gap(m.px(11.0))
        .child(
            div()
                .h(m.px(160.0))
                .w(m.px(320.0))
                .border(m.border(1.0))
                .border_color(t.border)
                .rounded(m.px(12.0))
                .bg(t.surface)
                .child(place),
        )
        .child(enlarge.on_click(move |_, window, cx| view.open_modal(window, cx)))
}

/// The view over the window, while it is there.
pub fn large(view: &View) -> ModalView {
    modal(view).width(640.0).height(420.0)
}
