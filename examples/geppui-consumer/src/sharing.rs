//! A question whose answer gives something: a folder that a program is to share. The answer that
//! shares it waits a second, and the one that does not has the focus.
use geppui::{answer, any_of, button, choices, icon, one_of, question};
use gpui::{
    Context, IntoElement, ParentElement, Render, Styled, Window, div, prelude::FluentBuilder,
};

/// Whether the folder is shared, and whether the program asks.
#[derive(Default)]
pub struct Sharing {
    asks: bool,
    shared: bool,
    /// What the question has now: with whom, and whether the folders inside it go with it.
    with: usize,
    with_inner: bool,
}

/// With whom the folder can be shared.
const WITH: [(&str, &str); 2] = [
    ("with-team", "A equipe"),
    ("with-all", "Todos, também quem entrar na equipe depois"),
];

/// The folder. One part of its path is written from the right.
const PLACE: &str = "C:\\Usuários\\ana\\Documentos\\תיק\\Projetos de 2026\\notas da reunião";

impl Sharing {
    /// The question goes, with `shared` as its answer.
    fn answered(&mut self, shared: bool, cx: &mut Context<Self>) {
        self.asks = false;
        self.shared = shared;
        cx.notify();
    }

    fn question(&self, m: geppui::Metrics, cx: &Context<Self>) -> geppui::Question {
        let answers = |shared| {
            let view = cx.weak_entity();
            move |_: &mut Window, cx: &mut gpui::App| {
                let _ = view.update(cx, |this, cx| this.answered(shared, cx));
            }
        };
        let (no, yes) = (
            answer("Agora não", answers(false)),
            answer("Compartilhar", answers(true)),
        );
        let t = geppui::theme(cx);
        let view = cx.weak_entity();
        let with = |n: usize| {
            let (view, (id, label)) = (view.clone(), WITH[n]);
            one_of(id, label, self.with == n).on_choose(move |_, _, cx| {
                let _ = view.update(cx, |this, cx| {
                    this.with = n;
                    cx.notify();
                });
            })
        };
        let who = choices("with", "Com quem").child(with(0)).child(with(1));
        let inner = any_of(
            "with-inner",
            "As pastas dentro dela também",
            self.with_inner,
        )
        .detail("Hoje são três.")
        .on_choose(move |on, _, cx| {
            let _ = view.update(cx, |this, cx| {
                this.with_inner = on;
                cx.notify();
            });
        });
        question("share", "Compartilhar esta pasta?", no, yes)
            .asks(icon("folder-open", m).color(t.accent), "O exemplo pergunta")
            .subject("notas da reunião", PLACE)
            .fact("Quem a receber pode ler, mudar e apagar qualquer arquivo dela.")
            .fact("Quem já a tem: Marta e Nuno.")
            .ready("Já é possível compartilhar.")
            .see_first("Role para ver a pergunta inteira antes.")
            .revision(self.with as u64 * 2 + u64::from(self.with_inner))
            .child(who)
            .child(inner)
    }
}

impl Render for Sharing {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let m = geppui::metrics(window, cx);
        let state = if self.shared {
            "A pasta está compartilhada."
        } else {
            "A pasta é só sua."
        };
        let asks = button("asks").label("Compartilhar uma pasta…");
        div()
            .flex()
            .items_center()
            .gap(m.px(11.0))
            .child(asks.on_click(cx.listener(|this, _, _, cx| {
                this.asks = true;
                cx.notify();
            })))
            .child(state)
            .when(self.asks, |el| el.child(self.question(m, cx)))
    }
}
