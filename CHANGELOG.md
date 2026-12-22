# Changelog

One entry per delivered version. The workspace version in `Cargo.toml` equals the first heading below.

## 0.1.1

- Nothing changes for a program that uses the libraries: the same public API, the same icons and the same behavior.
- Every source file and every embedded icon now has a path that a check can read from the text: each module lies where its `mod` line looks for it, and each icon names its own file. A test compares each embedded icon with the file of its name.

## 0.1.0

- The first version of GeppUI: the layout engine (`geppui-board`), the components (`geppui`) and the Board component (`geppui-board-view`), with an example program that uses them (`examples/geppui-consumer`).
- The repository builds, tests and checks on its own: format, lints, tests, the example, the dependency policy and a secret scan, locally and in its CI.
