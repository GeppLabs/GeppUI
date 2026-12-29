//! The texts that a formatted text shows beside its own.
use gpui::SharedString;

use crate::labels::fill;

/// The texts of [`crate::rich_text::RichText`], in [`crate::Labels`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RichTextLabels {
    /// The name of code whose language is not known.
    pub code: SharedString,
    /// The name of code: `{0}` is its language.
    pub code_in: SharedString,
    /// The name of a table.
    pub table: SharedString,
    /// What is said of a block in a quotation, after its text.
    pub quotation: SharedString,
    /// The control that copies code all of which is short enough to be shown.
    pub copy: SharedString,
    /// The control that copies longer code: `{0}` is the number of its lines, never less than 25.
    pub copy_all: SharedString,
    /// What is said once the code was copied.
    pub copied: SharedString,
    /// The control that shows the rest of a code: `{0}` as in [`RichTextLabels::copy_all`].
    pub show_all: SharedString,
    /// The control that shows only the first lines of a code again: `{0}` is how many, 24.
    pub show_fewer: SharedString,
    /// The line below a text that is not shown to its end.
    pub cut: SharedString,
}

impl Default for RichTextLabels {
    /// The English texts.
    fn default() -> Self {
        Self {
            code: "Code".into(),
            code_in: "Code, {0}".into(),
            table: "Table".into(),
            quotation: "Quotation".into(),
            copy: "Copy".into(),
            copy_all: "Copy all {0} lines".into(),
            copied: "Copied".into(),
            show_all: "Show all {0} lines".into(),
            show_fewer: "Show {0} lines".into(),
            cut: "The text goes on. Not all of it is shown.".into(),
        }
    }
}

/// `label` with a number in the place of its `{0}`.
pub(super) fn counted(label: &str, number: usize) -> SharedString {
    fill(label, &[&number.to_string()]).into()
}

/// The name of code in `language`.
pub(super) fn code_name(labels: &RichTextLabels, language: Option<&str>) -> SharedString {
    match language {
        Some(language) => fill(&labels.code_in, &[language]).into(),
        None => labels.code.clone(),
    }
}
