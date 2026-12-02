# Contributing

## Prerequisites

- Rust 1.97.1 or newer (Bevy 0.20's MSRV).
- On Linux, Bevy's system libraries: `libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev`.
- **clang and mold.** The committed `.cargo/config.toml` links with
  `clang -fuse-ld=mold` on x86_64 Linux. Install both, or delete or override that
  file locally to use the default linker.

## Checks

Run these before opening a PR; CI runs the same:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features
```

## Architecture

The crates mirror Bevy's own split: an unstyled behaviour layer
(`bevy_tempera_widgets`, like `bevy_ui_widgets`) and a styled layer
(`bevy_tempera`, like `bevy_feathers`), with tokens in `bevy_tempera_theme` and
shell crates (dock, tree, input, settings) above them. A test in
`crates/bevy_tempera_widgets/tests/layering.rs` fails if a lower layer depends on a
higher one. Read the
[design document](docs/design/002-bevy-native-architecture.md) before moving code
between crates. The shell crates must not name any particular application.

## Widgets propose, the app decides

A widget never applies a user's change itself. A click, drag or keystroke emits a
proposal (`ValueChange<T>`, or a widget-specific event) and leaves the widget's
state alone; the application decides whether to apply it. Self-updating behaviour
is opt-in (`TemperaSelfUpdatePlugin`), never registered globally. New widgets
follow the same rule.

## Pull requests

Update `CHANGELOG.md` for user-visible changes, add tests, and keep commits logical.
