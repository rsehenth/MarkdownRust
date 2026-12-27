# Changes in this fork

Origin: `accesskit_windows` 0.35.3 from crates.io (MIT or Apache-2.0), copied on 2026-12-26. Its own tests, which need crates of its repository, were left out. The package has no license files; `LICENSE.chromium`, which `src/node.rs` cites, comes from the repository of AccessKit at tag `accesskit_windows-v0.35.3`.

- `src/text.rs`: answers `UIA_StyleIdAttributeId` with heading levels, quote and list, taken from the ancestors of the text. Without it a screen reader reads headings as plain text. To be proposed upstream when the owner allows it.
