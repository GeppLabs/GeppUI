//! A message that is written and sent: Enter sends it, Shift with Enter starts a line, and what was sent
//! is above.
use geppui::{TextArea, TextAreaEvent, area_frame, bubble, button, own_lines};
use gpui::{
    AppContext, Context, Entity, IntoElement, ParentElement, Render, SharedString, Styled, Window,
    div,
};

/// The message that is being written, and the last one that was sent.
pub struct Writing {
    message: Entity<TextArea>,
    sent: Option<SharedString>,
    /// What the area could not take, if that was the last thing that happened.
    says: Option<String>,
}

/// The most UTF-16 units of a message.
const MOST: usize = 2_000;

impl Writing {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let message = cx.new(|cx| {
            TextArea::new("message", cx)
                .label("Mensagem")
                .placeholder("Escreva e tecle Enter")
                .rows(4)
                .max_units(MOST)
                .empties_itself()
        });
        cx.subscribe(&message, |this, _, event, cx| {
            this.says = None;
            match event {
                TextAreaEvent::Changed => {}
                TextAreaEvent::Submitted(text) => this.sent = Some(text.clone()),
                TextAreaEvent::TooLong { over } => {
                    this.says = Some(format!("O texto passa do limite em {over}."));
                }
                // What a later version may tell.
                _ => {}
            }
            cx.notify();
        })
        .detach();
        Self {
            message,
            sent: None,
            says: None,
        }
    }
}

impl Render for Writing {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let m = geppui::metrics(window, cx);
        // What was pasted in it can hide something: it is shown as the area shows it.
        let sent = self.sent.clone().map(own_lines);
        let sent = sent.map(|text| bubble("sent", "Mensagem enviada").child(text));
        let message = self.message.clone();
        let send = button("send")
            .label("Enviar")
            .primary()
            .on_click(move |_, _, cx| {
                message.update(cx, |message, cx| message.submit(cx));
            });
        let says = self.says.clone().map(|text| div().child(text));
        div()
            .w(m.px(320.0))
            .flex()
            .flex_col()
            .gap(m.px(8.0))
            .children(sent)
            .child(area_frame(&self.message).below(div().flex().justify_end().child(send)))
            .children(says)
    }
}
