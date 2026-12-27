# Markdown Rust 0.5.3 homologation

On 2026-12-27 the owner reported a satisfactory test on another computer with Windows 11. This page has only what the owner confirmed.

## Packages

The owner ran the three packages of 0.5.3: Setup, the portable EXE and the portable ZIP. The candidate delivered for that test was built from `a213c23` with the `fast` Cargo profile. The hashes of the copies used on that computer were not reported.

## Confirmed by the owner

| Area | Scenario |
| --- | --- |
| Documents | Open, edit and save |
| Interface | Tabs, visual, reading and source modes, formatting panel |
| Session | Close and reopen with the tabs, or recover unsaved text |
| First run | Welcome Board, interface language and themes |
| Setup | Installation finished and the program opened from the Start menu |
| Removal | Uninstall finished and kept the documents and the profile |
| File types | Markdown Rust confirmed as the default in Windows, and a file opened from Explorer |

## Not covered by this report

- Any update, from the check to the installation. It was tried only with a test key, a local server and a stub installer.
- Reinstalling over an existing copy with another Setup language, installing with `.md` cleared or no type selected, and which languages and file types were used. These were simulated: see [the package guide](WINDOWS-PACKAGE.md#isolated-verification).
- Windows 10, other editions, live screen readers and performance on that computer.
- Packages built later. A rebuild with the `release` profile or with a public key is another binary.
