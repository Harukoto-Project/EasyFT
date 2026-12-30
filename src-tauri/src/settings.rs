use crate::error::AppError;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, path::PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Calibration {
    pub neutral: f32,
    pub min: f32,
    pub max: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub rtsp_url: String,
    pub rotation: String,
    pub flip_horizontal: bool,
    pub low_latency: bool,
    pub auto_reconnect: bool,
    pub livelink_port: u16,
    pub vrchat_osc_host: String,
    pub vrchat_osc_port: u16,
    pub smoothing: f32,
    pub expression_gains: BTreeMap<String, f32>,
    pub calibration: BTreeMap<String, Calibration>,
    pub setup_completed: bool,
    pub language: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            rtsp_url: String::new(),
            rotation: "none".into(),
            flip_horizontal: false,
            low_latency: true,
            auto_reconnect: true,
            livelink_port: 11111,
            vrchat_osc_host: "127.0.0.1".into(),
            vrchat_osc_port: 9000,
            smoothing: 0.0,
            expression_gains: BTreeMap::new(),
            calibration: BTreeMap::new(),
            setup_completed: false,
            language: "ja".into(),
        }
    }
}

fn settings_path() -> Result<PathBuf, AppError> {
    directories::ProjectDirs::from("org", "hrkt", "EasyFT")
        .map(|p| p.config_dir().join("settings.json"))
        .ok_or_else(|| AppError::settings("設定保存先を取得できません。"))
}

pub fn load() -> Result<AppSettings, AppError> {
    let path = settings_path()?;
    if !path.exists() {
        return Ok(AppSettings::default());
    }
    let bytes = fs::read(&path)
        .map_err(|e| AppError::settings(&format!("設定ファイルを読み込めません: {e}")))?;
    let loaded = serde_json::from_slice::<AppSettings>(&bytes)
        .map_err(|error| AppError::settings(&format!("設定ファイルを解析できません: {error}")))
        .and_then(|value| {
            validate(&value)?;
            Ok(value)
        });
    match loaded {
        Ok(value) => Ok(value),
        Err(error) => {
            let backup = path.with_extension(format!("corrupt.{}.json", std::process::id()));
            let _ = fs::rename(&path, backup);
            Err(AppError::settings(&format!(
                "設定ファイルが不正なため退避しました: {}",
                error.cause
            )))
        }
    }
}

pub fn save(value: &AppSettings) -> Result<(), AppError> {
    validate(value)?;
    let path = settings_path()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| AppError::settings(&format!("設定フォルダーを作成できません: {e}")))?;
    }
    let bytes = serde_json::to_vec_pretty(value)
        .map_err(|e| AppError::settings(&format!("設定をJSONに変換できません: {e}")))?;
    let temp = path.with_extension(format!("json.{}.tmp", std::process::id()));
    fs::write(&temp, bytes)
        .map_err(|e| AppError::settings(&format!("一時設定ファイルを保存できません: {e}")))?;
    replace_file(&temp, &path)
        .map_err(|e| AppError::settings(&format!("設定ファイルを置換できません: {e}")))
}

fn validate(value: &AppSettings) -> Result<(), AppError> {
    if value.livelink_port == 0 || value.vrchat_osc_port == 0 {
        return Err(AppError::settings(
            "ポート番号は1〜65535で指定してください。",
        ));
    }
    if !matches!(
        value.rotation.as_str(),
        "none" | "rotate_0" | "rotate_90" | "rotate_180" | "rotate_270"
    ) {
        return Err(AppError::settings("回転設定が不正です。"));
    }
    if !value.smoothing.is_finite() || !(0.0..=0.95).contains(&value.smoothing) {
        return Err(AppError::settings("平滑化は0〜0.95で指定してください。"));
    }
    if !value.rtsp_url.is_empty() {
        crate::rtsp::validate_url(&value.rtsp_url)?;
    }
    if value.vrchat_osc_host.trim().is_empty()
        || value.vrchat_osc_host.contains('/')
        || value.vrchat_osc_host.contains('@')
        || url::Host::parse(value.vrchat_osc_host.trim()).is_err()
    {
        return Err(AppError::settings("OSCホスト名が不正です。"));
    }
    if value
        .expression_gains
        .values()
        .any(|gain| !gain.is_finite() || !(0.0..=10.0).contains(gain))
    {
        return Err(AppError::settings("表情ゲインは0〜10で指定してください。"));
    }
    if value.calibration.values().any(|calibration| {
        !calibration.neutral.is_finite()
            || !calibration.min.is_finite()
            || !calibration.max.is_finite()
            || calibration.min > calibration.neutral
            || calibration.neutral > calibration.max
    }) {
        return Err(AppError::settings("キャリブレーション範囲が不正です。"));
    }
    Ok(())
}

#[cfg(not(windows))]
fn replace_file(temp: &std::path::Path, path: &std::path::Path) -> std::io::Result<()> {
    fs::rename(temp, path)
}

#[cfg(windows)]
fn replace_file(temp: &std::path::Path, path: &std::path::Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
    };
    let source = temp
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect::<Vec<_>>();
    let destination = path
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect::<Vec<_>>();
    let result = unsafe {
        MoveFileExW(
            source.as_ptr(),
            destination.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if result == 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_roundtrip() {
        let value = AppSettings::default();
        let json = serde_json::to_string(&value).unwrap_or_default();
        let decoded: Result<AppSettings, _> = serde_json::from_str(&json);
        assert!(decoded.is_ok());
    }

    #[test]
    fn rejects_invalid_ports_and_smoothing() {
        let value = AppSettings {
            livelink_port: 0,
            ..AppSettings::default()
        };
        assert!(validate(&value).is_err());
        let value = AppSettings {
            smoothing: f32::NAN,
            ..AppSettings::default()
        };
        assert!(validate(&value).is_err());
    }
}
