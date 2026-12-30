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
    let bytes = fs::read(path)
        .map_err(|e| AppError::settings(&format!("設定ファイルを読み込めません: {e}")))?;
    serde_json::from_slice(&bytes)
        .map_err(|e| AppError::settings(&format!("設定ファイルを解析できません: {e}")))
}

pub fn save(value: &AppSettings) -> Result<(), AppError> {
    let path = settings_path()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| AppError::settings(&format!("設定フォルダーを作成できません: {e}")))?;
    }
    let bytes = serde_json::to_vec_pretty(value)
        .map_err(|e| AppError::settings(&format!("設定をJSONに変換できません: {e}")))?;
    fs::write(path, bytes).map_err(|e| AppError::settings(&format!("設定を保存できません: {e}")))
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
}
