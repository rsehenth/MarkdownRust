# Markdown Rust: rules for agents and contributors

A native Markdown editor for **Windows x64**, written entirely in Rust. Markdown Core 1.3.0 is the functional and visual reference. Read [ROADMAP.md](ROADMAP.md) before starting work: it says which stage is open. [docs/PLAN.md](docs/PLAN.md) holds the architecture, the parity criteria and the risks.

## Product

- Interface and editor are native Rust. Electron, Tauri, WebView and browsers are not a base for any part of the interface.
- If a framework limit is structural, look for a native Rust alternative before proposing another architecture.
- Independent product: its own repository, profile folder and identifiers. It never joins the Markdown Core update channel.
- A feature is **done** only when it does what 1.3.0 does. Showing the source with a notice (Vega, flowchart.js, js-sequence, raw HTML) is a placeholder and stays open in the roadmap.
- Themes use a native format. Keep the identity and the official themes of Markdown Core as the reference. CSS themes are incompatible; document it wherever themes are described.
- Interface texts must come from translation files, starting with EN-US and PT-BR and open to the other Markdown Core languages. The texts of the proof are still fixed in the source.

## Stages

- Work only on the stage marked open in ROADMAP.md. The next one starts after the owner approves the executable.
- Update ROADMAP.md in the same commit that changes the state of an item.

## Safety

These have no exceptions:

- Leave the Markdown Core repositories, worktrees, releases, installation and profiles unchanged. Read them only as a reference.
- Use disposable documents and profiles.
- Never read, write or clear the real clipboard. Tests that touch copy, cut or paste replace the clipboard first (`EditorState::set_clipboard_writer`).
- Graphical tests run through `tools/probe`, which opens the program on a separate Windows desktop. Send keys through GPUI's input path (`src/drive.rs`). `SendInput` and similar calls type into the owner's desktop.
- Never open the production signing key.
- Push, tag, sign or publish only when the owner asks for that action. Local commits are allowed.

## Performance

The reason for this project. Measure before claiming, and keep these properties:

- Only visible content is laid out; long documents stay virtual.
- An edit costs in proportion to the edit. Every change of the text goes through `EditorState::edit`, which records it for undo.
- Undo keeps the changed text, never copies of the document.
- Images, diagrams and formulas render outside the interface thread. Caches have a limit and release what is not used.

## Tests

- Run the tests of what changed. Full suites are for release candidates or when the owner asks.
- A failing or weakened test is reported, never hidden. State what was not verified.
- **Rust Anything** may compare pure functions, with inputs written by us and an independent test beside it. "Gate passed" is not proof. Never run its `setup` or install its global integration.

## Reuse

- Record the origin, version and license of every reused component in THIRD_PARTY_NOTICES.md, and every change to vendored code in its `CHANGES.md`.
- **Never copy** from the Zorite application, Inviscid, or Zed's `editor` and `markdown` crates: GPL. `zorite-editor` and GPUI are permissive.
- New visual assets are made with Sculta.

## Commands

`./cargo.sh` replaces `cargo`: it uses the project's own toolchain and package cache.

Documentation, comments and commit messages are in English.
