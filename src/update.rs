//! Updates from GitHub Releases.
//!
//! Every merge into `main` makes GitHub build a Windows `.exe` and publish it
//! as a release (see `.github/workflows/release.yml`). This module asks
//! GitHub for the latest release, decides whether it is newer than the
//! running program, downloads it (checking size and SHA-256) and swaps the
//! running `.exe` for it.
//!
//! Everything here blocks, so the app runs it on a background thread
//! (see [`crate::updater`]).

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;

/// GitHub's "latest release" endpoint for this repository.
pub const LATEST_URL: &str =
    "https://api.github.com/repos/CanopiiDev/GUI-INTERFACE/releases/latest";

/// Where to ask for the latest release. Debug builds can point it at a
/// local test server with the `PECCHI_UPDATE_URL` environment variable.
pub fn latest_url() -> String {
    #[cfg(debug_assertions)]
    if let Ok(url) = std::env::var("PECCHI_UPDATE_URL") {
        return url;
    }
    LATEST_URL.to_string()
}

/// The release file for this platform. Only Windows builds are published.
pub const ASSET: &str = if cfg!(windows) {
    "pecchi-windows-x64.exe"
} else if cfg!(target_os = "macos") {
    "pecchi-macos"
} else {
    "pecchi-linux-x64"
};

/// The checksum file published next to [`ASSET`] (its SHA-256 in hex).
pub const SHA_ASSET: &str = if cfg!(windows) {
    "pecchi-windows-x64.exe.sha256"
} else if cfg!(target_os = "macos") {
    "pecchi-macos.sha256"
} else {
    "pecchi-linux-x64.sha256"
};

/// The largest download accepted (a release build is about 15 MB).
const MAX_DOWNLOAD: u64 = 200 * 1024 * 1024;

/// A newer release worth offering.
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    /// e.g. "0.1.58" (without the `v`).
    pub version: String,
    /// Where to download the `.exe`.
    pub exe_url: String,
    /// The `.exe` size in bytes, as GitHub reports it.
    pub exe_size: u64,
    /// Where to download the `.sha256` checksum file.
    pub sha_url: String,
}

/// How Pecchi introduces itself to GitHub (GitHub requires a User-Agent).
const USER_AGENT: &str = "Pecchi-updater";

/// The version GitHub's build stamped into this program, or `None` for a
/// local build (`cargo run`), which never looks for updates.
pub fn release_version() -> Option<&'static str> {
    option_env!("PECCHI_VERSION").filter(|v| parse_version(v).is_some())
}

/// The version to show in Settings → About.
pub fn display_version() -> &'static str {
    release_version().unwrap_or(env!("CARGO_PKG_VERSION"))
}

/// The "Pecchi was updated to …" message to show once after an update:
/// `previous` is the version that ran last time (from the app config),
/// `returning` whether this computer used Pecchi before (versions before
/// 0.1.7 didn't record `previous`), `running` the version running now.
pub fn updated_notice(previous: Option<&str>, returning: bool, running: &str) -> Option<String> {
    let updated = match previous {
        Some(previous) => previous != running,
        None => returning,
    };
    updated.then(|| format!("Pecchi was updated to {running}"))
}

/// Reads "1.2.3" or "v1.2.3".
pub fn parse_version(s: &str) -> Option<(u64, u64, u64)> {
    let s = s.strip_prefix('v').unwrap_or(s);
    let mut parts = s.split('.').map(|p| p.parse::<u64>().ok());
    let version = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(version)
}

/// The parts of GitHub's release JSON that Pecchi reads.
#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: String,
    #[serde(default)]
    assets: Vec<GitHubAsset>,
}

/// One file attached to a release.
#[derive(Deserialize)]
struct GitHubAsset {
    name: String,
    size: u64,
    browser_download_url: String,
}

/// The release in GitHub's JSON `json`, if it is newer than `current` and
/// has both the `.exe` and its checksum.
pub fn newer_release(json: &str, current: &str) -> Result<Option<Release>, String> {
    let release: GitHubRelease =
        serde_json::from_str(json).map_err(|e| format!("GitHub sent an odd answer: {e}"))?;
    let (Some(latest), Some(running)) = (parse_version(&release.tag_name), parse_version(current))
    else {
        return Ok(None);
    };
    if latest <= running {
        return Ok(None);
    }
    let find = |name: &str| release.assets.iter().find(|a| a.name == name);
    let (Some(exe), Some(sha)) = (find(ASSET), find(SHA_ASSET)) else {
        return Ok(None);
    };
    Ok(Some(Release {
        version: release.tag_name.trim_start_matches('v').to_string(),
        exe_url: exe.browser_download_url.clone(),
        exe_size: exe.size,
        sha_url: sha.browser_download_url.clone(),
    }))
}

/// An HTTP client with timeouts, so a dead connection can't hang forever.
/// It trusts the computer's own certificates (so antivirus HTTPS scanning
/// works) and follows proxy environment variables (`HTTPS_PROXY` and
/// friends; not the Windows proxy setting).
fn agent() -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder()
        .root_certs(ureq::tls::RootCerts::PlatformVerifier)
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_per_read(Some(Duration::from_secs(30)))
        .build()
        .new_agent()
}

/// Downloads `url` (at most `limit` bytes).
fn fetch(agent: &ureq::Agent, url: &str, limit: u64) -> Result<Vec<u8>, ureq::Error> {
    agent
        .get(url)
        .header("User-Agent", USER_AGENT)
        .call()?
        .body_mut()
        .with_config()
        .limit(limit)
        .read_to_vec()
}

/// Asks GitHub (at `url`) for the latest release and returns it if it is
/// newer than `current`. "No release yet" and rate limits count as "no
/// update", so being offline or early never shows an error.
pub fn check(url: &str, current: &str) -> Result<Option<Release>, String> {
    let json = match fetch(&agent(), url, 1024 * 1024) {
        Ok(json) => json,
        // 404: no release yet; 403/429: GitHub's hourly limit was reached.
        Err(ureq::Error::StatusCode(403 | 404 | 429)) => return Ok(None),
        Err(e) => return Err(format!("couldn't reach GitHub: {e}")),
    };
    newer_release(&String::from_utf8_lossy(&json), current)
}

/// The SHA-256 of `data` in lower-case hex.
fn sha256_hex(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Downloads `release` to `dest`, checking its size and SHA-256. On any
/// problem `dest` is not created.
pub fn download(release: &Release, dest: &Path) -> Result<(), String> {
    if release.exe_size == 0 || release.exe_size > MAX_DOWNLOAD {
        return Err(format!(
            "the update has an unexpected size ({} bytes)",
            release.exe_size
        ));
    }
    let agent = agent();
    // The checksum file holds the hex digest, maybe followed by a file name.
    let sha = fetch(&agent, &release.sha_url, 4096)
        .map_err(|e| format!("couldn't download the checksum: {e}"))?;
    let expected = String::from_utf8_lossy(&sha)
        .split_whitespace()
        .next()
        .filter(|h| h.len() == 64 && h.chars().all(|c| c.is_ascii_hexdigit()))
        .map(str::to_ascii_lowercase)
        .ok_or("the update's checksum file isn't valid")?;
    let exe = fetch(&agent, &release.exe_url, MAX_DOWNLOAD)
        .map_err(|e| format!("couldn't download the update: {e}"))?;
    if exe.len() as u64 != release.exe_size {
        return Err(format!(
            "the download has the wrong size ({} of {} bytes)",
            exe.len(),
            release.exe_size
        ));
    }
    if sha256_hex(&exe) != expected {
        return Err("the download doesn't match its checksum".into());
    }
    // Write next to `dest` first, so a full disk never leaves half a file
    // under the real name.
    let part = dest.with_extension("part");
    let written = std::fs::write(&part, &exe).and_then(|()| std::fs::rename(&part, dest));
    if let Err(e) = written {
        let _ = std::fs::remove_file(&part);
        return Err(format!("couldn't save the update: {e}"));
    }
    Ok(())
}

/// Swaps the running program for `new_exe` and returns the program's path
/// (unchanged, so the "start with my computer" entry stays valid).
pub fn install(new_exe: &Path) -> Result<PathBuf, String> {
    // Read the path first: on Linux it reads "(deleted)" after the swap.
    let exe = std::env::current_exe().map_err(|e| format!("couldn't find Pecchi itself: {e}"))?;
    install_with(&exe, new_exe, |new| self_replace::self_replace(new))?;
    Ok(exe)
}

/// [`install`] with the swap passed in (tests use a fake one). If the swap
/// fails after moving the program away, the new (already verified) version
/// is copied into its place, so Pecchi never disappears. The download is
/// removed either way.
fn install_with(
    exe: &Path,
    new_exe: &Path,
    replace: impl FnOnce(&Path) -> std::io::Result<()>,
) -> Result<(), String> {
    let result = replace(new_exe).map_err(|e| format!("couldn't replace Pecchi: {e}"));
    if result.is_err() && !exe.exists() {
        let _ = std::fs::copy(new_exe, exe);
    }
    let _ = std::fs::remove_file(new_exe);
    result
}

/// Starts the (new) program at `exe`; the caller then closes this one.
pub fn restart(exe: &Path) -> Result<(), String> {
    std::process::Command::new(exe)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Pecchi was updated, but couldn't restart: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// GitHub's JSON for a release `tag` with the given asset names.
    fn release_json(tag: &str, assets: &[&str]) -> String {
        let assets: Vec<String> = assets
            .iter()
            .map(|name| {
                format!(
                    r#"{{"name":"{name}","size":5,"browser_download_url":"https://example.com/{name}"}}"#
                )
            })
            .collect();
        format!(r#"{{"tag_name":"{tag}","assets":[{}]}}"#, assets.join(","))
    }

    fn both_assets() -> Vec<&'static str> {
        vec![ASSET, SHA_ASSET]
    }

    /// A tiny HTTP server on localhost answering `routes` (path → status,
    /// body) for as many requests as come in. Returns its base URL.
    fn stub_server(routes: HashMap<&'static str, (u16, Vec<u8>)>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { break };
                let mut request = Vec::new();
                let mut buf = [0u8; 1024];
                while !request.windows(4).any(|w| w == b"\r\n\r\n") {
                    let n = stream.read(&mut buf).unwrap_or(0);
                    if n == 0 {
                        break;
                    }
                    request.extend_from_slice(&buf[..n]);
                }
                let line = String::from_utf8_lossy(&request);
                let path = line.split_whitespace().nth(1).unwrap_or("/").to_string();
                let (status, body) = routes
                    .get(path.as_str())
                    .cloned()
                    .unwrap_or((404, b"not found".to_vec()));
                let head = format!(
                    "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(&body);
            }
        });
        base
    }

    fn sha_hex(data: &[u8]) -> String {
        sha256_hex(data)
    }

    /// A release served by `base`, with `/exe` and `/sha` paths.
    fn served_release(base: &str, size: u64) -> Release {
        Release {
            version: "0.1.9".into(),
            exe_url: format!("{base}/exe"),
            exe_size: size,
            sha_url: format!("{base}/sha"),
        }
    }

    #[test]
    fn agent_trusts_the_system_certificates() {
        // Antivirus programs that scan HTTPS add their own certificate to
        // Windows; the bundled list wouldn't know it and every check would
        // fail silently.
        assert!(matches!(
            agent().config().tls_config().root_certs(),
            ureq::tls::RootCerts::PlatformVerifier
        ));
    }

    #[test]
    fn failed_install_restores_the_program() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("pecchi.exe");
        let new_exe = dir.path().join("pecchi-update.exe");
        std::fs::write(&exe, b"old").unwrap();
        std::fs::write(&new_exe, b"new").unwrap();
        // The swap moved the program away, then failed.
        let err = install_with(&exe, &new_exe, |_| {
            std::fs::remove_file(&exe)?;
            Err(std::io::Error::other("blocked by antivirus"))
        })
        .unwrap_err();
        assert!(err.contains("blocked by antivirus"), "{err}");
        assert_eq!(std::fs::read(&exe).unwrap(), b"new");
        assert!(!new_exe.exists(), "the download is cleaned up");
    }

    #[test]
    fn failed_install_keeps_a_program_still_in_place() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("pecchi.exe");
        let new_exe = dir.path().join("pecchi-update.exe");
        std::fs::write(&exe, b"old").unwrap();
        std::fs::write(&new_exe, b"new").unwrap();
        let err = install_with(&exe, &new_exe, |_| {
            Err(std::io::Error::other("access denied"))
        });
        assert!(err.is_err());
        assert_eq!(std::fs::read(&exe).unwrap(), b"old");
        assert!(!new_exe.exists());
    }

    #[test]
    fn sha256_hex_known_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn updated_notice_once_after_an_update() {
        let msg = Some("Pecchi was updated to 0.1.7".to_string());
        assert_eq!(updated_notice(Some("0.1.6"), true, "0.1.7"), msg);
        // Versions before 0.1.7 didn't record themselves.
        assert_eq!(updated_notice(None, true, "0.1.7"), msg);
        // Same version again, or a brand-new user: nothing to say.
        assert_eq!(updated_notice(Some("0.1.7"), true, "0.1.7"), None);
        assert_eq!(updated_notice(None, false, "0.1.7"), None);
    }

    #[test]
    fn parse_version_accepts_v_prefix_and_rejects_junk() {
        assert_eq!(parse_version("v0.1.58"), Some((0, 1, 58)));
        assert_eq!(parse_version("1.2.3"), Some((1, 2, 3)));
        assert_eq!(parse_version("1.2"), None);
        assert_eq!(parse_version("1.2.x"), None);
        assert_eq!(parse_version("1.2.3.4"), None);
        assert_eq!(parse_version(""), None);
    }

    #[test]
    fn newer_release_offers_newer_version() {
        let json = release_json("v0.1.10", &both_assets());
        let release = newer_release(&json, "0.1.9").unwrap().unwrap();
        assert_eq!(release.version, "0.1.10");
        assert_eq!(release.exe_url, format!("https://example.com/{ASSET}"));
        assert_eq!(release.exe_size, 5);
        assert_eq!(release.sha_url, format!("https://example.com/{SHA_ASSET}"));
    }

    #[test]
    fn newer_release_ignores_same_or_older() {
        let same = release_json("v0.1.9", &both_assets());
        let older = release_json("v0.1.8", &both_assets());
        assert_eq!(newer_release(&same, "0.1.9"), Ok(None));
        assert_eq!(newer_release(&older, "0.1.9"), Ok(None));
        // A tag that isn't a version is never offered.
        let odd = release_json("nightly", &both_assets());
        assert_eq!(newer_release(&odd, "0.1.9"), Ok(None));
    }

    #[test]
    fn newer_release_needs_both_assets() {
        let no_sha = release_json("v0.2.0", &[ASSET]);
        let no_exe = release_json("v0.2.0", &[SHA_ASSET]);
        assert_eq!(newer_release(&no_sha, "0.1.9"), Ok(None));
        assert_eq!(newer_release(&no_exe, "0.1.9"), Ok(None));
        assert!(newer_release("not json", "0.1.9").is_err());
    }

    #[test]
    fn check_reads_latest_release() {
        let json = release_json("v0.2.0", &both_assets());
        let base = stub_server(HashMap::from([("/latest", (200, json.into_bytes()))]));
        let release = check(&format!("{base}/latest"), "0.1.9").unwrap();
        assert_eq!(release.map(|r| r.version), Some("0.2.0".to_string()));
    }

    #[test]
    fn check_treats_404_as_no_update() {
        let base = stub_server(HashMap::from([("/limited", (403, b"rate".to_vec()))]));
        assert_eq!(check(&format!("{base}/latest"), "0.1.9"), Ok(None));
        assert_eq!(check(&format!("{base}/limited"), "0.1.9"), Ok(None));
    }

    #[test]
    fn download_verifies_size_and_checksum() {
        let exe = b"MZ new pecchi".to_vec();
        let sha = format!("{}  {ASSET}\n", sha_hex(&exe));
        let base = stub_server(HashMap::from([
            ("/exe", (200, exe.clone())),
            ("/sha", (200, sha.into_bytes())),
        ]));
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("new.exe");
        download(&served_release(&base, exe.len() as u64), &dest).unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), exe);
    }

    #[test]
    fn download_rejects_bad_checksum() {
        let exe = b"MZ tampered".to_vec();
        let base = stub_server(HashMap::from([
            ("/exe", (200, exe.clone())),
            ("/sha", (200, sha_hex(b"something else").into_bytes())),
        ]));
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("new.exe");
        let err = download(&served_release(&base, exe.len() as u64), &dest).unwrap_err();
        assert!(err.contains("checksum"), "{err}");
        assert!(!dest.exists());
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn download_rejects_wrong_size() {
        let exe = b"MZ short".to_vec();
        let base = stub_server(HashMap::from([
            ("/exe", (200, exe.clone())),
            ("/sha", (200, sha_hex(&exe).into_bytes())),
        ]));
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("new.exe");
        let err = download(&served_release(&base, 999), &dest).unwrap_err();
        assert!(err.contains("size"), "{err}");
        assert!(!dest.exists());
    }
}
