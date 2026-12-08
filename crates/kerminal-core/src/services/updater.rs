// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;

const LATEST_RELEASE_JSON_URL: &str =
    "https://github.com/klpod221/kerminal/releases/latest/download/latest.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateAsset {
    pub filename: String,
    pub download_url: String,
    pub checksums_url: String,
}

#[derive(Debug, Clone)]
pub enum UpdateProgress {
    Downloading { downloaded: u64, total: Option<u64> },
    Verifying,
    Installing,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub available: bool,
    pub current_version: String,
    pub latest_version: String,
    pub release_url: String,
    pub notes: Option<String>,
    pub pub_date: Option<String>,
    #[serde(default)]
    pub asset: Option<UpdateAsset>,
}

#[derive(Debug, Deserialize)]
struct LatestJson {
    version: String,
    notes: Option<String>,
    pub_date: Option<String>,
}

pub fn is_version_newer(latest: &str, current: &str) -> bool {
    let clean_latest = latest.trim().trim_start_matches('v');
    let clean_current = current.trim().trim_start_matches('v');

    match (Version::parse(clean_latest), Version::parse(clean_current)) {
        (Ok(l), Ok(c)) => l > c,
        _ => clean_latest != clean_current,
    }
}

#[cfg(target_os = "macos")]
fn find_macos_app_bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let contents_dir = exe.parent()?.parent()?;
    let app_dir = contents_dir.parent()?;
    if contents_dir.file_name()?.to_str()? == "Contents"
        && app_dir.extension()?.to_str()? == "app"
    {
        Some(app_dir.to_path_buf())
    } else {
        None
    }
}

pub fn resolve_platform_asset(version: &str) -> Option<UpdateAsset> {
    let clean_version = version.trim().trim_start_matches('v');

    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    let filename = Some(format!("Kerminal_{clean_version}_x64-setup.exe"));

    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    let filename =
        find_macos_app_bundle().map(|_| format!("Kerminal_{clean_version}_aarch64.app.tar.gz"));

    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    let filename =
        find_macos_app_bundle().map(|_| format!("Kerminal_{clean_version}_x64.app.tar.gz"));

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    let filename = std::env::var_os("APPIMAGE")
        .map(|_| format!("Kerminal_{clean_version}_amd64.AppImage"));

    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    let filename = std::env::var_os("APPIMAGE")
        .map(|_| format!("Kerminal_{clean_version}_arm64.AppImage"));

    #[cfg(not(any(
        all(target_os = "windows", target_arch = "x86_64"),
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "macos", target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "aarch64"),
    )))]
    let filename: Option<String> = None;

    let filename = filename?;
    let base_url = format!("https://github.com/klpod221/kerminal/releases/download/v{clean_version}");

    Some(UpdateAsset {
        download_url: format!("{base_url}/{filename}"),
        checksums_url: format!("{base_url}/SHA256SUMS"),
        filename,
    })
}

pub fn parse_sha256sums(content: &str, filename: &str) -> Option<String> {
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.splitn(2, char::is_whitespace);
        let hash = parts.next()?.trim();
        let entry_name = parts
            .next()?
            .trim()
            .trim_start_matches('*')
            .trim_start_matches("./");
        if entry_name == filename && hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

pub async fn check_for_updates(current_version: &str) -> Result<UpdateInfo, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| format!("Failed to build HTTP client: {e}"))?;

    let res = client
        .get(LATEST_RELEASE_JSON_URL)
        .header("User-Agent", "kerminal")
        .send()
        .await
        .map_err(|e| format!("Failed to fetch release metadata: {e}"))?;

    if !res.status().is_success() {
        return Err(format!("Update server returned HTTP {}", res.status()));
    }

    let text = res
        .text()
        .await
        .map_err(|e| format!("Failed to read release response: {e}"))?;

    let latest_info: LatestJson =
        serde_json::from_str(&text).map_err(|e| format!("Invalid release JSON: {e}"))?;

    let clean_latest = latest_info.version.trim().trim_start_matches('v').to_string();
    let clean_current = current_version.trim().trim_start_matches('v').to_string();
    let available = is_version_newer(&clean_latest, &clean_current);
    let asset = if available {
        resolve_platform_asset(&clean_latest)
    } else {
        None
    };

    Ok(UpdateInfo {
        available,
        current_version: clean_current,
        latest_version: clean_latest.clone(),
        release_url: format!(
            "https://github.com/klpod221/kerminal/releases/tag/v{clean_latest}"
        ),
        notes: latest_info.notes,
        pub_date: latest_info.pub_date,
        asset,
    })
}

pub async fn download_and_install_update<F>(
    asset: &UpdateAsset,
    on_progress: F,
) -> Result<(), String>
where
    F: Fn(UpdateProgress) + Send + 'static,
{
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(600))
        .build()
        .map_err(|e| format!("Failed to build HTTP client: {e}"))?;

    let sums_res = client
        .get(&asset.checksums_url)
        .header("User-Agent", "kerminal")
        .send()
        .await
        .map_err(|e| format!("Failed to fetch SHA256SUMS: {e}"))?;

    if !sums_res.status().is_success() {
        return Err(format!(
            "Failed to fetch SHA256SUMS: HTTP {}",
            sums_res.status()
        ));
    }

    let sums_text = sums_res
        .text()
        .await
        .map_err(|e| format!("Failed to read SHA256SUMS: {e}"))?;

    verify_checksums_signature(&client, &asset.checksums_url, &sums_text).await?;

    if !is_safe_asset_filename(&asset.filename) {
        return Err(format!("Refusing unsafe asset filename: {}", asset.filename));
    }

    let expected_hash = parse_sha256sums(&sums_text, &asset.filename).ok_or_else(|| {
        format!(
            "Checksum entry not found in SHA256SUMS for {}",
            asset.filename
        )
    })?;

    // Private (0700) unique temp directory: avoids predictable-path races/symlink attacks.
    let temp_dir = tempfile::Builder::new()
        .prefix("kerminal-update-")
        .tempdir()
        .map_err(|e| format!("Failed to create temp update directory: {e}"))?
        .keep();
    let temp_file = temp_dir.join(&asset.filename);

    let mut res = client
        .get(&asset.download_url)
        .header("User-Agent", "kerminal")
        .send()
        .await
        .map_err(|e| format!("Failed to download update: {e}"))?;

    if !res.status().is_success() {
        return Err(format!("Download failed: HTTP {}", res.status()));
    }

    let total = res.content_length();
    let mut file = tokio::fs::File::create(&temp_file)
        .await
        .map_err(|e| format!("Failed to create temporary installer file: {e}"))?;

    let mut hasher = Sha256::new();
    let mut downloaded: u64 = 0;
    let mut last_emit = Instant::now();

    on_progress(UpdateProgress::Downloading { downloaded: 0, total });

    while let Some(chunk) = res
        .chunk()
        .await
        .map_err(|e| format!("Failed while downloading update: {e}"))?
    {
        file.write_all(&chunk)
            .await
            .map_err(|e| format!("Failed to write update file: {e}"))?;
        hasher.update(&chunk);
        downloaded += chunk.len() as u64;

        if last_emit.elapsed() >= Duration::from_millis(80) {
            on_progress(UpdateProgress::Downloading { downloaded, total });
            last_emit = Instant::now();
        }
    }

    file.flush()
        .await
        .map_err(|e| format!("Failed to flush downloaded file: {e}"))?;
    drop(file);

    on_progress(UpdateProgress::Downloading { downloaded, total });
    on_progress(UpdateProgress::Verifying);

    let actual_hash: String = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();

    if actual_hash != expected_hash {
        let _ = tokio::fs::remove_file(&temp_file).await;
        return Err(format!(
            "SHA-256 verification failed for {} (expected {expected_hash}, got {actual_hash})",
            asset.filename
        ));
    }

    on_progress(UpdateProgress::Installing);
    let installer = temp_file.clone();
    tokio::task::spawn_blocking(move || install_and_relaunch(&installer))
        .await
        .map_err(|e| format!("Installer task failed: {e}"))?
}

/// Rejects filenames that could escape the temp directory.
fn is_safe_asset_filename(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains(['/', '\\', '\0'])
        && !name.contains("..")
}

/// Optional Ed25519 verification of `SHA256SUMS`. Enabled when the binary is built with the
/// `KERMINAL_UPDATE_PUBKEY` env var (64 hex chars). The signature (base64) is fetched from
/// `<checksums_url>.sig`. Without a configured key only the SHA-256 check applies.
async fn verify_checksums_signature(
    client: &reqwest::Client,
    checksums_url: &str,
    sums_text: &str,
) -> Result<(), String> {
    let Some(pubkey_hex) = option_env!("KERMINAL_UPDATE_PUBKEY") else {
        return Ok(());
    };
    use base64::Engine as _;
    use ed25519_dalek::{Signature, Verifier, VerifyingKey};

    let pk_bytes: Vec<u8> = (0..pubkey_hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(pubkey_hex.get(i..i + 2).unwrap_or("zz"), 16))
        .collect::<Result<_, _>>()
        .map_err(|_| "Invalid embedded update public key".to_string())?;
    let pk_arr: [u8; 32] = pk_bytes
        .try_into()
        .map_err(|_| "Embedded update public key must be 32 bytes".to_string())?;
    let key = VerifyingKey::from_bytes(&pk_arr)
        .map_err(|e| format!("Invalid update public key: {e}"))?;

    let sig_text = client
        .get(format!("{checksums_url}.sig"))
        .header("User-Agent", "kerminal")
        .send()
        .await
        .map_err(|e| format!("Failed to fetch signature: {e}"))?
        .error_for_status()
        .map_err(|e| format!("Failed to fetch signature: {e}"))?
        .text()
        .await
        .map_err(|e| format!("Failed to read signature: {e}"))?;
    let sig_bytes = base64::engine::general_purpose::STANDARD
        .decode(sig_text.trim())
        .map_err(|e| format!("Invalid signature encoding: {e}"))?;
    let sig = Signature::from_slice(&sig_bytes).map_err(|e| format!("Invalid signature: {e}"))?;

    key.verify(sums_text.as_bytes(), &sig)
        .map_err(|_| "SHA256SUMS signature verification failed".to_string())
}

#[cfg(target_os = "windows")]
fn install_and_relaunch(downloaded_file: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};

    const CREATE_NO_WINDOW: u32 = 0x08000000;

    // Launch the installer directly (no cmd.exe metacharacter parsing).
    Command::new(downloaded_file)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Failed to launch installer: {e}"))?;

    Ok(())
}

#[cfg(target_os = "macos")]
fn install_and_relaunch(downloaded_file: &Path) -> Result<(), String> {
    use std::process::{Command, Stdio};

    let current_app = find_macos_app_bundle()
        .ok_or_else(|| "Unable to locate running .app bundle".to_string())?;

    let extract_dir = std::env::temp_dir().join(format!(
        "kerminal-extract-{}",
        std::process::id()
    ));
    if extract_dir.exists() {
        let _ = std::fs::remove_dir_all(&extract_dir);
    }
    std::fs::create_dir_all(&extract_dir)
        .map_err(|e| format!("Failed to create extract directory: {e}"))?;

    let listing = Command::new("/usr/bin/tar")
        .arg("-tzf")
        .arg(downloaded_file)
        .output()
        .map_err(|e| format!("Failed to list archive: {e}"))?;
    if !listing.status.success() {
        return Err("Failed to inspect .app.tar.gz archive".to_string());
    }
    for entry in String::from_utf8_lossy(&listing.stdout).lines() {
        if entry.starts_with('/') || entry.split('/').any(|c| c == "..") {
            return Err(format!("Unsafe path in update archive: {entry}"));
        }
    }

    let status = Command::new("/usr/bin/tar")
        .arg("-xzf")
        .arg(downloaded_file)
        .arg("-C")
        .arg(&extract_dir)
        .status()
        .map_err(|e| format!("Failed to run tar: {e}"))?;

    if !status.success() {
        return Err("Failed to extract .app.tar.gz archive".to_string());
    }

    let mut new_app: Option<PathBuf> = None;
    for entry in std::fs::read_dir(&extract_dir)
        .map_err(|e| format!("Failed to inspect extracted directory: {e}"))?
    {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.extension().and_then(|s| s.to_str()) == Some("app") && path.is_dir() {
            new_app = Some(path);
            break;
        }
    }
    let new_app = new_app.ok_or_else(|| "No .app bundle found in archive".to_string())?;

    let script = r#"
while kill -0 "$1" 2>/dev/null; do sleep 0.2; done
rm -rf "$2.bak"
if mv "$2" "$2.bak"; then
  if mv "$3" "$2"; then
    rm -rf "$2.bak" "$4"
    open -n "$2"
  else
    mv "$2.bak" "$2"
  fi
fi
"#;

    Command::new("/bin/sh")
        .arg("-c")
        .arg(script)
        .arg("kerminal-updater")
        .arg(std::process::id().to_string())
        .arg(&current_app)
        .arg(&new_app)
        .arg(&extract_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Failed to launch macOS updater helper: {e}"))?;

    let _ = std::fs::remove_file(downloaded_file);
    Ok(())
}

#[cfg(target_os = "linux")]
fn install_and_relaunch(downloaded_file: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    use std::process::{Command, Stdio};

    let appimage_path = std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .ok_or_else(|| "Self-update is only supported for AppImage builds on Linux".to_string())?;

    let parent = appimage_path
        .parent()
        .ok_or_else(|| "Invalid APPIMAGE path".to_string())?;
    let staged = parent.join(format!(".kerminal-update-{}.tmp", std::process::id()));

    std::fs::copy(downloaded_file, &staged)
        .map_err(|e| format!("Failed to stage updated AppImage: {e}"))?;
    std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755))
        .map_err(|e| format!("Failed to set executable permissions: {e}"))?;
    std::fs::rename(&staged, &appimage_path)
        .map_err(|e| format!("Failed to replace AppImage: {e}"))?;
    let _ = std::fs::remove_file(downloaded_file);

    Command::new(&appimage_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Failed to relaunch updated AppImage: {e}"))?;

    Ok(())
}

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
fn install_and_relaunch(_downloaded_file: &Path) -> Result<(), String> {
    Err("Self-update is not supported on this platform".to_string())
}

#[cfg(test)]
mod tests {
    use super::{is_safe_asset_filename, is_version_newer, parse_sha256sums};

    #[test]
    fn rejects_unsafe_asset_filenames() {
        assert!(is_safe_asset_filename("Kerminal_3.0.1_amd64.AppImage"));
        for bad in ["../x", "a/b", "a\\b", "..", "", "x..y"] {
            assert!(!is_safe_asset_filename(bad), "{bad}");
        }
    }

    #[test]
    fn semver_comparison_handles_newer_equal_and_older() {
        assert!(is_version_newer("2.8.0", "2.7.3"));
        assert!(is_version_newer("v2.8.0", "2.7.3"));
        assert!(!is_version_newer("v2.7.3", "2.7.3"));
        assert!(!is_version_newer("2.7.2", "2.7.3"));
    }

    #[test]
    fn sha256sums_parser_matches_standard_and_binary_formats() {
        let sample = "\
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  Kerminal_3.0.1_amd64.AppImage
ABCDEF0123456789ABCDEF0123456789ABCDEF0123456789ABCDEF0123456789 *Kerminal_3.0.1_x64-setup.exe
0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef  ./Kerminal_3.0.1_aarch64.app.tar.gz
";
        assert_eq!(
            parse_sha256sums(sample, "Kerminal_3.0.1_amd64.AppImage").as_deref(),
            Some("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
        );
        assert_eq!(
            parse_sha256sums(sample, "Kerminal_3.0.1_x64-setup.exe").as_deref(),
            Some("abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789")
        );
        assert_eq!(
            parse_sha256sums(sample, "Kerminal_3.0.1_aarch64.app.tar.gz").as_deref(),
            Some("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")
        );
        assert_eq!(parse_sha256sums(sample, "missing.exe"), None);
    }
}
