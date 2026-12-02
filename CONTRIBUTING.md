# Contributing

Needs Rust 1.97.1+ and, on Linux, `libasound2-dev libudev-dev libwayland-dev
libxkbcommon-dev`. The committed `.cargo/config.toml` links with
`clang -fuse-ld=mold` on x86_64 Linux; install both or override it locally.

CI runs:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features
```

Lower crates must not depend on higher ones (enforced by
`crates/bevy_tempera_widgets/tests/layering.rs`; see the
[design](docs/design/002-bevy-native-architecture.md)). Widgets emit proposals
(`ValueChange<T>`) and leave state to the app. Update `CHANGELOG.md` for
user-visible changes and add tests.
