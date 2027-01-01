# GeppUI

GeppUI is a set of reusable component libraries for desktop interfaces in Rust, built on the UI framework that the root `Cargo.toml` pins at a published release. The libraries know nothing about the programs that use them: a program installs its appearance and its texts, passes the ids of its elements, and composes the components. GeppIO uses them.

Windows is the validated system; Linux and macOS come later.

## Crates

| Crate | What it is |
| --- | --- |
| `src/geppui-board` | GeppUI Board: a pure layout engine for boards of widgets (areas, arrangements, reflow, guides, transfers, edit transactions). No dependencies. |
| `src/geppui` | GeppUI: the components (appearance and themes, metrics, motion, buttons and other controls, lines to choose from, badge, text field, a field of several lines for a message, popover, dialog, a question that a person has to mean, scroll area, virtual list and tree, flow of parts of any height, tab strip, splitter, a row that shows its first items that fit whole, a text that holds its lines while it is shown, message bar, toast, the pieces of a conversation (a card, a bubble, a line for what was done, the mark of what goes on, a progress bar), a code editor, a text from outside in its own order, on one line or on more, and a formatted text from outside, read and drawn), their keymap, focus registry and automation ids, the stack of the layers above a window's content, views that keep their state as they move between an area of the window and a modal, and the announcer, which says a window's messages to assistive technology. |
| `src/geppui-board-view` | The Board component: draws a board of widgets and runs its drag, resize, guide and transfer gestures over the layout engine. |
| `examples/geppui-consumer` | A small program, with its own workspace and lockfile, that uses only the public API of `geppui` and `geppui-board-view`. |

## Build and test

You need the Visual Studio Build Tools with the C++ workload and the Windows SDK, and rustup. `rust-toolchain.toml` selects the Rust version.

```powershell
. scripts/env.ps1
cargo build --locked --workspace
```

The first build downloads the dependencies.

Checks:

```powershell
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo deny --locked check -W unmaintained
```

## Example

```powershell
cd examples/geppui-consumer
cargo run --locked --target-dir ../../target
```

It opens a window with the components and a widget board, and a second window with a virtual list, a tree and a flow. Its tests, `cargo test --locked --target-dir ../../target`, draw with the fonts of the system. Its dependency policy is checked from its own folder with `cargo deny --locked check -W unmaintained`.

## Changes

[CHANGELOG.md](CHANGELOG.md) lists each version.

## License

Apache License 2.0. See [LICENSE](LICENSE) and the [third-party notices](docs/legal/README.md).
