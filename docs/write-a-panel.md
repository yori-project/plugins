# Write a portable panel in Rust

A panel is one program that reads an event, changes its state and answers
with what to show. Yori draws it. A panel has no network, files, clock,
environment or terminal, so most plugins are a small amount of plain
Rust. [Notebook](https://github.com/yori-project/yori-notebook-plugin) is a
full example.

## Start

1. Install Rust with `rustup`, then add the target:
   `rustup target add wasm32-wasip1`.
2. Create a program with `cargo new my-plugin`.
3. Copy the `panel-api` folder and `rustfmt.toml` from the
   [Notebook repository](https://github.com/yori-project/yori-notebook-plugin)
   into it. The panel API is not on crates.io yet. Leave the copy as it
   is, so that reviewers can compare it.
4. Set up `Cargo.toml`. The release settings keep the module small.

   ```toml
   [workspace]
   members = ["panel-api"]
   resolver = "3"

   [package]
   name = "my-plugin"
   version = "1.0.0"
   edition = "2024"
   publish = false

   [dependencies]
   yori-panel-api = { version = "=0.4.0", path = "panel-api" }

   [profile.release]
   strip = true
   panic = "abort"
   lto = true
   codegen-units = 1
   opt-level = "s"
   ```
5. Commit `Cargo.lock` with your source.

## A whole panel

This counts, and remembers its count.

```rust
use yori_panel_api::{Component, Event, Item, View, serve};

fn main() -> std::io::Result<()> {
    let mut count = 0_u32;
    serve(|event| {
        match event {
            Event::Open { state, .. } if state.is_empty() => count = 0,
            Event::Open { state, .. } => count = state.parse().ok()?,
            Event::Submit { action: 1, .. } => count = count.saturating_add(1),
            _ => return None,
        }
        Some(View {
            components: vec![
                Component::Text { label: format!("Counted {count}") },
                Component::Actions { items: vec![Item { id: 1, label: "Count".into() }] },
            ],
            state: count.to_string(),
        })
    })
}
```

## Rules that matter

- **`state` is your save file.** Return all of it with every view. Yori
  hands the last one back on the next open, if the person allowed private
  storage. Put a format number in it.
- **Refuse state you don't understand** by returning `None`. Yori then
  keeps the saved copy. An empty list would replace it.
- **Every event carries every input's text.** Keep it before you act, or a
  half-typed line is lost.
- **On opening, saved inputs come in `fields`.** Return the same inputs
  with the same text, in the same order.
- **Ids** are nonzero, unique across inputs and actions, and stay with the
  same thing while it is shown. Entries keep theirs when the list changes.
- **Work with every permission off.** Each one starts off and can be taken
  back. Without storage, the panel forgets everything when it closes, and
  Yori says so.
- **Limits:** 24 components, 8 inputs and 128 actions in one view, 256
  bytes in a label, 640 KiB of state. A view over a limit ends the panel.
- **`None` ends the panel**, so use it only for what cannot happen. Show a
  message for something a person can do.

The [full list of components and events](https://github.com/yori-project/yori-notebook-plugin/blob/main/docs/panel-v4.md)
is in the Notebook repository. Its parts on Mac signing are for native
panels and do not apply here.

## Test it

Test your update function directly, including reopening and refusals.
Then try the program over its real pipes on your own machine:

```sh
printf '%s\n' '{"api":4,"turn":0,"action":{"kind":"open"},"fields":[],"state":""}' | cargo run --locked --quiet
```

When it works, [publish it](portable.md#publish-a-portable-plugin).
