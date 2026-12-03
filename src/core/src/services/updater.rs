// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use semver::Version;
use serde::{Deserialize, Serialize};
use std::time::Duration;

const LATEST_RELEASE_JSON_URL: &str =
    "https://github.com/klpod221/kerminal/releases/latest/download/latest.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub available: bool,
    pub current_version: String,
    pub latest_version: String,
    pub release_url: String,
    pub notes: Option<String>,
    pub pub_date: Option<String>,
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

    Ok(UpdateInfo {
        available,
        current_version: clean_current,
        latest_version: clean_latest.clone(),
        release_url: format!(
            "https://github.com/klpod221/kerminal/releases/tag/v{clean_latest}"
        ),
        notes: latest_info.notes,
        pub_date: latest_info.pub_date,
    })
}

#[cfg(test)]
mod tests {
    use super::is_version_newer;

    #[test]
    fn semver_comparison_handles_newer_equal_and_older() {
        assert!(is_version_newer("2.8.0", "2.7.3"));
        assert!(is_version_newer("v2.8.0", "2.7.3"));
        assert!(!is_version_newer("v2.7.3", "2.7.3"));
        assert!(!is_version_newer("2.7.2", "2.7.3"));
    }
}
