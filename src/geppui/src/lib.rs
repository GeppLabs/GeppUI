//! GeppUI: an independent component library for upstream GPUI.
//!
//! It knows nothing about the programs that use it. A host installs an [`Appearance`] (the
//! chosen theme among the built-in and its own custom themes, the font families, zoom,
//! reduced motion and the motion clock) and the [`Labels`] in its language, then composes
//! the primitives; without either, primitives draw with the defaults (the built-in dark
//! theme, English labels). Element ids, labels and open/close decisions come from the
//! caller.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod action_line;
pub mod actions;
pub mod anchor;
pub mod announcer;
mod appearance;
pub mod area_frame;
pub mod assets;
pub mod automation;
pub mod badge;
mod blink;
pub mod button;
pub mod card;
pub mod choice;
pub mod controls;
pub mod dialog;
pub mod disclosure;
pub mod editor;
pub mod empty_state;
mod field_look;
mod field_words;
pub mod fitting_row;
pub mod flow;
pub mod focus;
pub mod icon;
pub mod input_frame;
mod kept_text;
pub mod keymap;
mod labels;
pub mod layers;
pub mod list;
pub mod message_bar;
pub mod metrics;
pub mod motion;
pub mod outline;
mod per_window;
mod placed_line;
pub mod popover;
pub mod pressable;
pub mod progress;
pub mod question;
pub mod rich_text;
pub mod ring;
pub mod scroll;
pub mod scrollbar;
mod seen;
pub mod segmented;
pub mod select;
mod signs;
pub mod splitter;
mod stand;
pub mod tab_strip;
#[cfg(any(test, feature = "test-support"))]
pub mod testing;
pub mod text;
pub mod text_area;
pub mod text_field;
pub mod theme;
pub mod toast;
pub mod tree;
pub mod validation;
pub mod views;
mod wait;
pub mod working;
mod wrapped_text;

pub use action_line::{ActionLine, action_line};
pub use actions::{DialogButton, DialogButtonKind, TextAction, dialog_button, text_action};
pub use anchor::{AnchorHandle, anchor_probe};
pub use announcer::Announcer;
pub use appearance::{
    Appearance, Clock, FontFamily, Fonts, appearance, appearance_mut, fonts, init, metrics, now,
    theme,
};
pub use area_frame::{AreaFrame, area_frame};
pub use assets::GeppuiAssets;
pub use automation::{Accessible, Announce, AutomationId};
pub use badge::{Badge, badge};
pub use button::{Button, IconButton, Titled, button, icon_button, titled};
pub use card::{Bubble, BubbleSlice, Card, bubble, bubble_slice, card};
pub use choice::{Choice, Choices, any_of, choices, one_of};
pub use controls::{Checkbox, Switch, checkbox, switch};
pub use dialog::{Dialog, dialog};
pub use disclosure::{Disclosure, disclosure};
pub use editor::{CodeEditor, CodeEditorEvent, EditorColors, EditorLabels, EditorStyle};
pub use empty_state::{EmptyState, empty_state};
pub use fitting_row::{FittingRow, fitting_row};
pub use flow::{
    Flow, FlowPart, FlowParts, FlowState, GroupKey, PartIds, PartKey, TabWay, flow, part_ids,
};
pub use icon::{Icon, icon};
pub use input_frame::{InputFrame, input_frame};
pub use kept_text::{KeptText, kept_text};
pub use keymap::{Binding, Keymap, KeymapError};
pub use labels::{Labels, labels};
pub use layers::{Band, Layer, layer};
pub use list::{
    List, ListRows, ListState, RowAccessibility, RowHeights, RowKey, RowState, ScrollTo,
    SelectionMode, list,
};
pub use message_bar::{MessageBar, message_bar};
pub use metrics::{Metrics, Placed, Rect, css_weight};
pub use motion::{CubicBezier, Transition, Tween};
pub use outline::{css_dashed_border, dashed_outline, outline_geometry};
pub use popover::{Placement, Popover, menu_item, popover, popover_heading};
pub use pressable::{FocusRing, PressState, Pressable, pressable};
pub use progress::{ProgressBar, progress_bar};
pub use question::{Answer, Question, answer, question};
pub use rich_text::{RichText, RichTextLabels, WholeText, rich_text};
pub use ring::Ring;
pub use scroll::{ScrollArea, bars_needed, scroll_area};
pub use scrollbar::{ScrollTarget, Scrollbar, ScrollbarStyle, scrollbar};
pub use segmented::{Segment, SegmentedControl, segmented};
pub use select::{Select, SelectOption, SelectOptions, select, select_from};
pub use splitter::{SplitSide, SplitSize, Splitter, SplitterState, splitter};
pub use tab_strip::{TabItems, TabKey, TabState, TabStrip, TabStripState, tab_strip};
pub use text::{SpacedText, own_lines, own_order, spaced_text};
pub use text_area::{TextArea, TextAreaEvent};
pub use text_field::{TextField, TextFieldEvent};
pub use theme::{Brightness, Shadow, Theme, ThemeName};
pub use toast::{Toast, toast};
pub use tree::{Tree, TreeHierarchy, TreeNodes, TreeRow, TreeState, tree};
pub use validation::{ValidationBubble, validation_bubble, validation_duration_ms};
pub use working::{Working, working};
pub use wrapped_text::{WrappedText, wrapped_text};
