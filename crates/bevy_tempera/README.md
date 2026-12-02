# bevy_tempera

Styled, theme-aware UI widgets for `bevy_ui`: buttons, dialogs, menus, selects, sliders, rows. This is the styled layer of the family, the counterpart of `bevy_feathers`; it draws widgets whose behaviour lives in `bevy_tempera_widgets` and whose colours come from `bevy_tempera_theme`.

Part of the [`bevy_tempera` family](https://github.com/PoHsuanLai/tempera): UI libraries for Bevy 0.20, split into an unstyled behaviour layer (`bevy_tempera_widgets`) and a styled layer (`bevy_tempera`), plus shell crates (theme, dock, tree, input, settings). Optional features: `dock` (chrome for `bevy_tempera_dock`) and `input` (command-backed shortcuts via `bevy_tempera_input`).

## Install

```sh
cargo add bevy_tempera
# optional integrations
cargo add bevy_tempera --features dock,input
```

| bevy | bevy_tempera |
| --- | --- |
| 0.20 | 0.1 |

## Links

- [Family overview and crate map](https://github.com/PoHsuanLai/tempera#readme)
- [API documentation on docs.rs](https://docs.rs/bevy_tempera)

## License

Licensed under either of MIT or Apache-2.0, at your option.
