# Third-party notices

This is a technical proof and is not distributed. `THIRD_PARTY_CRATES.txt` lists every crate compiled into the Windows x64 program, with its license and source. `node tools/licenses.mjs --write` refreshes it. A published program must also carry the complete license texts.

| Work                                                                                         | Used for                                                             | License           |
| -------------------------------------------------------------------------------------------- | -------------------------------------------------------------------- | ----------------- |
| [MarkText](https://github.com/marktext/marktext), Luo Ran and MarkText contributors            | Origin of Markdown Core                                              | MIT               |
| [Markdown Core](https://github.com/rsehenth/markdown-core)                                    | Functional reference; `src/document.rs`, `tools/` and `research/rust-anything/unit/` derive from it | MIT               |
| [GPUI](https://github.com/zed-industries/zed), Zed Industries (published as `gpui-pre`)        | Window, text and drawing                                             | Apache-2.0        |
| [gpui-component](https://github.com/longbridge/gpui-kit), Longbridge                          | Controls and source editor                                           | Apache-2.0        |
| [zorite-editor](https://github.com/packetThrower/zorite), Will Lehnertz                       | Visual Markdown editor; `vendor/zorite-editor` is a changed copy | MIT               |
| [ratex-gpui](https://crates.io/crates/ratex-gpui), Will Lehnertz, and RaTeX                    | Formulas                                                             | MIT               |
| [AccessKit](https://github.com/AccessKit/accesskit) | Screen readers; `vendor/accesskit_windows` is a changed copy | MIT or Apache-2.0 |
| [Typst](https://github.com/typst/typst) | PDF export | Apache-2.0 |
| [pulldown-cmark](https://github.com/pulldown-cmark/pulldown-cmark) | Markdown for the PDF | MIT |
| [merman](https://crates.io/crates/merman)                                                     | Mermaid diagrams                                                     | MIT or Apache-2.0 |

The Zorite application is GPL-3.0-or-later. No code of it is used; only the libraries above, which their author publishes under MIT.
