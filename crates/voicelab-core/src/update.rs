//! Update check: is there a newer release on GitHub, and where is its Windows installer?
//!
//! The installer is a Tauri NSIS setup that finds the existing installation by itself, replaces
//! it in place and keeps the user's data (voices, settings and models live in the data folder,
//! not in the install folder). Run with `/P /UPDATE /R` it shows only a progress bar and
//! starts VoiceLab again at the end.
//!
//! Nothing from the network is trusted blindly: the installer must be the asset the release
//! naming scheme dictates, served from this repository's download URL, and its SHA-256 (published
//! by GitHub with every asset) must match when available.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const REPO: &str = "AnonymoDGH/voicelab";

fn api_url() -> String {
    format!("https://api.github.com/repos/{REPO}/releases/latest")
}

fn download_url(version: &str, name: &str) -> String {
    format!("https://github.com/{REPO}/releases/download/v{version}/{name}")
}

pub fn installer_name(version: &str) -> String {
    format!("VoiceLab_{version}_x64-setup.exe")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UpdateInfo {
    pub version: String,
    /// The release page, for the changelog.
    pub page_url: String,
    pub installer_name: String,
    pub installer_url: String,
    pub size: u64,
    /// Hex SHA-256 of the installer, when GitHub reports it.
    pub sha256: Option<String>,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    size: u64,
    #[serde(default)]
    digest: Option<String>,
}

/// `"v0.2.1"` or `"0.2.1"` -> (0, 2, 1). Anything else (pre-releases, junk) is `None`.
pub fn parse_version(v: &str) -> Option<(u64, u64, u64)> {
    let mut parts = v.trim().trim_start_matches('v').split('.');
    let mut next = || parts.next()?.parse::<u64>().ok();
    let version = (next()?, next()?, next()?);
    parts.next().is_none().then_some(version)
}

pub fn is_newer(candidate: &str, current: &str) -> bool {
    matches!((parse_version(candidate), parse_version(current)), (Some(c), Some(cur)) if c > cur)
}

/// The update described by a `releases/latest` response, if it is newer than `current` and
/// carries the installer under the expected name and URL.
pub fn parse_release(json: &str, current: &str) -> Option<UpdateInfo> {
    let release: Release = serde_json::from_str(json).ok()?;
    if release.draft || release.prerelease || !is_newer(&release.tag_name, current) {
        return None;
    }
    let (major, minor, patch) = parse_version(&release.tag_name)?;
    let version = format!("{major}.{minor}.{patch}");
    let name = installer_name(&version);
    let asset = release.assets.iter().find(|a| a.name == name)?;
    if asset.browser_download_url != download_url(&version, &name) {
        return None;
    }
    let sha256 = asset
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
        .filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(str::to_ascii_lowercase);
    Some(UpdateInfo {
        page_url: format!("https://github.com/{REPO}/releases/tag/v{version}"),
        installer_url: asset.browser_download_url.clone(),
        installer_name: name,
        size: asset.size,
        sha256,
        version,
    })
}

/// HTTP client that trusts the OS certificate store (corporate proxies, antivirus inspection).
fn agent(timeout: Option<Duration>) -> ureq::Agent {
    use ureq::tls::{RootCerts, TlsConfig};
    ureq::Agent::config_builder()
        .tls_config(TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).build())
        .timeout_global(timeout)
        .build()
        .into()
}

/// Asks GitHub for the latest release. `Ok(None)`: already up to date. `Err`: no network, or
/// GitHub did not answer in time; callers treat it as "nothing to report".
pub fn check(current: &str) -> Result<Option<UpdateInfo>> {
    let text = agent(Some(Duration::from_secs(8)))
        .get(&api_url())
        .header("Accept", "application/vnd.github+json")
        .call()
        .context("no se pudo consultar las versiones")?
        .body_mut()
        .read_to_string()?;
    Ok(parse_release(&text, current))
}

/// Downloads the installer into `dir`, checking size and SHA-256. `progress(done, total)`.
pub fn download_installer(info: &UpdateInfo, dir: &Path, mut progress: impl FnMut(u64, u64)) -> Result<PathBuf> {
    // The name goes into a path: it must be exactly the file name we expect.
    if info.installer_name != installer_name(&info.version)
        || info.installer_url != download_url(&info.version, &info.installer_name)
    {
        bail!("instalador no reconocido");
    }
    fs::create_dir_all(dir)?;
    let dst = dir.join(&info.installer_name);
    let part = dir.join(format!("{}.part", info.installer_name));
    let mut resp = agent(None).get(&info.installer_url).call().context("descargando la actualización")?;
    let mut reader = resp.body_mut().with_config().limit(info.size + 1).reader();
    let mut out = File::create(&part)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut got = 0u64;
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n])?;
        hasher.update(&buf[..n]);
        got += n as u64;
        progress(got, info.size);
    }
    out.flush()?;
    drop(out);
    let digest: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if got != info.size || info.sha256.as_ref().is_some_and(|expected| *expected != digest) {
        let _ = fs::remove_file(&part);
        bail!("la descarga está corrupta (tamaño o SHA-256 no coinciden); inténtalo de nuevo");
    }
    fs::rename(&part, &dst)?;
    Ok(dst)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HASH: &str = "3a7bd3e2360a3d29eea436fcfb7e44c735d117c42d1c1835420b6b9942dd4f1b";

    fn release(tag: &str, extra: &str, asset_name: &str, url: &str) -> String {
        format!(
            r#"{{"tag_name":"{tag}",{extra}"assets":[
                {{"name":"voicelab-cli-windows-x64.zip","browser_download_url":"https://example.com/x.zip","size":5}},
                {{"name":"{asset_name}","browser_download_url":"{url}","size":9437184,"digest":"sha256:{HASH}"}}]}}"#
        )
    }

    fn good(tag: &str) -> String {
        let v = tag.trim_start_matches('v');
        release(tag, "", &installer_name(v), &download_url(v, &installer_name(v)))
    }

    #[test]
    fn versions_compare_numerically() {
        assert!(is_newer("v0.2.1", "0.2.0"));
        assert!(is_newer("0.10.0", "0.9.9"));
        assert!(is_newer("1.0.0", "0.99.99"));
        assert!(!is_newer("0.2.0", "0.2.0"));
        assert!(!is_newer("0.1.9", "0.2.0"));
    }

    #[test]
    fn junk_and_prereleases_never_count_as_newer() {
        assert_eq!(parse_version("v1.2.3"), Some((1, 2, 3)));
        for bad in ["", "1.2", "1.2.3.4", "1.2.x", "v1.2.3-rc1", "latest"] {
            assert_eq!(parse_version(bad), None, "{bad}");
            assert!(!is_newer(bad, "0.0.1"), "{bad}");
        }
    }

    #[test]
    fn a_newer_release_gives_the_installer() {
        let u = parse_release(&good("v0.2.1"), "0.2.0").unwrap();
        assert_eq!(u.version, "0.2.1");
        assert_eq!(u.installer_name, "VoiceLab_0.2.1_x64-setup.exe");
        assert_eq!(
            u.installer_url,
            "https://github.com/AnonymoDGH/voicelab/releases/download/v0.2.1/VoiceLab_0.2.1_x64-setup.exe"
        );
        assert_eq!(u.page_url, "https://github.com/AnonymoDGH/voicelab/releases/tag/v0.2.1");
        assert_eq!((u.size, u.sha256.as_deref()), (9437184, Some(HASH)));
    }

    #[test]
    fn up_to_date_or_older_gives_nothing() {
        assert_eq!(parse_release(&good("v0.2.0"), "0.2.0"), None);
        assert_eq!(parse_release(&good("v0.1.0"), "0.2.0"), None);
    }

    #[test]
    fn drafts_and_prereleases_are_skipped() {
        for extra in [r#""draft":true,"#, r#""prerelease":true,"#] {
            let v = "0.3.0";
            let json = release("v0.3.0", extra, &installer_name(v), &download_url(v, &installer_name(v)));
            assert_eq!(parse_release(&json, "0.2.0"), None, "{extra}");
        }
    }

    #[test]
    fn an_installer_from_anywhere_else_is_refused() {
        let v = "0.3.0";
        let name = installer_name(v);
        for url in [
            "https://evil.example/VoiceLab_0.3.0_x64-setup.exe",
            "https://github.com/someone/else/releases/download/v0.3.0/VoiceLab_0.3.0_x64-setup.exe",
            "https://github.com/AnonymoDGH/voicelab/releases/download/v0.2.5/VoiceLab_0.3.0_x64-setup.exe",
        ] {
            assert_eq!(parse_release(&release("v0.3.0", "", &name, url), "0.2.0"), None, "{url}");
        }
        // A release without the installer (still building) is not an update yet.
        let json = release("v0.3.0", "", "other.exe", &download_url(v, "other.exe"));
        assert_eq!(parse_release(&json, "0.2.0"), None);
    }

    #[test]
    fn a_malformed_digest_is_ignored_not_trusted() {
        let v = "0.3.0";
        let json = good("v0.3.0").replace(HASH, "zz");
        assert_eq!(parse_release(&json, "0.2.0").unwrap().sha256, None);
        let upper = good(&format!("v{v}")).replace(HASH, &HASH.to_uppercase());
        assert_eq!(parse_release(&upper, "0.2.0").unwrap().sha256.as_deref(), Some(HASH));
    }

    #[test]
    fn garbage_is_not_a_release() {
        assert_eq!(parse_release("not json", "0.2.0"), None);
        assert_eq!(parse_release(r#"{"message":"rate limit exceeded"}"#, "0.2.0"), None);
    }

    #[test]
    fn download_refuses_a_forged_info() {
        let mut info = parse_release(&good("v0.3.0"), "0.2.0").unwrap();
        info.installer_name = "..\\..\\evil.exe".into();
        let dir = std::env::temp_dir().join("voicelab-update-test");
        assert!(download_installer(&info, &dir, |_, _| {}).is_err());
        let mut info = parse_release(&good("v0.3.0"), "0.2.0").unwrap();
        info.installer_url = "https://evil.example/a.exe".into();
        assert!(download_installer(&info, &dir, |_, _| {}).is_err());
    }
}
