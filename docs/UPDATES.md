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

**When to put the key in.** The recommendation is before the 0.5.3 Preview. A Preview without a key can never update itself, so every person who installs it has to install a later version by hand. A Preview with the key can receive the next stable release.

**Preview on GitHub.** Mark the release of 0.5.3 as a pre-release. The updater ignores pre-releases, so a second Preview would not be offered either. Only a release without that mark reaches the updater.

## Packaging status

The local installer accepts `--updated` and retries replacement while the app exits. It keeps the user's current language and file-type registrations. The portable EXE stays compatible with the updater's format. A ZIP with the same EXE and the notices is also available for manual distribution. See the [Windows package guide](WINDOWS-PACKAGE.md) for the remaining VM checks.

The packages have no Authenticode signature. Windows may show a SmartScreen warning. The update signature authenticates manifest bytes for Markdown Rust and serves a separate purpose from Authenticode.

## Owner custody and production signing

Generate a dedicated P-256 key only after approving the identity and its recovery plan. Use a private storage location outside the checkout and release folders. Keep a protected backup under the same custody. The commands below are for the owner to run locally with OpenSSL and PowerShell. Use a new path for the key and enter its passphrase at the local prompt.
Git for Windows includes OpenSSL. If PowerShell does not find it, run `Set-Alias openssl 'C:\Program Files\Git\usr\bin\openssl.exe'` first.

```powershell
$privateKey = 'X:\OwnerVault\MarkdownRust-P256.pem'
$publicDer = Join-Path $PWD 'markdown-rust-public.der'
if (Test-Path -LiteralPath $privateKey) { throw 'Choose a new key file' }
openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256 -aes-256-cbc -out $privateKey
if ($LASTEXITCODE) { throw 'Key generation failed' }
openssl pkey -in $privateKey -pubout -outform DER -out $publicDer
if ($LASTEXITCODE) { throw 'Public key export failed' }
[Convert]::ToBase64String([IO.File]::ReadAllBytes($publicDer)) |
  Set-Content -Encoding ASCII .\markdown-rust-public-spki.txt
Get-FileHash -Algorithm SHA256 -LiteralPath $publicDer
```

Review the public SPKI and fingerprint. Approve the public key before embedding its Base64 value in `PUBLIC_KEY` in `src/updates.rs`. Commit that change, then make the [definitive build](#definitive-build). Retain the package hashes, source commit, public fingerprint and manifest bytes for approval. The first build with the key requires a manual installation.

After approving those files, the owner signs the exact manifest bytes. Use the fingerprint verified independently at key enrollment.

```powershell
$release = 'C:\Path\To\ApprovedRelease'
$version = '<approved version>'
$approvedFingerprint = '<approved lower-case SHA-256 of public SPKI DER>'
$manifest = Join-Path $release 'markdown-rust-update.json'
$signature = "$manifest.sig"
$derSignature = Join-Path $env:TEMP ("markdown-rust-signature-" + [guid]::NewGuid() + ".der")
openssl dgst -sha256 -sign $privateKey -out $derSignature $manifest
if ($LASTEXITCODE) { throw 'Signing failed' }
node tools/release-manifest.mjs convert-signature $derSignature $signature
if ($LASTEXITCODE) { throw 'Signature conversion failed' }
node tools/release-manifest.mjs verify $release $version .\markdown-rust-public-spki.txt $approvedFingerprint
if ($LASTEXITCODE) { throw 'Release verification failed' }
Remove-Item -LiteralPath $derSignature
Get-FileHash -Algorithm SHA256 -LiteralPath $manifest, $signature
```

Keep the private key and passphrase in owner custody. A signing handoff needs the public SPKI, its fingerprint and the detached signature. The release uses the stable tag and exact manifest asset names listed above. Recompute the final checksum file after adding the signature. On release day, verify what GitHub serves against the approved bytes. Rotation after key loss requires a manual installation with a new trusted public key unless clients already trust a replacement.

## Definitive build

Every step uses one commit. A change of source, notes or key after the approval starts again from step 1.

1. Commit the approved public key, the release notes and the documents. The checkout must be clean.
2. Build and package with the `release` profile, in a new folder:

   ```powershell
   .\tools\build-windows.ps1
   .\tools\package-windows.ps1 -App .\target\x86_64-pc-windows-msvc\release\markdown-rust.exe -MakeNsis 'C:\Tools\nsis-3.11\makensis.exe' -Output .\results\<new folder>
   ```

3. Run the checks on the packaged portable EXE (`MR_EXE`), and compare its hash with the EXE inside the ZIP.
4. The owner reviews `BUILD.txt`, `SHA256SUMS.txt`, the manifest and the notes, and installs that Setup once. The test of an earlier build does not count for this one.
5. The owner signs the approved manifest with the commands above, and the verification passes.
6. After an explicit approval to publish: annotated tag `vX.Y.Z` on the commit of `BUILD.txt`, push without force, and a draft release with the files of the approved folder.
7. Download the draft's files and compare them with the approved hashes. Then publish.
