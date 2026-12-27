# Updates

How Markdown Rust finds, checks and hands over a new version. The rules follow the updater of Markdown Core 1.3.0, read as a reference. Nothing of its channel is used: the product, repository, file names and key are others, and a manifest of one is refused by the other.

**Production is off.** `PUBLIC_KEY` in `src/updates.rs` is `None`. Without it the page in Preferences explains why, its controls are disabled, and the program never asks GitHub for a version.

## What the person sees

| Step | Behavior |
| --- | --- |
| Check | **Preferences → Updates**, or **Help → Check for Updates**. Automatic checks are off by default: when on, about once a day, first after one minute, in the first window only |
| Found | The automatic check shows a small notice in the corner. It takes no focus, waits while a window of the program is open, and does not return for that version once closed |
| Download | Only with the button. It can be canceled; what is incomplete is removed |
| Portable | Shows the verified file in its folder, with the steps to replace the program by hand. Nothing is replaced |
| Installed | Asks for confirmation, then about each unsaved document. Checks the file again, starts the installer and leaves. Canceling, a failed save, a new edit, another open window or a changed file stops it, and the program stays open |

## What is checked

1. The list of releases comes from the GitHub API, over HTTPS, without cookies. Drafts, previews and names other than `vX.Y.Z` are ignored; two releases with the same version are an error.
2. Every address must start with the release folder of this repository. One redirection is followed, only to the storage of GitHub.
3. The signature is ECDSA P-256 over SHA-256, 64 bytes, checked by Windows (CNG) with the key inside the program. Only then is the manifest read.
4. The manifest must be exact: schema, product, repository, channel, version, tag, file names, sizes up to 512 MiB and hashes. Unknown or repeated properties and other ways of writing the same data are refused.
5. The version must be higher than the installed one. An older signed release is never offered.
6. Size and SHA-256 are checked after the download and again before use. The checked file stays open without write sharing until the installer runs, so no program can swap it in between.

Downloads are in `updates\pending-*` in the profile, and removed after a week or at the first start of a newer version.

## Format of a release (proposed)

A stable release `vX.Y.Z` with these files:

| File | Content |
| --- | --- |
| `markdown-rust-update.json` | Manifest, compact JSON with the properties in this order |
| `markdown-rust-update.json.sig` | Its signature, 64 bytes (IEEE P1363) |
| `markdown-rust-win-x64-X.Y.Z-setup.exe` | Installer |
| `markdown-rust-win-x64-X.Y.Z-portable.exe` | Portable program |

```json
{"schema":1,"product":"com.markdownrust.app","repository":"rsehenth/MarkdownRust","channel":"stable","version":"X.Y.Z","tag":"vX.Y.Z","notes":"…","artifacts":[{"platform":"win32","arch":"x64","kind":"nsis","name":"…","size":0,"sha256":"…"}]}
```

`tools/updatekit.mjs` writes this format for the tests, with a key that exists only in memory.

## First run, update and reinstallation

`guide.json` in the profile has the last version whose guide or news the person ended, and the installation it was in.

| Situation | Told apart by | Shows |
| --- | --- | --- |
| First run | No `guide.json`, `settings.json` or `session.json` | Welcome Board |
| Closed before the end | `guide.json` without a version | Welcome Board again |
| Update | A lower version in `guide.json`, or a profile of 0.5.0, which has no such file | News of the installed version |
| Normal start | Same version | Nothing |
| Same version installed again | Same version, another text in `markdown-rust-installed` | Nothing over the page: a line in the status bar, once. Settings, session and documents stay |
| Older version | A higher version in `guide.json` | Nothing. The higher version is kept, so its news do not repeat |

A portable copy has no installation mark, so replacing it with the same version is a normal start.

The news are in `assets/news.json`, by version and language. A version without a translation shows the English text and says so; a version without notes shows nothing. A test fails when the version in `Cargo.toml` has no notes in the three languages.

## Decisions of the owner before production

1. **The signing key.** Who makes it, where the private half is kept, and how it is replaced if lost. Only the public half enters the program. The key of Markdown Core must not be reused.
2. **The names.** `com.markdownrust.app`, the repository and the file names above are proposals. Changing them after the first release breaks the updates of who already has it.
3. **Releases.** The repository is public and has no release. The first version with a key cannot update anyone: it has to be installed by hand.

## Not ready (stage 6)

- **There is no installer.** It has to accept `--updated`, wait until the program ends, write a new text to `markdown-rust-installed` beside the executable at each installation, and never touch the files or registry entries of Markdown Core.
- **There is no portable package** for distribution. Today's executable runs by itself and counts as portable, but its profile stays in `%APPDATA%\Markdown Rust`.
- **No Authenticode signature.** Windows may show a SmartScreen warning, as with Markdown Core.
