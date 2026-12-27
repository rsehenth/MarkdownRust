# Third-party notices

`THIRD_PARTY_CRATES.txt` lists every crate compiled into the Windows x64 program, with its license and source. `node tools/licenses.mjs --write` refreshes it. The packages carry the complete texts in `THIRD_PARTY_LICENSES.zip`, including those of the code, fonts and color profiles embedded in a crate. `licenses/` has the texts that a crate does not ship, taken from its repository at the commit it was published from. `licenses/SOURCES.txt` says which is which, and packaging stops when a crate has no text.

`glidesort` and `mac` offer MIT or Apache-2.0 without a license file in their repositories. Markdown Rust uses them under Apache-2.0, with the standard text. The text of `seahash` comes from the main branch, because the published commit has none.

`cssparser`, `cssparser-macros`, `dtoa-short` and `option-ext` are under MPL-2.0 and used unchanged. `krilla` says that one of its methods is adapted from `resvg` when it was under MPL-2.0. Their source is at the addresses in `THIRD_PARTY_CRATES.txt` and at `https://crates.io/crates/<name>/<version>`.

| Work                                                                                         | Used for                                                             | License           |
| -------------------------------------------------------------------------------------------- | -------------------------------------------------------------------- | ----------------- |
| [MarkText](https://github.com/marktext/marktext), Luo Ran and MarkText contributors            | Origin of Markdown Core                                              | MIT               |
| [Markdown Core](https://github.com/rsehenth/markdown-core)                                    | Reference; `src/document.rs`, `src/session.rs`, `tools/`, `research/rust-anything/unit/`, the texts in `assets/locales/`, the colors in `assets/themes.json` and the idea of the logo and of the document icon (`assets/brand/`) derive from it | MIT               |
| [GPUI](https://github.com/zed-industries/zed), Zed Industries (published as `gpui-pre`)        | Window, text and drawing                                             | Apache-2.0        |
| [gpui-component](https://github.com/longbridge/gpui-kit), Longbridge                          | Controls and source editor                                           | Apache-2.0        |
| [zorite-editor](https://github.com/packetThrower/zorite), Will Lehnertz                       | Visual Markdown editor; `vendor/zorite-editor` is a changed copy | MIT               |
| [ratex-gpui](https://crates.io/crates/ratex-gpui), Will Lehnertz, and RaTeX                    | Formulas                                                             | MIT               |
| [AccessKit](https://github.com/AccessKit/accesskit) | Screen readers; `vendor/accesskit_windows` is a changed copy. Its `src/node.rs` derives from Chromium: license in `LICENSE.chromium` there | MIT or Apache-2.0, and BSD-3-Clause |
| [Typst](https://github.com/typst/typst) | PDF export | Apache-2.0 |
| [pulldown-cmark](https://github.com/pulldown-cmark/pulldown-cmark) | Markdown for the PDF and the HTML | MIT |
| [merman](https://crates.io/crates/merman)                                                     | Mermaid diagrams                                                     | MIT or Apache-2.0 |
| [Open Sans 3.000](https://github.com/googlefonts/opensans), The Open Sans Project Authors | Document font; license in `assets/fonts/` | OFL-1.1 |
| [DejaVu Sans Mono](https://dejavu-fonts.github.io/), Bitstream and the DejaVu authors | Code font; license in `assets/fonts/` | Bitstream Vera and public domain |
| [Lucide](https://lucide.dev), through `gpui-kit-assets` | Interface icons | ISC |
| [syntect](https://github.com/trishume/syntect) and [two-face](https://github.com/CosmicHorrorDev/two-face) | Code colors and grammars; the license of each grammar is in `licenses/two-face-4f766bcb/` | MIT, and MIT or Apache-2.0 |
| [encoding_rs](https://github.com/hsivonen/encoding_rs) and [chardetng](https://github.com/hsivonen/chardetng), Mozilla and Henri Sivonen | Reading and detecting encodings | Apache-2.0 or MIT, encoding_rs also BSD-3-Clause |
| [notify](https://github.com/notify-rs/notify) | Told by Windows when a folder changes | CC0-1.0 |
| [ignore](https://github.com/BurntSushi/ripgrep/tree/master/crates/ignore), Andrew Gallant | Search in folders, respecting `.gitignore` | Unlicense or MIT |
| [similar](https://github.com/mitsuhiko/similar), Armin Ronacher | Comparison with the file on the disk | Apache-2.0 |
| [embed-resource](https://github.com/nabijaczleweli/rust-embed-resource) | Puts the icon in the executable; not part of it | MIT |
| [Rust Anything](https://github.com/erkamyaman/rust-anything) 6.4.0, Erkam Yaman | Generated the support code of `research/rust-anything/unit/rust/facade-rs`; not part of the program. License in `research/rust-anything/` | MIT |
| [Sculta](https://www.npmjs.com/package/sculta-3d) 0.5.1 | Drew the logo and the document icon; not part of the program or of this repository | GPL-3.0-or-later, the tool only |
| [NSIS](https://nsis.sourceforge.io/Download) 3.11 | Unicode Windows installer and uninstaller runtime with zlib compression. The package includes the upstream `COPYING` file as `NSIS-LICENSE.txt`. | zlib/libpng |
| [Microsoft Visual C++ 14.51 runtime](https://learn.microsoft.com/en-us/cpp/windows/redistributing-visual-cpp-files) | C runtime linked into the Windows distribution binary by the Microsoft C++ build tools. | Microsoft Visual Studio license terms |

The code themes carry the names of their origins (Nord, Dracula, Solarized, Gruvbox and others). Their colors come from the style sheets of Markdown Core 1.3.0.

The Zorite application is GPL-3.0-or-later. No code of it is used; only the libraries above, which their author publishes under MIT.

The Academic and Liber styles of the PDF and HTML exports are written for this program after the themes of the same name of Markdown Core 1.3.0 (MIT).

[Pandoc](https://pandoc.org) (GPL-2.0 or later) and the dictionaries of Windows are not part of this program. It runs the Pandoc installed on the computer as a separate program, and only when asked. A PlantUML server is used only when the person turns it on.
