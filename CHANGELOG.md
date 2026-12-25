# Changelog

One entry per delivered version. The workspace version in `Cargo.toml` equals the first heading below.

## 0.1.7

- The libraries and a program that uses them need Rust 1.101 or newer now; before, 1.100. This repository is built with 1.101.0.
- No component changes, nor how one is called.
- `AGENTS.md` has the rule for the versions to come: this repository takes each new stable version of Rust in a delivery of its own.

## 0.1.6

- What a program draws above its window's content goes in a layer now: `layer(id, band, child)`, with the child laid out as if the layer were not there. Each window has one stack of them, `layers`. Which is above which comes from the `Band`: `NOTICE` (a toast), then `MENU` (popovers and menus), `DIALOG` (dialogs and the message under a field) and `LIST` (the open list of a control). In one band the layer that opened later is above; before, of two components of one kind it was the one that comes later in the window's tree. `Band::new` makes a band of the program's own, between these or above them; the heights from 200 are reserved.
- **A program that gives its own `deferred` elements a priority must put them in a layer.** The components no longer use the numbers 0 to 3: an element with a small number is under all of them, and so is a plain `deferred`, whose number is 0.
- A layer that stands in another one belongs to it and goes with it. Whatever its band, it is above that one and above all that is open in the same layer of the window, and below the window's next layer.
- The id of a popover, a dialog and a toast names its layer too. Two of different kinds in one element need two ids: with one, the window is drawn again without end.
- **For Tab and Shift+Tab a program calls `layers::focus_next` and `layers::focus_previous`** in the place of the window's own. With an exclusive layer open (`Layer::exclusive`; a dialog is one) they go round the controls in it and in the layers opened in it. With none they do what the window does. A component that uses Tab itself, as the code editor and its find box do, goes on doing so.
- For Escape it calls `layers::escape`, which runs what the innermost open layer that hears Escape does then, and says whether there was one. A popover answers with its `on_escape`, or with its `on_dismiss` when it has none, a dialog with its `on_dismiss`, and a select closes its list. An exclusive layer without a handler hears it too: the answer is `true` although nothing closes. A component that hears Escape itself goes on doing so.
- `layers::panel` marks the part of a layer that a press can be outside of, and `Panel::on_press_outside` says what such a press does. A press in the panel of a layer opened in this one is not outside.
- A dialog that opens behind another exclusive layer leaves the focus where it is, and takes it when it is drawn with none above it.
- The framework draws ten layers in one another. One that stands in more of them is drawn where it stands.
- `ViewTest::layers` (feature `test-support`) gives the open layers from back to front.
- **What a person sees:** a popover opened in a dialog is above the dialog; before, it was painted under it. An open list or a field's message in a dialog is under a dialog that opens later; before, it was painted over it. A press in a list or a popover past the edge of the dialog or popover it was opened in no longer closes that one, and the option pressed there is chosen. What is painted above has the press; before, an open list in a popover or a dialog took it from another layer painted over it. In a program that calls `layers::focus_next`, Tab pressed while the focus is behind an open dialog goes into it, unless the component that has the focus uses Tab itself.

## 0.1.5

- The UI framework these libraries draw with is its published version 0.3.0, which has a repository of its own now. Before, it was a commit of the repository it used to be part of. `Cargo.toml` takes it from the crates.io registry at exactly that version, like every other dependency, and nothing comes from a git repository any more. A program that uses these libraries takes the same version.
- The libraries and a program that uses them need Rust 1.100 or newer now, since the framework does. This repository is built with 1.100.0; before, with 1.98.1.
- In this version of the framework `App::open_window` answers later: it returns a task, and a program that uses the window it opened waits for that task. The example program does.
- The framework draws Hebrew and Arabic words from the right to the left now, and several in a row in that order too, with the numbers and the signs between them; before, it drew all letters from the left to the right. In a line that has such letters `CodeEditor` and `TextField` place the caret, find the character under the pointer and draw what is chosen by where the letters stand, so what is chosen can be coloured in two places of its line, and each letter keeps its own colour. The arrows still go through the text in its order.
- A character that turns the direction of the text after it (U+202A to U+202E, U+2066 to U+2069) works in this version of the framework; before, it did nothing. `CodeEditor` and `TextField` show it as U+FFFD, so that it turns nothing there. Elsewhere it turns what a program draws: `own_order` gives a text that comes from outside, such as a file's name, with these marks. U+200F and U+061C, letters of a right-to-left script that are not seen, stay as they are in all of these: numbers and signs after one can change places. `editor::words` says which characters turn the text (`reorders`), what stands for a character that the editor does not draw as it is (`picture`), and whether a character can bring right-to-left text into a line (`turns`).
- Nothing else changes in a component, nor in how it is called, but for `TabStrip`: an active tab that does not fit comes into view from the first frame. In the images of a program that uses them they look the same, but for the bar of one scroll area, which was 14 pixels too long before and has its right length in most of them now.
- What the framework itself does otherwise, for a program that draws with it: a tooltip that is still to appear is given up when the mouse wheel turns; a tab in a text is as wide as four spaces; a text is never cut inside a character made of several, as some emoji are; on Windows, text goes to the clipboard with that system's line breaks and comes back with `\n` alone; what a program does in `App::on_window_closed` runs while the window is still on the screen; and a child with full height no longer fills a box whose height comes from its content: without a height of its own it stretches.

## 0.1.4

- When the element that has the focus leaves the screen (a button in a box that closes, a row that is gone), `focus::keep` gives the focus to the nearest element around it that is still there and can have it. Before, nothing had the focus, and the keys reached no element until something was pressed with the pointer. What left takes the focus back when it is on screen again, unless the focus was moved meanwhile. After `Window::blur` an element around has the focus as well. A program calls it where the root view of its window renders, with the focus handle of its outermost element, which takes the focus when nothing nearer is left.
- Tab goes to a text field. Before, it passed over every one, and only a press, or the program, put the focus there.

## 0.1.3

- When a tree's rows are read again and the cursor's node is gone, the cursor moves to the nearest node above it that is still shown. Before, `TreeState::replace_children` moved it to the node whose children were read, even with a nearer one still there, and, when the whole tree was read, to the row that now had its index, which could be far away in another part of the tree. When no node above it is still shown, it goes to that row, as before.
- `TreeState::reload` does the same, still without a scroll of its own and without telling the program. The new row is selected only if one was, and a scroll that was asked for to the row that went goes to the new one.
- A tree read again with a few more rows than it had no longer takes memory for twice as many.
- `Announce` is now for any message that a program draws, not only for a `message_bar`. `Announce::show` puts the words in an element, and `Announce::say` takes an element that shows them in a way of its own: both give it the role, the name and the live setting of a message that is said as a status, said as an alert or only read.
- A new part of a window, `Announcer`: the program says a message when the thing happens, and one place of the window, which shows nothing and takes no room, has assistive technology say it once each time it happens: also when no panel shows the message, when two do, and when its words are those of the message before. Each frame brings one new message at most. An alert goes before what is no alert; of the alerts that wait together only the first cuts what is being said; and words that wait already are said once.
- Assistive technology now says a `toast` when it comes or its message changes, after what is being said. Before, it was a status that nothing announced. With `Toast::announce` a program whose `Announcer` says those messages has the toast only read.
- On macOS a status and an alert are not said yet: the system says the value of an element there, and these have a name alone.
- `automation::elements` (feature `automation`) gives each of two elements on screen with one id its own description. Before, both had the one of the element that was built last.

## 0.1.2

- When the rows of a list or a tree change and the row at the top of the view goes, the next row in view that is still there stays where it was on screen. Before, the rows moved up by the height of what went above it.
- In lists whose rows are measured, a taller row shown for the first time no longer pushes down the row that stayed through a change, nor out of view the row a scroll was asked for.
- When the rows change before the next frame, a scroll made in the same moment is no longer lost, and a scroll asked for with `ListState::select` goes to its row by key; one asked for with `ListState::scroll_to` goes to the row that has the index at that frame. A cursor set before the first frame follows its row too.
- `ListState::set_cursor` moves the cursor to a row without a scroll and without telling the program, for rows that change without the person asking. When a node goes with the cursor on it, the cursor still moves to the parent whose children changed, or, when the whole tree is read again, to the row that now has its index; `replace_children` and `remove_child` also scroll that row into view. Called before them, with a row that stays, `set_cursor` keeps the view where it is.
- When a change of the rows moves a tree's cursor, `Tree::on_select` hears the index that the row has when the tree is drawn. Before, another change in the same moment could leave that index wrong.
- A new component, `message_bar`: a message about what a panel shows, with the actions that answer it, in a band above the panel's content. It takes its own height and never the focus, and its actions go under the message where the panel is narrow. With `Announce` the program chooses how assistive technology says the message: as a status, as an alert, or only when the person reads it.
- `Accessible::accessible_live`, the last call on an element, has assistive technology say the element's name when the element comes or its name changes. A role alone, a status or an alert included, is never said by itself.
- `automation::Shown` (feature `automation`) has a new field, `live`: how the element asked for its name to be said. Code that builds a `Shown` field by field, or takes it apart without `..`, needs it to compile.
- `Button::accessible_description` and `Pressable::description` give a control a text that assistive technology says after its name. The tooltip of a control with a label or a name of its own is still only seen: a program whose tooltip says more gives its text here too.
- Each shown row of a tree takes 24 bytes of memory in place of 40, and adding or taking away a child goes over the rows of its parent fewer times. Row keys are the program's own numbers: a tree's sets of them are quicker, and no longer resist numbers chosen from outside to slow them down.
- Two new methods with defaults. `TreeHierarchy::each_child` gives the children of a node in one call wherever the tree builds rows, which a program with its nodes in a list answers in one pass. `ListRows::indices_of` finds several rows at once: a program with a `ListRows::index_of` of its own writes this one too, or the list reads the keys of its rows to find them.

## 0.1.1

- Nothing changes for a program that uses the libraries: the same public API, the same icons and the same behavior.
- Every source file and every embedded icon now has a path that a check can read from the text: each module lies where its `mod` line looks for it, and each icon names its own file. A test compares each embedded icon with the file of its name.

## 0.1.0

- The first version of GeppUI: the layout engine (`geppui-board`), the components (`geppui`) and the Board component (`geppui-board-view`), with an example program that uses them (`examples/geppui-consumer`).
- The repository builds, tests and checks on its own: format, lints, tests, the example, the dependency policy and a secret scan, locally and in its CI.
