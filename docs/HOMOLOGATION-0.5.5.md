# Markdown Rust 0.5.5 homologation

On 2026-12-28 the owner approved the build with the install and interface improvements. This page separates that approval from the laboratory results and from what nobody has confirmed.

## Approved by the owner

The build delivered for that test: version number 0.5.4, `release` profile, packaged from `b6fab54`. SHA-256 of its portable EXE: `fff99f0995da34893b39b8a9cc8e2c72353c49933380634fca468042c5f0606e`. The owner approved the build as tested and did not list scenarios one by one.

The 0.5.5 packages are another binary. Between the two, the compiled files that changed are the version number (`Cargo.toml`, `Cargo.lock`, `assets/app.rc`) and the news of the version (`assets/news.json`).

## Not homologated in this round

The laboratory results do not count as approval of these items:

- **Real Setup:** installing, reinstalling, updating and uninstalling, with the shortcuts on a real Desktop and Start menu. Only a simulation of its shortcut and removal steps was run.
- **File associations of an installed copy:** applying the types in Preferences, confirming in Windows Settings, and the state and icon afterwards.
- **A complete update through GitHub:** from the notice in an installed copy to the new version open. The laboratory used a local server, a test key and a stub installer.
- Screen readers used by a person, and Windows 10.

The owner's report on [0.5.3](HOMOLOGATION-0.5.3.md) covers Setup and associations of that version only.

## Laboratory results

See the [audit](INSTALL-AND-UI-IMPROVEMENTS.md#verification) and the [updater](UPDATES.md#laboratory-verification).
