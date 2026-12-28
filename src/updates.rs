//! Finding, checking and downloading a new version, with the rules of Markdown Core 1.3.0 and nothing
//! of its channel: another product, repository, file names and key. `update_panel.rs` shows it.
//!
//! A release is a GitHub release with a manifest, its signature (ECDSA P-256 over SHA-256, 64 bytes)
//! and the files the manifest names. Nothing is believed before the signature is checked, and a file
//! is checked again when it is used. See docs/UPDATES.md.
use crate::net;
use base64::{Engine, prelude::BASE64_STANDARD};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use windows::Win32::Security::Cryptography::*;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const PRODUCT: &str = "com.markdownrust.app";
const REPOSITORY: &str = "rsehenth/MarkdownRust";
const MANIFEST: &str = "markdown-rust-update.json";
const SIGNATURE: &str = "markdown-rust-update.json.sig";
/// The owner-approved release key, as base64 SPKI. Keep it unset until enrollment.
const PUBLIC_KEY: Option<&str> = Some("MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEvegNJ+hueLZAor27mtBUCkUb7Ad1SjDqcH3Zroalursfkuu/BTaCPOCAUxpsXK2h2lvaxgBGBc6YA13wYYnVrA==");

const MANIFEST_LIMIT: u64 = 96 * 1024;
const ARTIFACT_LIMIT: u64 = 512 * 1024 * 1024;
const PAGES: usize = 5;
const PAGE: usize = 30;
const ASK: Duration = Duration::from_secs(15);
const TRANSFER: Duration = Duration::from_secs(10 * 60);
const EXPIRY: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// A server on this computer, which only tests use.
const LOCAL: &str = "http://127.0.0.1:";

/// Where releases are and who signs them.
#[derive(Clone, Deserialize)]
pub struct Channel {
    /// The list of releases of the GitHub API.
    api: String,
    /// What the address of every file starts with.
    assets: String,
    /// The only place a file may be redirected to.
    redirect: String,
    key: String,
    /// Seconds before the first automatic check.
    pub wait: u64,
}

impl Channel {
    pub fn production() -> Option<Self> {
        PUBLIC_KEY.map(|key| Self {
            api: format!("https://api.github.com/repos/{REPOSITORY}/releases"),
            assets: format!("https://github.com/{REPOSITORY}/releases/download/"),
            redirect: "https://release-assets.githubusercontent.com/github-production-release-asset/".into(),
            key: key.into(),
            wait: 60,
        })
    }

    /// The channel of a test, with its own key. Only a server on this computer is accepted.
    pub fn test(file: &Path) -> Option<Self> {
        let channel: Self = serde_json::from_slice(&fs::read(file).ok()?).ok()?;
        let places = [&channel.api, &channel.assets, &channel.redirect];
        places.iter().all(|place| place.starts_with(LOCAL)).then_some(channel)
    }

    pub fn is_test(&self) -> bool {
        self.api.starts_with(LOCAL)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    #[serde(rename = "nsis")]
    Installed,
    #[serde(rename = "portable")]
    Portable,
}

impl Kind {
    /// The name of this kind in the texts of 1.3.0.
    pub fn code(self) -> &'static str {
        match self {
            Kind::Installed => "nsis",
            Kind::Portable => "portable",
        }
    }
}

/// The installer leaves this file beside the program, with a new text at each installation.
const MARKER: &str = "markdown-rust-installed";

/// What tells one installation from another; a copy without an installer has none.
pub fn install_id() -> Option<String> {
    let marker = std::env::current_exe().ok()?.with_file_name(MARKER);
    let id = fs::read_to_string(marker).ok()?;
    Some(id.trim().chars().take(64).collect())
}

/// Also the `errors` of 1.3.0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Network,
    RateLimit,
    Release,
    Signature,
    Incompatible,
    Integrity,
    Storage,
    Install,
}

impl Failure {
    pub fn code(self) -> &'static str {
        match self {
            Failure::Network => "network",
            Failure::RateLimit => "rate-limit",
            Failure::Release => "release",
            Failure::Signature => "signature",
            Failure::Incompatible => "incompatible",
            Failure::Integrity => "integrity",
            Failure::Storage => "storage",
            Failure::Install => "install",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Artifact {
    platform: String,
    arch: String,
    kind: Kind,
    name: String,
    size: u64,
    sha256: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    schema: u32,
    product: String,
    repository: String,
    channel: String,
    version: String,
    tag: String,
    notes: String,
    artifacts: Vec<Artifact>,
}

/// A signed release for this computer.
#[derive(Clone, Debug)]
pub struct Offer {
    pub version: String,
    pub notes: String,
    pub artifact: Artifact,
    url: String,
}

pub enum Found {
    Current,
    NoRelease,
    Offer(Offer),
}

/// The three numbers of a stable version; anything else is none.
fn numbers(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.split('.').map(|part| {
        let plain = (1..=9).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_digit());
        (plain && (part == "0" || !part.starts_with('0'))).then(|| part.parse().ok())?
    });
    let found = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(found)
}

pub fn is_newer(version: &str, than: &str) -> bool {
    matches!((numbers(version), numbers(than)), (Some(new), Some(old)) if new > old)
}

fn artifact_name(version: &str, kind: Kind) -> String {
    let end = match kind {
        Kind::Installed => "setup",
        Kind::Portable => "portable",
    };
    format!("markdown-rust-win-x64-{version}-{end}.exe")
}

/// X and Y of a P-256 key in the only form accepted.
fn point(key: &str) -> Option<[u8; 64]> {
    const START: [u8; 27] = [
        0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a, 0x86,
        0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00, 0x04,
    ];
    let der = BASE64_STANDARD.decode(key).ok()?;
    der.strip_prefix(&START)?.try_into().ok()
}

/// Asks the cryptography of Windows.
fn is_signed(data: &[u8], signature: &[u8], key: &str) -> bool {
    let Some(point) = point(key).filter(|_| signature.len() == 64) else {
        return false;
    };
    let mut blob = [BCRYPT_ECDSA_PUBLIC_P256_MAGIC.to_le_bytes(), 32u32.to_le_bytes()].concat();
    blob.extend(point);
    let mut handle = BCRYPT_KEY_HANDLE::default();
    unsafe {
        let algorithm = BCRYPT_ECDSA_P256_ALG_HANDLE;
        if BCryptImportKeyPair(algorithm, None, BCRYPT_ECCPUBLIC_BLOB, &mut handle, &blob, 0).is_err() {
            return false;
        }
        let good = BCryptVerifySignature(handle, None, &Sha256::digest(data), signature, BCRYPT_FLAGS(0)).is_ok();
        let _ = BCryptDestroyKey(handle);
        good
    }
}

/// The manifest of `version`, when it is signed and says exactly what it should.
fn read_manifest(bytes: &[u8], signature: &[u8], key: &str, version: &str) -> Option<Manifest> {
    if bytes.len() as u64 > MANIFEST_LIMIT || !is_signed(bytes, signature, key) {
        return None;
    }
    let manifest: Manifest = serde_json::from_slice(bytes).ok()?;
    let mut names = std::collections::HashSet::new();
    let good = manifest.schema == 1
        && manifest.product == PRODUCT
        && manifest.repository == REPOSITORY
        && manifest.channel == "stable"
        && numbers(version).is_some()
        && manifest.version == version
        && manifest.tag == format!("v{version}")
        && manifest.notes.len() <= 12_000
        && !manifest.artifacts.is_empty()
        && manifest.artifacts.iter().all(|artifact| {
            artifact.platform == "win32"
                && artifact.arch == "x64"
                && artifact.name == artifact_name(version, artifact.kind)
                && names.insert(&artifact.name)
                && (1..=ARTIFACT_LIMIT).contains(&artifact.size)
                && artifact.sha256.len() == 64
                && artifact.sha256.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        });
    // One way to write it: no repeated names, spaces or other hidden differences.
    (good && serde_json::to_vec(&manifest).ok()? == bytes).then_some(manifest)
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    state: String,
    size: u64,
    browser_download_url: String,
}

/// The highest stable version. Two releases with the same one are an error.
fn latest(releases: Vec<Release>) -> Result<Option<(String, Release)>, Failure> {
    let mut best: Option<(String, Release)> = None;
    let mut seen = std::collections::HashSet::new();
    for release in releases {
        let version = release.tag_name.strip_prefix('v').unwrap_or_default().to_owned();
        if release.draft || release.prerelease || numbers(&version).is_none() {
            continue;
        }
        if !seen.insert(version.clone()) {
            return Err(Failure::Release);
        }
        if best.as_ref().is_none_or(|(old, _)| is_newer(&version, old)) {
            best = Some((version, release));
        }
    }
    Ok(best)
}

impl Channel {
    fn ask(&self, url: &str, headers: &str, limit: u64, cancel: &AtomicBool) -> Result<(net::Answer, Vec<u8>), Failure> {
        let mut data = Vec::new();
        let answer = net::get(url, false, headers, ASK, &mut |part| {
            data.extend(part);
            data.len() as u64 <= limit && !cancel.load(Ordering::Relaxed)
        });
        match answer {
            Some(answer) => Ok((answer, data)),
            None if data.len() as u64 > limit => Err(Failure::Release),
            None => Err(Failure::Network),
        }
    }

    fn releases(&self, cancel: &AtomicBool) -> Result<Vec<Release>, Failure> {
        let headers = "Accept: application/vnd.github+json\r\nX-GitHub-Api-Version: 2022-11-28";
        let mut all = Vec::new();
        for page in 1..=PAGES {
            let url = format!("{}?per_page={PAGE}&page={page}", self.api);
            let (answer, body) = self.ask(&url, headers, 4 * 1024 * 1024, cancel)?;
            good(answer.status)?;
            let rows: Vec<Release> = serde_json::from_slice(&body).map_err(|_| Failure::Release)?;
            let last = rows.len() < PAGE;
            all.extend(rows);
            if last {
                return Ok(all);
            }
        }
        Err(Failure::Release)
    }

    /// Gives a file of a release to `take`, following the one redirection GitHub makes.
    fn file(&self, url: &str, longest: Duration, take: &mut dyn FnMut(&[u8]) -> bool) -> Result<(), Failure> {
        if !url.starts_with(&self.assets) {
            return Err(Failure::Release);
        }
        let headers = "Accept: application/octet-stream";
        let mut answer = net::get(url, false, headers, longest, take).ok_or(Failure::Network)?;
        if answer.status == 302 {
            let to = answer.location.filter(|to| to.starts_with(&self.redirect) && !to.contains('#'));
            answer = net::get(&to.ok_or(Failure::Release)?, false, headers, longest, take).ok_or(Failure::Network)?;
        }
        good(answer.status)
    }

    fn small_file(&self, asset: &Asset, cancel: &AtomicBool) -> Result<Vec<u8>, Failure> {
        let mut data = Vec::new();
        self.file(&asset.browser_download_url, ASK, &mut |part| {
            data.extend(part);
            data.len() as u64 <= asset.size && !cancel.load(Ordering::Relaxed)
        })?;
        Ok(data)
    }

    /// Looks for a newer version. Blocks: call it outside the interface thread.
    pub fn check(&self, installed: &str, kind: Kind, cancel: &AtomicBool) -> Result<Found, Failure> {
        let Some((version, release)) = latest(self.releases(cancel)?)? else {
            return Ok(Found::NoRelease);
        };
        if !is_newer(&version, installed) {
            return Ok(Found::Current);
        }
        let find = |name: &str, limit: u64| {
            let url = format!("{}{}/{name}", self.assets, release.tag_name);
            let mut rows = release.assets.iter().filter(|asset| asset.name == name);
            let only = rows.next().filter(|_| rows.next().is_none());
            only.filter(|asset| asset.state == "uploaded" && asset.browser_download_url == url)
                .filter(|asset| (1..=limit).contains(&asset.size))
                .ok_or(Failure::Release)
        };
        let manifest = self.small_file(find(MANIFEST, MANIFEST_LIMIT)?, cancel)?;
        let signature = self.small_file(find(SIGNATURE, 64)?, cancel)?;
        let signed = read_manifest(&manifest, &signature, &self.key, &version).ok_or(Failure::Signature)?;
        let artifact = signed.artifacts.into_iter().find(|artifact| artifact.kind == kind);
        let artifact = artifact.ok_or(Failure::Incompatible)?;
        let asset = find(&artifact.name, ARTIFACT_LIMIT)?;
        if asset.size != artifact.size {
            return Err(Failure::Integrity);
        }
        let url = asset.browser_download_url.clone();
        Ok(Found::Offer(Offer { version, notes: signed.notes, artifact, url }))
    }

    /// Brings the file of the offer to a new folder inside `root` and checks it. What is incomplete or
    /// different is removed. Blocks: call it outside the interface thread.
    pub fn download(&self, offer: &Offer, root: &Path, percent: &AtomicU32, cancel: &AtomicBool) -> Result<PathBuf, Failure> {
        prune(root, EXPIRY);
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
        let folder = root.join(format!("pending-{now}-{}", std::process::id()));
        fs::create_dir_all(&folder).map_err(|_| Failure::Storage)?;
        let path = folder.join(&offer.artifact.name);
        let result = self.transfer(offer, &path, percent, cancel).and_then(|()| verify(&path, &offer.artifact));
        match result {
            Ok(_) => Ok(path),
            Err(failure) => {
                discard(&path);
                Err(failure)
            }
        }
    }

    fn transfer(&self, offer: &Offer, path: &Path, percent: &AtomicU32, cancel: &AtomicBool) -> Result<(), Failure> {
        let mut file = File::create_new(path).map_err(|_| Failure::Storage)?;
        let (mut done, mut stop) = (0u64, None);
        let sent = self.file(&offer.url, TRANSFER, &mut |part| {
            done += part.len() as u64;
            if done > offer.artifact.size {
                stop = Some(Failure::Integrity);
            } else if file.write_all(part).is_err() {
                stop = Some(Failure::Storage);
            }
            percent.store((done * 100 / offer.artifact.size) as u32, Ordering::Relaxed);
            stop.is_none() && !cancel.load(Ordering::Relaxed)
        });
        if let Some(failure) = stop {
            return Err(failure);
        }
        sent?;
        file.sync_all().map_err(|_| Failure::Storage)
    }
}

fn good(status: u32) -> Result<(), Failure> {
    match status {
        200 => Ok(()),
        403 | 429 => Err(Failure::RateLimit),
        500.. => Err(Failure::Network),
        _ => Err(Failure::Release),
    }
}

/// Reads the whole file again. While the result is kept, no program can change or replace the file.
pub fn verify(path: &Path, artifact: &Artifact) -> Result<File, Failure> {
    const SHARE_READ: u32 = 1;
    let plain = fs::symlink_metadata(path).is_ok_and(|data| data.is_file() && data.len() == artifact.size);
    let file = fs::OpenOptions::new().read(true).share_mode(SHARE_READ).open(path);
    let mut file = file.ok().filter(|_| plain).ok_or(Failure::Integrity)?;
    let (mut hash, mut part, mut size) = (Sha256::new(), vec![0; 256 * 1024], 0);
    loop {
        let read = file.read(&mut part).map_err(|_| Failure::Integrity)?;
        if read == 0 {
            break;
        }
        size += read as u64;
        hash.update(&part[..read]);
    }
    let same = size == artifact.size && format!("{:x}", hash.finalize()) == artifact.sha256;
    same.then_some(file).ok_or(Failure::Integrity)
}

/// Removes a download and its folder.
pub fn discard(path: &Path) {
    let _ = fs::remove_file(path);
    let _ = path.parent().map(fs::remove_dir);
}

/// Forgets downloads older than `age`, touching only files this program names.
pub fn prune(root: &Path, age: Duration) {
    for folder in fs::read_dir(root).into_iter().flatten().flatten() {
        let old = folder.metadata().and_then(|data| data.modified()).ok();
        let old = old.and_then(|time| time.elapsed().ok()).is_some_and(|passed| passed >= age);
        if !old || !folder.file_name().to_string_lossy().starts_with("pending-") {
            continue;
        }
        for file in fs::read_dir(folder.path()).into_iter().flatten().flatten() {
            if file.file_name().to_string_lossy().starts_with("markdown-rust-win-") {
                discard(&file.path());
            }
        }
    }
}

/// Starts the installer, which goes on after this program ends.
pub fn launch(installer: &Path) -> Result<(), Failure> {
    let started = std::process::Command::new(installer).arg("--updated").spawn();
    started.map(|_| ()).map_err(|_| Failure::Install)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Made with Node for this test; the private half was never written down.
    const KEY: &str = include_str!("../fixtures/updates/key.txt");
    const GOOD: &[u8] = include_bytes!("../fixtures/updates/manifest.json");
    const PROOF: &[u8] = include_bytes!("../fixtures/updates/manifest.sig");
    /// Signed by the same key: `[what is wrong, manifest, signature in base64]`.
    const WRONG: &str = include_str!("../fixtures/updates/wrong.json");

    #[test]
    fn only_stable_versions_are_compared_and_as_numbers() {
        assert!(is_newer("0.10.0", "0.9.9") && is_newer("1.0.0", "0.99.99"));
        assert!(!is_newer("0.5.1", "0.5.1") && !is_newer("0.5.0", "0.5.1"));
        for bad in ["1.0", "1.0.0-beta", "01.0.0", "1.0.0.0", "+1.0.0", "", "1..0", "1.0.9999999999"] {
            assert_eq!(numbers(bad), None, "{bad}");
        }
        assert!(numbers(VERSION).is_some());
    }

    #[test]
    fn a_signed_manifest_is_accepted_and_every_change_is_refused() {
        let key = KEY.trim();
        let manifest = read_manifest(GOOD, PROOF, key, "9.1.0").expect("the good one");
        assert_eq!(manifest.artifacts.len(), 2);
        assert!(read_manifest(GOOD, PROOF, key, "9.2.0").is_none(), "another release");
        for at in 0..GOOD.len() {
            let mut changed = GOOD.to_vec();
            changed[at] ^= 1;
            assert!(!is_signed(&changed, PROOF, key), "byte {at}");
        }
        for at in 0..PROOF.len() {
            let mut changed = PROOF.to_vec();
            changed[at] ^= 1;
            assert!(!is_signed(GOOD, &changed, key), "signature byte {at}");
        }
        assert!(!is_signed(GOOD, &PROOF[..63], key) && !is_signed(GOOD, &[0; 64], key));
        // The public key of Markdown Core: what it signs is not for this program.
        let other = "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEH6V4Bc2ysltRv6h0Aqpd6C29U3LrwYrv0qhpM9vhu24yPlbQPRxcb7GStXYIlQ8O42SMxGiaaFclQ0yC60obbg==";
        assert!(point(other).is_some() && !is_signed(GOOD, PROOF, other));
        assert!(!is_signed(GOOD, PROOF, "") && !is_signed(GOOD, PROOF, &key[4..]));
    }

    #[test]
    fn a_signature_does_not_excuse_wrong_contents() {
        let rows: Vec<(String, String, String)> = serde_json::from_str(WRONG).unwrap();
        assert!(rows.len() >= 10);
        for (what, manifest, signature) in rows {
            let signature = BASE64_STANDARD.decode(signature).unwrap();
            assert!(is_signed(manifest.as_bytes(), &signature, KEY.trim()), "{what} is signed");
            assert!(read_manifest(manifest.as_bytes(), &signature, KEY.trim(), "9.1.0").is_none(), "{what}");
        }
    }

    #[test]
    fn the_highest_stable_release_is_chosen() {
        let release = |tag: &str, draft, prerelease| Release { tag_name: tag.into(), draft, prerelease, assets: vec![] };
        let list = vec![
            release("v0.9.0", false, false),
            release("v0.10.0", false, false),
            release("v2.0.0", true, false),
            release("v3.0.0", false, true),
            release("nightly", false, false),
        ];
        assert_eq!(latest(list).ok().flatten().unwrap().0, "0.10.0");
        assert!(latest(vec![release("v4.0.0-rc.1", false, false)]).ok().unwrap().is_none());
        let twice = vec![release("v1.0.0", false, false), release("v1.0.0", false, false)];
        assert!(latest(twice).is_err());
    }

    #[test]
    fn a_checked_file_cannot_change_until_it_is_used() {
        let path = std::env::temp_dir().join(format!("mr-update-{}", std::process::id()));
        fs::write(&path, b"abc").unwrap();
        let artifact = Artifact {
            platform: "win32".into(),
            arch: "x64".into(),
            kind: Kind::Portable,
            name: String::new(),
            size: 3,
            sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into(),
        };
        let held = verify(&path, &artifact).unwrap();
        assert!(fs::write(&path, b"abd").is_err() && fs::remove_file(&path).is_err());
        drop(held);
        fs::write(&path, b"abd").unwrap();
        assert_eq!(verify(&path, &artifact).err(), Some(Failure::Integrity));
        fs::write(&path, b"abcd").unwrap();
        assert_eq!(verify(&path, &artifact).err(), Some(Failure::Integrity));
        fs::remove_file(&path).unwrap();
        assert_eq!(verify(&path, &artifact).err(), Some(Failure::Integrity));
    }

    #[test]
    fn the_production_channel_requires_a_public_key() {
        match PUBLIC_KEY {
            None => assert!(Channel::production().is_none()),
            Some(key) => {
                assert!(point(key).is_some(), "expected a P-256 public key in SPKI format");
                let channel = Channel::production().unwrap();
                assert_eq!(channel.key, key);
                assert!(!channel.is_test());
                assert_eq!(channel.api, "https://api.github.com/repos/rsehenth/MarkdownRust/releases");
                assert_eq!(channel.assets, "https://github.com/rsehenth/MarkdownRust/releases/download/");
            }
        }
    }

    #[test]
    fn a_test_channel_stays_on_this_computer() {
        let path = std::env::temp_dir().join(format!("mr-channel-{}", std::process::id()));
        for (place, good) in [("http://127.0.0.1:9/", true), ("https://e.com/", false), ("http://127.0.0.1.e.com/", false)] {
            let text = format!(r#"{{"api":"{place}","assets":"{place}","redirect":"{place}","key":"","wait":1}}"#);
            fs::write(&path, text).unwrap();
            assert_eq!(Channel::test(&path).is_some_and(|channel| channel.is_test()), good, "{place}");
        }
        fs::remove_file(path).unwrap();
    }
}
