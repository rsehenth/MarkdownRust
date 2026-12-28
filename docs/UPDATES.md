# Updates

How Markdown Rust finds, checks and hands over a new version. The rules follow the updater of Markdown Core 1.3.0, read as a reference. Nothing of its channel is used: the product, repository, file names and key are others, and a manifest of one is refused by the other.

**0.5.3 Preview cannot check.** Its `PUBLIC_KEY` is `None`, and Preferences explains it. Those users install a newer version by hand. **0.5.4 has the public key** and checks for newer signed stable releases. The SHA-256 of that key in SPKI DER, computed from `src/updates.rs`, is `d00182be529ac055bbcf1344c16e63831e7ae2172ea8b97f24b490ef6bb1a326`.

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

A release that is not marked as a pre-release and has a higher `vX.Y.Z` is the one checked. If its manifest or signature is missing or wrong, the check fails and no older release is offered in its place.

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

This is the proposed identity. It takes effect only when the owner approves it.

| Item | Proposal |
| --- | --- |
| Key | A new ECDSA P-256 key, used only for the update manifests of Markdown Rust. The key of Markdown Core is not reused |
| Product | `com.markdownrust.app` |
| Repository | `rsehenth/MarkdownRust` |
| Files | The names in [Format of a release](#format-of-a-release-proposed) |
| Public fingerprint | SHA-256 of the public key in SPKI DER. The owner records it when the key is made |
| Custody | The owner alone keeps the encrypted private key and its passphrase, outside the checkout, with a protected backup in another place |
| Loss or theft of the key | A new key and a version installed by hand. No client accepts two keys today |

Changing the product, the repository or the file names after the first release breaks the updates of who already has it.

**When to put the key in.** Users of 0.5.3 Preview must install an enrolled version manually before they can receive a newer signed stable release.

**Preview on GitHub.** The published `v0.5.3` is a pre-release. GitHub's pre-release flag keeps previews out of automatic update checks. A preview with a detached manifest signature can be verified manually. The manifest's `stable` value is part of the signed protocol.

## Laboratory verification

`node tools/updates.mjs` runs the real window against a server on this computer, with a key made in memory for each run, invented versions and invented packages. It never reaches GitHub. On 2026-12-28, 31 of 31 cases passed. The cases about the stable-only policy, signatures and changed files (11) also passed on the published 0.5.4 executable.

| Subject | What was seen |
| --- | --- |
| Manual and automatic check | By hand from Preferences. Automatic: off by default, once a day, stops and starts again with the switch |
| Stable only | Pre-releases, drafts and versions with a suffix are ignored, however new. A stable release below them is offered. The same or an older version is not |
| Notice | Takes no focus, waits for open windows, does not return for a dismissed version, returns for a newer one |
| Download and cancel | Starts only with the button. Cancel removes what arrived. If the server stops sending, Cancel takes effect when the wait ends, up to 15 seconds later |
| Errors | No network, server error, GitHub limit, incomplete release, no file for this kind of copy |
| Refused | Changed manifest, changed signature, another key, missing manifest or signature, another address, and a changed, longer or shorter package, also when changed after the download |
| Unsaved documents | Cancel keeps the program and the text. Save writes it first. Do not save leaves the file as it was. A second window stops the installation |
| Portable copy | Verifies and shows the file. Replaces nothing |

**Simulated:** in the cases of an installed copy, the installation mark was put by the test and the "installer" was a program that only leaves a mark. **Not verified:** Setup replacing a running installed version from end to end, the result after it opens again, a download from GitHub, and a manifest signed with the production key. These need a disposable Windows and a real stable release.

## Packaging status

The local installer accepts `--updated` and retries replacement while the app exits. It keeps the user's current language and file-type registrations. The portable EXE stays compatible with the updater's format. A ZIP with the same EXE and the notices is also available for manual distribution. See the [Windows package guide](WINDOWS-PACKAGE.md) for the remaining VM checks.

The packages have no Authenticode signature. Windows may show a SmartScreen warning. The update signature authenticates manifest bytes for Markdown Rust and serves a separate purpose from Authenticode.

## Owner custody and production signing

Generate a dedicated P-256 key only after approving the identity and its recovery plan. Use a private storage location outside the checkout and release folders. Keep a protected backup under the same custody. The commands below are for the owner to run locally with OpenSSL and PowerShell. Use a new path for the key and enter its passphrase at the local prompt.
If OpenSSL is available only through Git for Windows, run `Set-Alias openssl 'C:\Program Files\Git\usr\bin\openssl.exe'` first. Replace the vault path with an existing, owner-controlled location.

```powershell
$privateKey = 'X:\OwnerVault\MarkdownRust-P256.pem'
$publicDer = Join-Path $env:TEMP ('markdown-rust-public-' + [guid]::NewGuid() + '.der')
$publicSpki = [IO.Path]::ChangeExtension($publicDer, '.txt')
if (Test-Path -LiteralPath $privateKey) { throw 'Choose a new key file' }
openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256 -aes-256-cbc -out $privateKey
if ($LASTEXITCODE) { throw 'Key generation failed' }
openssl pkey -in $privateKey -pubout -outform DER -out $publicDer
if ($LASTEXITCODE) { throw 'Public key export failed' }
[Convert]::ToBase64String([IO.File]::ReadAllBytes($publicDer)) |
  Set-Content -Encoding ASCII -LiteralPath $publicSpki
Get-Content -LiteralPath $publicSpki
(Get-FileHash -Algorithm SHA256 -LiteralPath $publicDer).Hash.ToLowerInvariant()
```

Review the public SPKI and fingerprint. Approve the public key before embedding its Base64 value in `PUBLIC_KEY` in `src/updates.rs`. Commit that change, then make the [definitive build](#definitive-build). Retain the package hashes, source commit, public fingerprint and manifest bytes for approval. The first build with the key requires a manual installation.

After approving those files, run the signing commands from the Markdown Rust checkout. If using a new PowerShell session, first set `$privateKey` and `$publicSpki` to the same local files as above. Use the public fingerprint from key enrollment and the manifest hash from the approved checksum file.

```powershell
$release = 'C:\Path\To\ApprovedRelease'
$version = '<approved version>'
$approvedFingerprint = '<approved lower-case SHA-256 of public SPKI DER>'
$approvedManifestHash = '<approved SHA-256 of markdown-rust-update.json>'
$manifest = Join-Path $release 'markdown-rust-update.json'
$signature = "$manifest.sig"
if ((Get-FileHash -Algorithm SHA256 -LiteralPath $manifest).Hash -ne $approvedManifestHash) {
    throw 'The manifest differs from the approved release'
}
if (Test-Path -LiteralPath $signature) { throw 'A signature already exists' }
$derSignature = Join-Path $env:TEMP ("markdown-rust-signature-" + [guid]::NewGuid() + ".der")
openssl dgst -sha256 -sign $privateKey -out $derSignature $manifest
if ($LASTEXITCODE) { throw 'Signing failed' }
node tools/release-manifest.mjs convert-signature $derSignature $signature
if ($LASTEXITCODE) { throw 'Signature conversion failed' }
node tools/release-manifest.mjs verify $release $version $publicSpki $approvedFingerprint
if ($LASTEXITCODE) { throw 'Release verification failed' }
Remove-Item -LiteralPath $derSignature
Get-FileHash -Algorithm SHA256 -LiteralPath $manifest, $signature
```

Keep the private key and passphrase in owner custody. A signing handoff needs the public SPKI, its fingerprint and the detached signature. Use the tag and exact manifest asset names listed above. Add the signature to the checksum file after verifying it. On release day, verify what GitHub serves against the approved bytes. Rotation after key loss requires a manual installation with a new trusted public key unless clients already trust a replacement.

## Definitive build

Use the exact executable bytes and build commit recorded in `BUILD.txt`. If compiled inputs or the enrolled key change, start again from step 1. For a notes-only change, keep the verified binaries and build record, regenerate the unsigned manifest in a new directory, and send its new hash for review before signing.

1. Commit the approved public key, the release notes and the documents. The checkout must be clean.
2. Build and package with the `release` profile, in a new folder:

   ```powershell
   .\tools\build-windows.ps1
   .\tools\package-windows.ps1 -App .\target\x86_64-pc-windows-msvc\release\markdown-rust.exe -MakeNsis 'C:\Tools\nsis-3.11\makensis.exe' -Output .\results\<new folder>
   ```

3. Run the relevant checks on the packaged portable EXE (`MR_EXE`). Compare its hash with the payload in Setup and the EXE inside the ZIP.
4. The owner reviews `BUILD.txt`, `SHA256SUMS.txt`, the manifest and the notes. Verify the lifecycle of that Setup in a disposable Windows VM or Sandbox.
5. The owner signs the approved manifest with the commands above, and the verification passes.
6. After authorization to send the release to GitHub, confirm the remote state. Create the annotated tag for the approved version on the commit in `BUILD.txt`. Check the remote ancestry before using a regular push.
7. Create a draft for review. Mark a Preview as a pre-release. Attach Setup, the portable EXE and ZIP, the third-party license archive, `BUILD.txt`, `SHA256SUMS.txt`, the manifest and its signature. Use [the release notes](RELEASE-NOTES.md), written from the [template](RELEASE-TEMPLATE.md), as the draft body. Compare the draft downloads with the approved hashes before publishing.
