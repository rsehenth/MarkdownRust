# Markdown Rust 0.5.6 homologation

On 2026-12-30 the owner approved, after manual use, the fixes of the [0.5.5 audit](AUDIT-0.5.5.md) and the Save As dialog, including the local build of commit `c3f9537`, and authorized publishing them as a pre-release. The owner did not list scenarios one by one. Later the same day the owner decided to mark 0.5.6 as stable, so that an installed 0.5.5 can update to it; the items below were still open.

The 0.5.6 packages are another binary, with the version number and the news of the version changed. The laboratory results are in [the audit](AUDIT-0.5.5.md#qualification-of-the-056-preview).

## Not homologated

- **Real Setup:** installing, reinstalling, updating and uninstalling, with shortcuts on a real Desktop and Start menu.
- **File associations of an installed copy.** The status issue with `Applications\MarkdownRust.exe` in the [install audit](INSTALL-AND-UI-IMPROVEMENTS.md) stays open.
- **A complete update through GitHub.** Not tried before the release was marked as stable.
- Screen readers used by a person, Windows 10 and physical printing.
