# Release notes template

Use this for the body of each tagged release and for its `CHANGELOG.md` entry. It follows the organization of the WinCore Manager releases, in English only.

## Rules

- List only what the tag contains. Take versions, dates, file names and hashes from the built packages.
- Keep the four change sections in this order and omit the empty ones.
- Write each item as what the user can now see or do.
- Do not add a "Known limitations" section. Put what the user needs to know under **Before you install**.
- `tools/package-windows.ps1` reads `docs/RELEASE-NOTES.md`; the updater limit is 12,000 bytes.

## Release body

```markdown
# Markdown Rust <version>[ Preview]

## What's New

- <new feature>

## Improvements

- <change to an existing feature>

## Bug Fixes

- <what was wrong, and how it behaves now>

## Security

- <change that affects trust or safety>

## Downloads

| File | Use |
| --- | --- |
| `markdown-rust-win-x64-<version>-setup.exe` | Install for your Windows account. |
| `markdown-rust-win-x64-<version>-portable.zip` | Extract and run `MarkdownRust.exe`. |
| `markdown-rust-win-x64-<version>-portable.exe` | Run directly. |
| `THIRD_PARTY_LICENSES.zip` | Third-party licenses and attribution. |
| `SHA256SUMS.txt` | SHA-256 of the files above. |

## Before you install

- Windows x64. Tested on <Windows versions>.
- <Authenticode status of the executables>
- <Updater status>
```

List every attached file in **Downloads**, including a manifest or signature when there is one.

## Changelog entry

```markdown
## <version> - <Preview | Stable>

### What's New

- <same items as the release body>
```
