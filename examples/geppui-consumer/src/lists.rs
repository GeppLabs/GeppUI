//! A second window: a tab strip of documents (choose, close, drag or Ctrl+Shift+arrow to
//! move), a virtual list of 100,000 generated rows (several can be selected) and a tree of
//! 1,000 folders of 100 files each, side by side behind a splitter, and under them a flow of 5,000
//! notes of any length, with GeppUI's public API only. Only the rows and the notes on screen are
//! built in a frame; the status line names the last row opened. A select goes to any of the notes,
//! and a button writes on in the last one, whose end stays in view while the person is there.
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use geppui::{
    FlowPart, FlowParts, FlowState, ListRows, ListState, PartKey, RowHeights, RowKey, RowState,
    ScrollTo, SelectOption, SelectOptions, SelectionMode, SplitSize, SplitterState, TabItems,
    TabKey, TabState, TabStripState, TreeHierarchy, TreeNodes, TreeRow, TreeState, button, flow,
    list, select_from, splitter, tab_strip, tree,
};
use gpui::{
    AnyElement, App, AppContext, Axis, Bounds, Context, FocusHandle, IntoElement, ParentElement,
    Render, Role, SharedString, Styled, TitlebarOptions, Window, WindowBounds, WindowOptions, div,
    point, px, size,
};

/// The open documents, by key: "Documento n".
struct Documents(RefCell<Vec<TabKey>>);

impl TabItems for Documents {
    fn count(&self) -> usize {
        self.0.borrow().len()
    }
    fn key(&self, index: usize) -> TabKey {
        self.0.borrow()[index]
    }
    fn title(&self, index: usize) -> SharedString {
        format!("Documento {}", self.0.borrow()[index]).into()
    }
    fn render(&self, tabs: &[TabState], _: &mut Window, _: &mut App) -> Vec<AnyElement> {
        tabs.iter()
            .map(|tab| {
                div()
                    .child(format!("Documento {}", tab.key))
                    .into_any_element()
            })
            .collect()
    }
}

/// The generated rows: row `i` is "Linha i" with a size derived from it.
struct Generated;

impl ListRows for Generated {
    fn count(&self) -> usize {
        100_000
    }
    fn key(&self, index: usize) -> RowKey {
        index as RowKey
    }
    fn name(&self, index: usize) -> SharedString {
        format!("Linha {index}").into()
    }
    fn render(&self, rows: &[RowState], _: &mut Window, cx: &mut App) -> Vec<AnyElement> {
        let t = geppui::theme(cx);
        rows.iter()
            .map(|row| {
                let size = (row.index * 7919) % 100_000;
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(10.0))
                    .when_selected(row, t)
                    .child(format!("Linha {}", row.index))
                    .child(div().text_color(t.text_muted).child(format!("{size} KB")))
                    .into_any_element()
            })
            .collect()
    }
}

/// The generated notes: note `i` says the same words so many times that it goes on in other lines,
/// and the last one so many `more`.
#[derive(Default)]
struct Notes {
    more: Cell<usize>,
}

impl Notes {
    const WORDS: &str = "e assim por diante, ";

    fn times(&self, index: usize) -> usize {
        let is_last = index + 1 == FlowParts::count(self);
        index * 31 % 23 + if is_last { self.more.get() } else { 0 }
    }
    fn text(&self, index: usize) -> String {
        let words = Self::WORDS.repeat(self.times(index));
        format!("Nota {index}: {words}fim.")
    }
}

impl FlowParts for Notes {
    fn count(&self) -> usize {
        5_000
    }
    fn key(&self, index: usize) -> PartKey {
        index as PartKey
    }
    fn height(&self, index: usize, width: f32) -> f32 {
        // It is asked for each note, so it goes by the length and makes no text. A letter is some 6px
        // wide, a line 18px high.
        let letters = 15 + self.times(index) * Self::WORDS.len();
        let lines = (letters as f32 * 6.0 / width.max(1.0)).ceil();
        lines * 18.0 + 8.0
    }
    fn render(&self, part: &FlowPart, _: &mut Window, _: &mut App) -> Option<AnyElement> {
        let note = div().px(px(10.0)).py(px(4.0));
        Some(note.child(self.text(part.index)).into_any_element())
    }
    fn revision(&self) -> u64 {
        // There are as many notes as before, so this alone says that one changed.
        self.more.get() as u64
    }
}

/// The notes as the options of a select, each by its number.
impl SelectOptions for Notes {
    fn count(&self) -> usize {
        FlowParts::count(self)
    }
    fn option(&self, index: usize) -> SelectOption {
        let (value, label) = (format!("{index}"), format!("Nota {index}"));
        SelectOption::from((value.into(), label.into()))
    }
    fn index_of(&self, value: &SharedString) -> Option<usize> {
        let index = value.parse().ok();
        index.filter(|index| *index < FlowParts::count(self))
    }
}

/// 1,000 folders (keys 1..=1000) of 100 files (keys 1_000_000 + folder * 1000 + file).
struct Folders;

const FILE: RowKey = 1_000_000;

impl TreeHierarchy for Folders {
    fn children(&self, parent: Option<RowKey>) -> usize {
        match parent {
            None => 1_000,
            Some(key) if key < FILE => 100,
            Some(_) => 0,
        }
    }
    fn child(&self, parent: Option<RowKey>, index: usize) -> RowKey {
        match parent {
            None => index as RowKey + 1,
            Some(folder) => FILE + folder * 1000 + index as RowKey,
        }
    }
}

impl TreeNodes for Folders {
    fn name(&self, node: RowKey) -> SharedString {
        if node < FILE {
            format!("Pasta {node}").into()
        } else {
            format!("arquivo-{}.txt", node % 1000).into()
        }
    }
    fn render(&self, rows: &[TreeRow], _: &mut Window, cx: &mut App) -> Vec<AnyElement> {
        let t = geppui::theme(cx);
        rows.iter()
            .map(|row| {
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .when_selected(&row.row, t)
                    .child(self.name(row.node))
                    .into_any_element()
            })
            .collect()
    }
}

/// The selected row's look: the accent's soft fill, and its border while the list has the
/// focus.
trait Selected: Styled + Sized {
    fn when_selected(self, row: &RowState, t: geppui::Theme) -> Self {
        let el = if row.selected {
            self.bg(t.accent_soft)
        } else {
            self
        };
        if row.cursor && row.focused {
            el.border_1().border_color(t.ring)
        } else {
            el
        }
    }
}

impl<T: Styled> Selected for T {}

/// The window's view.
struct Lists {
    tabs: TabStripState,
    documents: Rc<Documents>,
    split: SplitterState,
    list: ListState,
    tree: TreeState,
    notes: Rc<Notes>,
    notes_state: FlowState,
    notes_focus: FocusHandle,
    /// The note that was gone to last.
    note: SharedString,
    opened: Rc<RefCell<String>>,
}

impl Render for Lists {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = geppui::theme(cx);
        // Whoever reads the end of the notes goes on seeing it as they grow.
        if self.notes_state.is_at_end() {
            self.notes_state.scroll_to_end();
        }
        let goes_to = select_from("note", self.notes.clone(), self.note.clone())
            .label("Ir para a nota")
            .on_change(cx.listener(|lists, value: &SharedString, _, cx| {
                lists.note = value.clone();
                if let Some(index) = lists.notes.index_of(value) {
                    lists.notes_state.scroll_to(index, ScrollTo::Top);
                }
                cx.notify();
            }));
        let writes_on = button("write-on")
            .label("Continuar a última nota")
            .on_click(cx.listener(|lists, _, _, cx| {
                lists.notes.more.update(|more| more + 3);
                cx.notify();
            }));
        let (opened_row, opened_file) = (self.opened.clone(), self.opened.clone());
        let view = cx.entity().downgrade();
        let view2 = view.clone();
        let (closed, moved) = (self.documents.clone(), self.documents.clone());
        let tabs_state = self.tabs.clone();
        let documents = tab_strip("documents", &self.tabs, self.documents.clone())
            .name("Documentos")
            .on_close(move |_, index, _, _| {
                closed.0.borrow_mut().remove(index);
                let next = closed.0.borrow().get(index.saturating_sub(1)).copied();
                tabs_state.set_active(next);
            })
            .on_move(move |_, from, to, _, _| {
                let mut keys = moved.0.borrow_mut();
                let key = keys.remove(from);
                keys.insert(to, key);
            })
            .w_full()
            .border_1()
            .border_color(t.border);
        div()
            .size_full()
            .p(px(16.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .bg(t.canvas)
            .text_color(t.text)
            .font_family(geppui::fonts(cx).ui.name.clone())
            .text_size(px(13.0))
            .child(documents)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(
                        list("rows", &self.list, Rc::new(Generated))
                            .name("100.000 linhas")
                            .on_activate(move |_, index, _, cx| {
                                *opened_row.borrow_mut() = format!("Linha {index}");
                                let _ = view.update(cx, |_, cx| cx.notify());
                            })
                            .w(px(self.split.size()))
                            .h_full()
                            .border_1()
                            .border_color(t.border)
                            .bg(t.surface),
                    )
                    .child(
                        splitter("rows-split", &self.split, Axis::Horizontal)
                            .name("Largura da lista"),
                    )
                    .child(
                        tree("files", &self.tree, Rc::new(Folders))
                            .name("Pastas")
                            .on_activate(move |key, _, _, cx| {
                                *opened_file.borrow_mut() = Folders.name(key).to_string();
                                let _ = view2.update(cx, |_, cx| cx.notify());
                            })
                            .flex_1()
                            .h_full()
                            .border_1()
                            .border_color(t.border)
                            .bg(t.surface),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(div().w(px(180.0)).child(goes_to))
                    .child(writes_on),
            )
            .child(
                div()
                    .h(px(120.0))
                    .flex_none()
                    .border_1()
                    .border_color(t.border)
                    .bg(t.surface)
                    .child(
                        flow("notes", &self.notes_state, self.notes.clone()).keyboard(
                            &self.notes_focus,
                            Role::ScrollView,
                            "5.000 notas",
                        ),
                    ),
            )
            .child(format!(
                "Aberto: {}. Setas, Page Up/Down, Home/End; Shift estende, Ctrl+Espaço marca; \
                 Enter abre; digite o começo de um nome.",
                self.opened.borrow()
            ))
    }
}

/// Opens the lists window.
pub fn open(cx: &mut App) {
    let bounds = Bounds {
        origin: point(px(80.0), px(80.0)),
        size: size(px(900.0), px(610.0)),
    };
    let opening = cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("GeppUI consumer: listas".into()),
                ..Default::default()
            }),
            ..Default::default()
        },
        |_, cx| {
            cx.new(|cx| Lists {
                tabs: {
                    let tabs = TabStripState::new();
                    tabs.set_active(Some(1));
                    tabs
                },
                documents: Rc::new(Documents(RefCell::new((1..=24).collect()))),
                split: SplitterState::new(SplitSize::new(420.0, 200.0, 640.0).with_default(420.0)),
                list: ListState::new(RowHeights::Uniform(28.0), SelectionMode::Multiple),
                tree: TreeState::new(24.0),
                notes: Rc::default(),
                notes_state: FlowState::new(),
                notes_focus: cx.focus_handle(),
                note: "0".into(),
                opened: Rc::new(RefCell::new("nada".to_owned())),
            })
        },
    );
    cx.spawn(async move |_| {
        if let Err(error) = opening.await {
            eprintln!("the lists window did not open: {error}");
        }
    })
    .detach();
}
