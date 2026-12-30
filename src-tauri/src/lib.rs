#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

pub mod error;
pub mod livelink;
pub mod osc;
pub mod rtsp;
pub mod settings;
pub mod unified;
pub mod updater;

#[cfg(any(feature = "desktop", test))]
fn calibration_from_recording(
    existing: Option<&settings::Calibration>,
    min: f32,
    max: f32,
    is_head_or_eye: bool,
) -> settings::Calibration {
    let neutral = existing
        .map(|calibration| calibration.neutral)
        .unwrap_or_else(|| if is_head_or_eye { 0.0 } else { min.min(0.0) });
    settings::Calibration {
        neutral,
        min: min.min(neutral),
        max: max.max(neutral),
    }
}

#[cfg(test)]
mod calibration_tests {
    use super::{calibration_from_recording, settings::Calibration};

    #[test]
    fn recording_replaces_range_and_preserves_neutral() {
        let existing = Calibration {
            neutral: 0.35,
            min: 0.0,
            max: 1.0,
        };

        let updated = calibration_from_recording(Some(&existing), 0.1, 0.6, false);

        assert_eq!(updated.neutral, 0.35);
        assert_eq!(updated.min, 0.1);
        assert_eq!(updated.max, 0.6);
    }

    #[test]
    fn recording_keeps_neutral_when_it_is_outside_observed_range() {
        let below = Calibration {
            neutral: 0.8,
            min: 0.0,
            max: 1.0,
        };
        let above = Calibration {
            neutral: 0.1,
            min: 0.0,
            max: 1.0,
        };

        let below_range = calibration_from_recording(Some(&below), 0.0, 0.6, false);
        let above_range = calibration_from_recording(Some(&above), 0.2, 0.6, false);

        assert_eq!(below_range.neutral, 0.8);
        assert_eq!(below_range.min, 0.0);
        assert_eq!(below_range.max, 0.8);
        assert_eq!(above_range.neutral, 0.1);
        assert_eq!(above_range.min, 0.1);
        assert_eq!(above_range.max, 0.6);
    }
}

#[cfg(feature = "desktop")]
use error::AppError;
#[cfg(feature = "desktop")]
use serde::Serialize;
#[cfg(feature = "desktop")]
use std::sync::Mutex;
#[cfg(feature = "desktop")]
use tauri::State;

#[cfg(feature = "desktop")]
#[derive(Default)]
pub struct AppState {
    pub settings: std::sync::Arc<Mutex<settings::AppSettings>>,
    pub rtsp_running: std::sync::Arc<Mutex<bool>>,
    pub preview: Mutex<Option<String>>,
    pub avatar: std::sync::Arc<Mutex<unified::AvatarParameterSet>>,
    pub rtsp_cancel: std::sync::Arc<Mutex<Option<std::sync::Arc<std::sync::atomic::AtomicBool>>>>,
    pub rtsp_worker: Mutex<Option<std::thread::JoinHandle<()>>>,
    pub rtsp_control: Mutex<()>,
    pub rtsp_status: std::sync::Arc<Mutex<rtsp::RtspStatus>>,
    pub rtsp_rotation: std::sync::Arc<Mutex<String>>,
    pub rtsp_flip: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub livelink_cancel:
        std::sync::Arc<Mutex<Option<std::sync::Arc<std::sync::atomic::AtomicBool>>>>,
    pub livelink_worker: Mutex<Option<std::thread::JoinHandle<()>>>,
    pub livelink_control: Mutex<()>,
    pub livelink_status: std::sync::Arc<Mutex<livelink::LiveLinkStatus>>,
    pub calibration_recording: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub calibration_observed: std::sync::Arc<Mutex<std::collections::BTreeMap<String, (f32, f32)>>>,
    pub osc_status: std::sync::Arc<Mutex<Option<String>>>,
    pub avatar_change_error: std::sync::Arc<Mutex<Option<String>>>,
    pub settings_error: std::sync::Arc<Mutex<Option<String>>>,
    pub shutdown: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub avatar_watcher: Mutex<Option<std::thread::JoinHandle<()>>>,
}

#[cfg(feature = "desktop")]
#[derive(Serialize)]
pub struct Status {
    pub rtsp_running: bool,
    pub rtsp_error: Option<String>,
    pub livelink_running: bool,
    pub livelink_listening: bool,
    pub rtsp_fps: f32,
    pub livelink_fps: f32,
    pub osc_available: bool,
    pub osc_error: Option<String>,
    pub sending_parameter_count: usize,
    pub detected_parameter_count: usize,
    pub supported_parameter_count: usize,
    pub livelink_state: String,
    pub livelink_error: Option<String>,
    pub livelink_invalid_packets: u64,
    pub livelink_last_received_age_ms: Option<u128>,
    pub send_error: Option<String>,
    pub settings_error: Option<String>,
    pub avatar_change_error: Option<String>,
}

#[cfg(feature = "desktop")]
pub mod commands {
    use super::*;
    use tauri::Manager;

    #[tauri::command]
    pub fn get_status(state: State<'_, AppState>) -> Status {
        let live = state
            .livelink_status
            .lock()
            .map(|v| v.clone())
            .unwrap_or_default();
        let video = state
            .rtsp_status
            .lock()
            .map(|v| v.clone())
            .unwrap_or(rtsp::RtspStatus {
                running: false,
                fps: 0.0,
                preview: None,
                error: None,
            });
        let detected = state
            .avatar
            .lock()
            .map(|value| value.clone())
            .unwrap_or_default();
        let neutral = unified::ExpressionProcessor::default().process(&[0.0; 61]);
        let supported = unified::osc_messages(&neutral, &detected).len();
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_millis());
        Status {
            rtsp_running: video.running || state.rtsp_running.lock().map(|v| *v).unwrap_or(false),
            rtsp_error: video.error,
            livelink_running: live.running && !live.no_data,
            livelink_listening: live.running,
            rtsp_fps: video.fps,
            livelink_fps: live.fps,
            osc_available: supported > 0,
            osc_error: state.osc_status.lock().ok().and_then(|v| v.clone()),
            sending_parameter_count: live.sending_parameter_count,
            detected_parameter_count: detected.parameters.len(),
            supported_parameter_count: supported,
            livelink_state: live.state,
            livelink_invalid_packets: live.invalid_packets,
            livelink_last_received_age_ms: live
                .last_received_ms
                .map(|received| now_ms.saturating_sub(received)),
            livelink_error: if live.no_data {
                Some("LiveLinkNoData".into())
            } else {
                live.listener_error.clone()
            },
            send_error: live.send_error,
            settings_error: state
                .settings_error
                .lock()
                .ok()
                .and_then(|value| value.clone()),
            avatar_change_error: state
                .avatar_change_error
                .lock()
                .ok()
                .and_then(|value| value.clone()),
        }
    }
    #[tauri::command]
    pub fn get_settings(state: State<'_, AppState>) -> Result<settings::AppSettings, AppError> {
        state
            .settings
            .lock()
            .map(|v| v.clone())
            .map_err(|_| AppError::settings("設定ロックを取得できません。"))
    }
    #[tauri::command]
    pub fn save_settings(
        mut value: settings::AppSettings,
        state: State<'_, AppState>,
    ) -> Result<(), AppError> {
        let _control = state
            .rtsp_control
            .lock()
            .map_err(|_| AppError::rtsp_connect_failed())?;
        let mut settings = state
            .settings
            .lock()
            .map_err(|_| AppError::settings("設定ロックを取得できません。"))?;
        value.calibration = settings.calibration.clone();
        settings::save(&value)?;
        *state
            .rtsp_rotation
            .lock()
            .map_err(|_| AppError::settings("回転設定ロックを取得できません。"))? =
            value.rotation.clone();
        state
            .rtsp_flip
            .store(value.flip_horizontal, std::sync::atomic::Ordering::Relaxed);
        *settings = value;
        if let Ok(mut current_error) = state.settings_error.lock() {
            *current_error = None;
        }
        Ok(())
    }
    #[tauri::command]
    pub fn start_rtsp(
        url: String,
        app: tauri::AppHandle,
        state: State<'_, AppState>,
    ) -> Result<(), AppError> {
        let finished_worker = {
            let mut slot = state
                .rtsp_worker
                .lock()
                .map_err(|_| AppError::rtsp_connect_failed())?;
            if slot.as_ref().is_some_and(|worker| !worker.is_finished()) {
                return Err(AppError::rtsp_connect_failed());
            }
            slot.take()
        };
        if let Some(worker) = finished_worker {
            let _ = worker.join();
        }
        if state
            .rtsp_cancel
            .lock()
            .map_err(|_| AppError::rtsp_connect_failed())?
            .is_some()
        {
            return Err(AppError::rtsp_connect_failed());
        }
        rtsp::validate_url(&url)?;
        let settings = state
            .settings
            .lock()
            .map_err(|_| AppError::settings("設定ロックを取得できません。"))?
            .clone();
        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        *state
            .rtsp_cancel
            .lock()
            .map_err(|_| AppError::rtsp_connect_failed())? = Some(cancel.clone());
        let status = state.rtsp_status.clone();
        let bundled_ffmpeg = app
            .path()
            .resource_dir()
            .map(|path| path.join("resources/ffmpeg/ffmpeg.exe"))
            .unwrap_or_else(|_| std::path::PathBuf::from("resources/ffmpeg/ffmpeg.exe"));
        let rotation = state.rtsp_rotation.clone();
        let flip = state.rtsp_flip.clone();
        *rotation
            .lock()
            .map_err(|_| AppError::settings("回転設定ロックを取得できません。"))? =
            settings.rotation.clone();
        flip.store(
            settings.flip_horizontal,
            std::sync::atomic::Ordering::Relaxed,
        );
        let running = state.rtsp_running.clone();
        let cancel_slot = state.rtsp_cancel.clone();
        *running
            .lock()
            .map_err(|_| AppError::rtsp_connect_failed())? = true;
        if let Ok(mut current) = state.rtsp_status.lock() {
            current.error = None;
            current.preview = None;
            current.fps = 0.0;
        }
        let worker = std::thread::spawn(move || {
            #[cfg(windows)]
            {
                let reconnect = settings.auto_reconnect;
                let mut delay = std::time::Duration::from_secs(1);
                loop {
                    if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                        break;
                    }
                    let attempt_started = std::time::Instant::now();
                    let result = rtsp::run(
                        url.clone(),
                        bundled_ffmpeg.clone(),
                        settings.low_latency,
                        rotation.clone(),
                        flip.clone(),
                        cancel.clone(),
                        status.clone(),
                    );
                    if attempt_started.elapsed() >= std::time::Duration::from_secs(2) {
                        delay = std::time::Duration::from_secs(1);
                    }
                    if let Err(error) = result {
                        if let Ok(mut current) = status.lock() {
                            current.error = Some(error.code);
                            current.running = false;
                            current.preview = None;
                        }
                    } else {
                        break;
                    }
                    if !reconnect || cancel.load(std::sync::atomic::Ordering::Relaxed) {
                        break;
                    }
                    let deadline = std::time::Instant::now() + delay;
                    while std::time::Instant::now() < deadline
                        && !cancel.load(std::sync::atomic::Ordering::Relaxed)
                    {
                        std::thread::sleep(std::time::Duration::from_millis(100));
                    }
                    delay = (delay * 2).min(std::time::Duration::from_secs(10));
                }
            }
            #[cfg(not(windows))]
            {
                let _ = rtsp::platform_unavailable();
            }
            if let Ok(mut current) = running.lock() {
                *current = false;
            }
            if let Ok(mut current) = status.lock() {
                current.running = false;
                current.fps = 0.0;
                current.preview = None;
            }
            if let Ok(mut current) = cancel_slot.lock() {
                *current = None;
            }
        });
        *state
            .rtsp_worker
            .lock()
            .map_err(|_| AppError::rtsp_connect_failed())? = Some(worker);
        Ok(())
    }
    #[tauri::command]
    pub fn stop_rtsp(state: State<'_, AppState>) -> Result<(), AppError> {
        let _control = state
            .rtsp_control
            .lock()
            .map_err(|_| AppError::rtsp_connect_failed())?;
        if let Some(cancel) = state
            .rtsp_cancel
            .lock()
            .map_err(|_| AppError::rtsp_connect_failed())?
            .as_ref()
            .cloned()
        {
            cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        let worker = state
            .rtsp_worker
            .lock()
            .map_err(|_| AppError::rtsp_connect_failed())?
            .take();
        let failed = worker.is_some_and(|worker| worker.join().is_err());
        if let Ok(mut cancel) = state.rtsp_cancel.lock() {
            *cancel = None;
        }
        *state
            .rtsp_running
            .lock()
            .map_err(|_| AppError::rtsp_connect_failed())? = false;
        if failed {
            return Err(AppError::rtsp_connect_failed());
        }
        Ok(())
    }
    #[tauri::command]
    pub fn get_preview_frame(state: State<'_, AppState>) -> Result<Option<String>, AppError> {
        state
            .rtsp_status
            .lock()
            .map(|v| v.preview.clone())
            .map_err(|_| AppError::rtsp_connect_failed())
    }
    #[tauri::command]
    pub fn start_livelink(port: Option<u16>, state: State<'_, AppState>) -> Result<(), AppError> {
        let _control = state
            .livelink_control
            .lock()
            .map_err(|_| AppError::livelink_no_data())?;
        let finished_worker = {
            let mut slot = state
                .livelink_worker
                .lock()
                .map_err(|_| AppError::livelink_no_data())?;
            if slot.as_ref().is_some_and(|worker| !worker.is_finished()) {
                return Err(AppError::livelink_no_data());
            }
            slot.take()
        };
        if let Some(worker) = finished_worker {
            let _ = worker.join();
        }
        if state
            .livelink_cancel
            .lock()
            .map_err(|_| AppError::livelink_no_data())?
            .is_some()
        {
            return Ok(());
        }
        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let selected_port = port.unwrap_or(
            state
                .settings
                .lock()
                .map_err(|_| AppError::settings("設定ロックを取得できません。"))?
                .livelink_port,
        );
        if selected_port == 0 {
            return Err(AppError::settings(
                "Live Link受信ポートは1〜65535で指定してください。",
            ));
        }
        let mut listener = match livelink::LiveLinkListener::bind(selected_port) {
            Ok(listener) => listener,
            Err(error) => {
                if let Ok(mut status) = state.livelink_status.lock() {
                    status.port_in_use = error.code == "LiveLinkPortInUse";
                    status.listener_error = Some(error.code.clone());
                    status.state = error.code.clone();
                }
                return Err(error);
            }
        };
        let live_status = state.livelink_status.clone();
        let settings = state.settings.clone();
        let avatar = state.avatar.clone();
        let recording = state.calibration_recording.clone();
        let observed = state.calibration_observed.clone();
        let worker_cancel = cancel.clone();
        let cancel_slot = state.livelink_cancel.clone();
        *cancel_slot
            .lock()
            .map_err(|_| AppError::livelink_no_data())? = Some(cancel.clone());
        let handle = std::thread::spawn(move || {
            let mut count = 0u64;
            let mut window = std::time::Instant::now();
            let mut processor = unified::ExpressionProcessor::default();
            let sender = std::net::UdpSocket::bind("0.0.0.0:0").ok();
            if let Ok(mut value) = live_status.lock() {
                value.running = true;
                value.port_in_use = false;
                value.listener_error = None;
                value.no_data = false;
                value.state = "受信待機中".into();
            }
            while !worker_cancel.load(std::sync::atomic::Ordering::Relaxed) {
                match listener.receive() {
                    Ok(Some(mut frame)) => {
                        frame.blendshapes.truncate(61);
                        count += 1;
                        let current = settings.lock().map(|value| value.clone());
                        if let Ok(current) = current {
                            processor.smoothing = current.smoothing;
                            processor.gains = current.expression_gains.clone();
                            processor.calibration = current.calibration.clone();
                            let values = processor.process(&frame.blendshapes);
                            if recording.load(std::sync::atomic::Ordering::Relaxed) {
                                for (index, name) in unified::ARKIT_NAMES.iter().enumerate() {
                                    let Some(value) = frame.blendshapes.get(index) else {
                                        continue;
                                    };
                                    if let Ok(mut ranges) = observed.lock() {
                                        ranges
                                            .entry((*name).to_string())
                                            .and_modify(|range| {
                                                range.0 = range.0.min(*value);
                                                range.1 = range.1.max(*value);
                                            })
                                            .or_insert((*value, *value));
                                    }
                                }
                                for (offset, name) in unified::HEAD_EYE_NAMES.iter().enumerate() {
                                    let Some(value) = frame.blendshapes.get(offset + 52) else {
                                        continue;
                                    };
                                    if let Ok(mut ranges) = observed.lock() {
                                        ranges
                                            .entry((*name).to_string())
                                            .and_modify(|range| {
                                                range.0 = range.0.min(*value);
                                                range.1 = range.1.max(*value);
                                            })
                                            .or_insert((*value, *value));
                                    }
                                }
                            }
                            let params =
                                avatar.lock().map(|value| value.clone()).unwrap_or_default();
                            let result = sender
                                .as_ref()
                                .ok_or_else(AppError::osc_send_failed)
                                .and_then(|socket| {
                                    osc::send_on(
                                        socket,
                                        &current.vrchat_osc_host,
                                        current.vrchat_osc_port,
                                        &values,
                                        &params,
                                    )
                                });
                            if let Ok(mut status) = live_status.lock() {
                                status.sending_parameter_count =
                                    result.as_ref().copied().unwrap_or(0);
                                status.send_error = result.err().map(|error| error.code);
                                status.listener_error = None;
                                status.latest = Some(frame);
                                status.last_received_ms = Some(
                                    std::time::SystemTime::now()
                                        .duration_since(std::time::UNIX_EPOCH)
                                        .map_or(0, |duration| duration.as_millis()),
                                );
                                status.no_data = false;
                                status.state = "受信中".into();
                            }
                        }
                        if window.elapsed() >= std::time::Duration::from_secs(1) {
                            if let Ok(mut status) = live_status.lock() {
                                status.fps = count as f32 / window.elapsed().as_secs_f32();
                            }
                            count = 0;
                            window = std::time::Instant::now();
                        }
                    }
                    Ok(None) => {}
                    Err(error) => {
                        if let Ok(mut status) = live_status.lock() {
                            status.no_data = error.code == "LiveLinkNoData";
                            if status.no_data {
                                status.fps = 0.0;
                                status.state = "データ未受信".into();
                            } else {
                                status.listener_error = Some(error.code.clone());
                                status.state = "受信エラー".into();
                            }
                        }
                        if error.code != "LiveLinkNoData" {
                            std::thread::sleep(std::time::Duration::from_millis(100));
                        }
                    }
                }
                if let Ok(mut status) = live_status.lock() {
                    status.invalid_packets = listener.invalid_packets();
                }
            }
            if let (Some(socket), Ok(current), Ok(params)) = (
                sender.as_ref(),
                settings.lock().map(|value| value.clone()),
                avatar.lock().map(|value| value.clone()),
            ) {
                let neutral = unified::ExpressionProcessor::default().process(&[0.0; 61]);
                let _ = osc::send_on(
                    socket,
                    &current.vrchat_osc_host,
                    current.vrchat_osc_port,
                    &neutral,
                    &params,
                );
            }
            if let Ok(mut status) = live_status.lock() {
                status.running = false;
                status.fps = 0.0;
                status.sending_parameter_count = 0;
                status.state = "停止中".into();
            }
            if let Ok(mut current) = cancel_slot.lock() {
                *current = None;
            }
        });
        *state
            .livelink_worker
            .lock()
            .map_err(|_| AppError::livelink_no_data())? = Some(handle);
        Ok(())
    }
    #[tauri::command]
    pub fn stop_livelink(state: State<'_, AppState>) -> Result<(), AppError> {
        let _control = state
            .livelink_control
            .lock()
            .map_err(|_| AppError::livelink_no_data())?;
        if let Some(cancel) = state
            .livelink_cancel
            .lock()
            .map_err(|_| AppError::livelink_no_data())?
            .as_ref()
            .cloned()
        {
            cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        let worker = state
            .livelink_worker
            .lock()
            .map_err(|_| AppError::livelink_no_data())?
            .take();
        let failed = worker.is_some_and(|worker| worker.join().is_err());
        if let Ok(mut cancel) = state.livelink_cancel.lock() {
            *cancel = None;
        }
        if failed {
            return Err(AppError::livelink_no_data());
        }
        Ok(())
    }
    #[tauri::command]
    pub async fn refresh_oscquery(state: State<'_, AppState>) -> Result<usize, AppError> {
        let avatar = state.avatar.clone();
        let osc_status = state.osc_status.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let endpoints = osc::discover_oscquery()?;
            let mut found = unified::AvatarParameterSet::default();
            for endpoint in endpoints {
                if let Ok(parameters) = osc::fetch_avatar_parameters(&endpoint) {
                    if parameters.parameters.is_empty() {
                        continue;
                    }
                    found = parameters;
                    break;
                }
            }
            let count = found.parameters.len();
            *avatar.lock().map_err(|_| AppError::osc_disabled())? = found;
            if count == 0 {
                if let Ok(mut status) = osc_status.lock() {
                    *status = Some("OscDisabledOrNoResponse".into());
                }
                Err(AppError::osc_disabled())
            } else {
                if let Ok(mut status) = osc_status.lock() {
                    *status = None;
                }
                Ok(count)
            }
        })
        .await
        .map_err(|_| AppError::osc_disabled())?
    }
    #[tauri::command]
    pub fn calibrate_neutral(state: State<'_, AppState>) -> Result<(), AppError> {
        let frame = state
            .livelink_status
            .lock()
            .map_err(|_| AppError::livelink_no_data())?
            .latest
            .clone()
            .ok_or_else(AppError::livelink_no_data)?;
        let mut value = state
            .settings
            .lock()
            .map_err(|_| AppError::settings("設定ロックを取得できません。"))?;
        let mut values = std::collections::BTreeMap::new();
        for (index, name) in unified::ARKIT_NAMES.iter().enumerate() {
            if let Some(raw) = frame.blendshapes.get(index) {
                values.insert((*name).to_string(), *raw);
            }
        }
        for (offset, name) in unified::HEAD_EYE_NAMES.iter().enumerate() {
            let index = offset + 52;
            if let Some(raw) = frame.blendshapes.get(index) {
                values.insert((*name).into(), *raw);
            }
        }
        for (name, raw) in values {
            let (min, max) = if unified::HEAD_EYE_NAMES.contains(&name.as_str()) {
                (-1.0, 1.0)
            } else {
                (0.0, 1.0)
            };
            let calibration = value
                .calibration
                .entry(name)
                .or_insert(settings::Calibration {
                    neutral: raw,
                    min,
                    max,
                });
            calibration.neutral = raw;
            calibration.min = calibration.min.min(raw);
            calibration.max = calibration.max.max(raw);
        }
        settings::save(&value)
    }
    #[tauri::command]
    pub fn set_calibration_recording(
        enabled: bool,
        state: State<'_, AppState>,
    ) -> Result<(), AppError> {
        if enabled {
            state
                .calibration_observed
                .lock()
                .map_err(|_| AppError::settings("キャリブレーション範囲を取得できません。"))?
                .clear();
        }
        state
            .calibration_recording
            .store(enabled, std::sync::atomic::Ordering::Relaxed);
        if !enabled {
            let observed = state
                .calibration_observed
                .lock()
                .map_err(|_| AppError::settings("キャリブレーション範囲を取得できません。"))?
                .clone();
            let mut value = state
                .settings
                .lock()
                .map_err(|_| AppError::settings("設定ロックを取得できません。"))?;
            for (name, (min, max)) in observed {
                if max - min >= 0.02 {
                    let is_head_or_eye = unified::HEAD_EYE_NAMES.contains(&name.as_str());
                    let calibration = calibration_from_recording(
                        value.calibration.get(&name),
                        min,
                        max,
                        is_head_or_eye,
                    );
                    value.calibration.insert(name, calibration);
                }
            }
            settings::save(&value)?;
        }
        Ok(())
    }
    #[tauri::command]
    pub fn calibrate_reset(state: State<'_, AppState>) -> Result<(), AppError> {
        let mut value = state
            .settings
            .lock()
            .map_err(|_| AppError::settings("設定ロックを取得できません。"))?;
        value.calibration.clear();
        state
            .calibration_recording
            .store(false, std::sync::atomic::Ordering::Relaxed);
        settings::save(&value)
    }
    #[tauri::command]
    pub fn get_local_ip() -> Result<String, AppError> {
        let socket = std::net::UdpSocket::bind("0.0.0.0:0").map_err(|_| AppError::local_ip())?;
        socket
            .connect("8.8.8.8:80")
            .map_err(|_| AppError::local_ip())?;
        socket
            .local_addr()
            .map(|a| a.ip().to_string())
            .map_err(|_| AppError::local_ip())
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
#[cfg(feature = "desktop")]
pub fn run() {
    use tauri::Manager;
    let loaded = settings::load();
    let (initial, settings_error) = match loaded {
        Ok(value) => (value, None),
        Err(error) => (settings::AppSettings::default(), Some(error.cause)),
    };
    let state = AppState {
        settings: std::sync::Arc::new(Mutex::new(initial)),
        settings_error: std::sync::Arc::new(Mutex::new(settings_error)),
        ..Default::default()
    };
    let avatar = state.avatar.clone();
    let osc_status = state.osc_status.clone();
    let avatar_change_error = state.avatar_change_error.clone();
    let shutdown = state.shutdown.clone();
    let avatar_watcher = std::thread::spawn(move || {
        let socket = osc::watch_avatar_change(9001).ok();
        if socket.is_none() {
            if let Ok(mut status) = avatar_change_error.lock() {
                *status = Some("AvatarChangePortUnavailable".into());
            }
        }
        let mut buffer = [0u8; 2048];
        let mut last_scan = std::time::Instant::now() - std::time::Duration::from_secs(10);
        let mut failed_scans = 0u8;
        while !shutdown.load(std::sync::atomic::Ordering::Relaxed) {
            let changed = socket
                .as_ref()
                .and_then(|socket| socket.recv_from(&mut buffer).ok())
                .map(|(size, _)| osc::is_avatar_change(&buffer[..size]))
                .unwrap_or(false);
            if changed {
                if let Ok(mut current) = avatar.lock() {
                    *current = unified::AvatarParameterSet::default();
                }
                failed_scans = 0;
            }
            if changed || last_scan.elapsed() >= std::time::Duration::from_secs(10) {
                let result = osc::discover_oscquery().and_then(|endpoints| {
                    let mut found_avatar = None;
                    for endpoint in endpoints {
                        if let Ok(found) = osc::fetch_avatar_parameters(&endpoint) {
                            if !found.parameters.is_empty() {
                                found_avatar = Some(found);
                                break;
                            }
                        }
                    }
                    match found_avatar {
                        Some(found) => {
                            *avatar.lock().map_err(|_| AppError::osc_disabled())? = found;
                            Ok(())
                        }
                        None => Err(AppError::osc_disabled()),
                    }
                });
                if result.is_ok() {
                    failed_scans = 0;
                } else {
                    failed_scans = failed_scans.saturating_add(1);
                    if failed_scans >= 3 {
                        if let Ok(mut current) = avatar.lock() {
                            *current = unified::AvatarParameterSet::default();
                        }
                    }
                }
                if let Ok(mut status) = osc_status.lock() {
                    *status = result.err().map(|error| error.code);
                }
                last_scan = std::time::Instant::now();
            }
            for _ in 0..10 {
                if shutdown.load(std::sync::atomic::Ordering::Relaxed) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
    });
    if let Ok(mut watcher) = state.avatar_watcher.lock() {
        *watcher = Some(avatar_watcher);
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage(AppState { ..state })
        .invoke_handler(tauri::generate_handler![
            commands::get_status,
            commands::get_settings,
            commands::save_settings,
            commands::start_rtsp,
            commands::stop_rtsp,
            commands::get_preview_frame,
            commands::start_livelink,
            commands::stop_livelink,
            commands::refresh_oscquery,
            commands::calibrate_neutral,
            commands::set_calibration_recording,
            commands::calibrate_reset,
            commands::get_local_ip
        ])
        .build(tauri::generate_context!())
        .map(|app| {
            app.run(|app_handle, event| {
                if matches!(event, tauri::RunEvent::Exit) {
                    if let Some(state) = app_handle.try_state::<AppState>() {
                        state
                            .shutdown
                            .store(true, std::sync::atomic::Ordering::Relaxed);
                        if let Ok(cancel) = state.rtsp_cancel.lock() {
                            if let Some(cancel) = cancel.as_ref() {
                                cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                            }
                        }
                        if let Ok(cancel) = state.livelink_cancel.lock() {
                            if let Some(cancel) = cancel.as_ref() {
                                cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                            }
                        }
                        if let Ok(mut worker) = state.rtsp_worker.lock() {
                            if let Some(worker) = worker.take() {
                                let _ = worker.join();
                            }
                        }
                        if let Ok(mut worker) = state.livelink_worker.lock() {
                            if let Some(worker) = worker.take() {
                                let _ = worker.join();
                            }
                        }
                        if let Ok(mut worker) = state.avatar_watcher.lock() {
                            if let Some(worker) = worker.take() {
                                let _ = worker.join();
                            }
                        }
                    }
                }
            });
        })
        .unwrap_or_else(|error| {
            report_startup_error(&format!("EasyFT起動に失敗しました: {error}"))
        });
}

#[cfg(feature = "desktop")]
fn report_startup_error(message: &str) {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
        let body = std::ffi::OsStr::new(message)
            .encode_wide()
            .chain(Some(0))
            .collect::<Vec<_>>();
        let title = std::ffi::OsStr::new("EasyFT")
            .encode_wide()
            .chain(Some(0))
            .collect::<Vec<_>>();
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                body.as_ptr(),
                title.as_ptr(),
                MB_OK | MB_ICONERROR,
            );
        }
    }
    #[cfg(not(windows))]
    eprintln!("{message}");
}
