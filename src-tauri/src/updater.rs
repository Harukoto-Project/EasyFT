use crate::error::AppError;
use semver::Version;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

#[derive(Clone, Debug, Serialize)]
pub struct UpdateInfo {
    pub version: String,
    pub release_url: String,
    pub notes: String,
    pub asset_name: String,
    pub download_url: String,
    pub sha256_url: String,
}

pub fn check(current: &str) -> Result<Option<UpdateInfo>, AppError> {
    let response: serde_json::Value = reqwest::blocking::Client::new()
        .get("https://api.github.com/repos/Harukoto-Project/EasyFT/releases/latest")
        .header("User-Agent", "EasyFT")
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .and_then(|r| r.error_for_status())
        .and_then(|r| r.json())
        .map_err(|e| AppError::update(&format!("リリース情報を取得できません: {e}")))?;
    let raw_tag = response
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if !raw_tag.starts_with('v') {
        return Err(AppError::update("最新バージョンタグが不正です。"));
    }
    let tag = raw_tag.trim_start_matches('v');
    let latest = Version::parse(tag)
        .map_err(|_| AppError::update("最新バージョン番号を解析できません。"))?;
    let installed = Version::parse(current)
        .map_err(|_| AppError::update("現在のバージョン番号を解析できません。"))?;
    if latest <= installed {
        return Ok(None);
    }
    let assets = response
        .get("assets")
        .and_then(|v| v.as_array())
        .ok_or_else(|| AppError::update("更新ファイルがありません。"))?;
    let installer = assets
        .iter()
        .find(|a| {
            a.get("name")
                .and_then(|v| v.as_str())
                .map(|n| n.ends_with(".msi") || n.ends_with(".exe"))
                .unwrap_or(false)
        })
        .ok_or_else(|| AppError::update("インストーラーがありません。"))?;
    let asset_name = installer
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let download_url = installer
        .get("browser_download_url")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let sha = assets
        .iter()
        .find(|a| {
            a.get("name")
                .and_then(|v| v.as_str())
                .map(|n| n == format!("{asset_name}.sha256"))
                .unwrap_or(false)
        })
        .and_then(|a| a.get("browser_download_url"))
        .and_then(|v| v.as_str())
        .ok_or_else(|| AppError::update("対応するSHA-256ファイルがありません。"))?
        .to_string();
    Ok(Some(UpdateInfo {
        version: latest.to_string(),
        release_url: response
            .get("html_url")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .into(),
        notes: response
            .get("body")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .into(),
        asset_name,
        download_url,
        sha256_url: sha,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verifies_sha256_and_rejects_empty_or_mismatch() {
        let digest = hex::encode(Sha256::digest(b"installer"));
        assert!(verify_bytes(b"installer", &digest).is_ok());
        assert!(verify_bytes(b"installer", &"0".repeat(64)).is_err());
        assert!(verify_bytes(b"", &digest).is_err());
    }
}

pub fn verify_file(path: &Path, expected: &str) -> Result<(), AppError> {
    let bytes = fs::read(path)
        .map_err(|e| AppError::update(&format!("更新ファイルを読み込めません: {e}")))?;
    let actual = hex::encode(Sha256::digest(&bytes));
    let wanted = parse_sha256(expected)?;
    if bytes.is_empty() {
        return Err(AppError::update("更新ファイルが空です。"));
    }
    if actual == wanted {
        Ok(())
    } else {
        Err(AppError::update("更新ファイルのSHA-256が一致しません。"))
    }
}

pub fn verify_bytes(bytes: &[u8], expected: &str) -> Result<(), AppError> {
    if bytes.is_empty() {
        return Err(AppError::update("更新ファイルが空です。"));
    }
    let actual = hex::encode(Sha256::digest(bytes));
    if actual == parse_sha256(expected)? {
        Ok(())
    } else {
        Err(AppError::update("更新ファイルのSHA-256が一致しません。"))
    }
}

pub fn download_and_install(
    download_url: &str,
    sha256_url: &str,
    asset_name: &str,
) -> Result<(), AppError> {
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(120))
        .build()
        .map_err(|e| AppError::update(&format!("更新ファイルを取得できません: {e}")))?;
    let binary = client
        .get(download_url)
        .send()
        .and_then(|r| r.error_for_status())
        .and_then(|r| r.bytes())
        .map_err(|e| AppError::update(&format!("更新ファイルを取得できません: {e}")))?;
    let checksum = client
        .get(sha256_url)
        .send()
        .and_then(|r| r.error_for_status())
        .and_then(|r| r.text())
        .map_err(|e| AppError::update(&format!("SHA-256ファイルを取得できません: {e}")))?;
    verify_bytes(&binary, &checksum)?;
    let safe_name = Path::new(asset_name)
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .ok_or_else(|| AppError::update("インストーラー名が不正です。"))?;
    let path = std::env::temp_dir().join(safe_name);
    fs::write(&path, &binary)
        .map_err(|e| AppError::update(&format!("更新ファイルを保存できません: {e}")))?;
    if let Err(error) = verify_file(&path, &checksum) {
        let _ = fs::remove_file(&path);
        return Err(error);
    }
    install(&path, &checksum)
}

pub fn parse_sha256(expected: &str) -> Result<String, AppError> {
    let wanted = expected
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if wanted.len() == 64 && wanted.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(wanted)
    } else {
        Err(AppError::update("SHA-256テキストの形式が不正です。"))
    }
}

#[cfg(windows)]
pub fn install(path: &Path, expected: &str) -> Result<(), AppError> {
    use std::process::Command;
    verify_file(path, expected)?;
    let mut command = if path
        .extension()
        .and_then(|v| v.to_str())
        .map(|v| v.eq_ignore_ascii_case("msi"))
        .unwrap_or(false)
    {
        let mut c = Command::new("msiexec");
        c.arg("/i").arg(path);
        c
    } else {
        Command::new(path)
    };
    use std::os::windows::process::CommandExt;
    command
        .creation_flags(0x08000000)
        .spawn()
        .map(|_| ())
        .map_err(|e| AppError::update(&format!("インストーラーを起動できません: {e}")))
}
#[cfg(not(windows))]
pub fn install(_path: &Path, _expected: &str) -> Result<(), AppError> {
    Err(AppError::update(
        "インストーラーの起動はWindowsでのみ利用できます。",
    ))
}
