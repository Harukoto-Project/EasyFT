#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

pub mod error;
pub mod livelink;
pub mod osc;
pub mod rtsp;
pub mod settings;
pub mod unified;
pub mod updater;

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
    pub rtsp_status: std::sync::Arc<Mutex<rtsp::RtspStatus>>,
    pub livelink_cancel:
        std::sync::Arc<Mutex<Option<std::sync::Arc<std::sync::atomic::AtomicBool>>>>,
    pub livelink_status: std::sync::Arc<Mutex<livelink::LiveLinkStatus>>,
    pub calibration_recording: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub osc_status: std::sync::Arc<Mutex<Option<String>>>,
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
    pub livelink_state: String,
    pub livelink_error: Option<String>,
    pub send_error: Option<String>,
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
        Status {
            rtsp_running: video.running || state.rtsp_running.lock().map(|v| *v).unwrap_or(false),
            rtsp_error: video.error,
            livelink_running: live.running && !live.no_data,
            livelink_listening: live.running,
            rtsp_fps: video.fps,
            livelink_fps: live.fps,
            osc_available: state
                .avatar
                .lock()
                .map(|v| !v.parameters.is_empty())
                .unwrap_or(false),
            osc_error: state.osc_status.lock().ok().and_then(|v| v.clone()),
            sending_parameter_count: live.sending_parameter_count,
            livelink_state: live.state,
            livelink_error: if live.no_data {
                Some("LiveLinkNoData".into())
            } else if live.port_in_use {
                Some("LiveLinkPortInUse".into())
            } else {
                None
            },
            send_error: live.send_error,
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
        value: settings::AppSettings,
        state: State<'_, AppState>,
    ) -> Result<(), AppError> {
        settings::save(&value)?;
        *state
            .settings
            .lock()
            .map_err(|_| AppError::settings("設定ロックを取得できません。"))? = value;
        Ok(())
    }
    #[tauri::command]
    pub fn start_rtsp(
        url: String,
        app: tauri::AppHandle,
        state: State<'_, AppState>,
    ) -> Result<(), AppError> {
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
        let rotation = std::sync::Arc::new(Mutex::new(settings.rotation));
        let flip =
            std::sync::Arc::new(std::sync::atomic::AtomicBool::new(settings.flip_horizontal));
        let running = state.rtsp_running.clone();
        let cancel_slot = state.rtsp_cancel.clone();
        std::thread::spawn(move || {
            #[cfg(windows)]
            {
                let reconnect = settings.auto_reconnect;
                let mut delay = std::time::Duration::from_secs(1);
                loop {
                    if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                        break;
                    }
                    let result = rtsp::run(
                        url.clone(),
                        bundled_ffmpeg.clone(),
                        settings.low_latency,
                        rotation.clone(),
                        flip.clone(),
                        cancel.clone(),
                        status.clone(),
                    );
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
                    std::thread::sleep(delay);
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
            .rtsp_running
            .lock()
            .map_err(|_| AppError::rtsp_connect_failed())? = true;
        Ok(())
    }
    #[tauri::command]
    pub fn stop_rtsp(state: State<'_, AppState>) -> Result<(), AppError> {
        if let Some(cancel) = state
            .rtsp_cancel
            .lock()
            .map_err(|_| AppError::rtsp_connect_failed())?
            .as_ref()
            .cloned()
        {
            cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        *state
            .rtsp_running
            .lock()
            .map_err(|_| AppError::rtsp_connect_failed())? = false;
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
        let mut listener = match livelink::LiveLinkListener::bind(selected_port) {
            Ok(listener) => listener,
            Err(error) => {
                if let Ok(mut status) = state.livelink_status.lock() {
                    status.port_in_use = true;
                    status.state = "ポート使用中".into();
                }
                return Err(error);
            }
        };
        let live_status = state.livelink_status.clone();
        let settings = state.settings.clone();
        let avatar = state.avatar.clone();
        let recording = state.calibration_recording.clone();
        let worker_cancel = cancel.clone();
        let cancel_slot = state.livelink_cancel.clone();
        *cancel_slot
            .lock()
            .map_err(|_| AppError::livelink_no_data())? = Some(cancel.clone());
        let handle = std::thread::spawn(move || {
            let start = std::time::Instant::now();
            let mut count = 0u64;
            let mut window = std::time::Instant::now();
            let mut processor = unified::ExpressionProcessor::default();
            let sender = std::net::UdpSocket::bind("0.0.0.0:0").ok();
            if let Ok(mut value) = live_status.lock() {
                value.running = true;
                value.port_in_use = false;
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
                                    let calibration = processor
                                        .calibration
                                        .entry((*name).to_string())
                                        .or_insert(settings::Calibration {
                                            neutral: *value,
                                            min: 0.0,
                                            max: 1.0,
                                        });
                                    calibration.min = calibration.min.min(*value);
                                    calibration.max = calibration.max.max(*value);
                                }
                                if let Ok(mut stored) = settings.lock() {
                                    stored.calibration = processor.calibration.clone();
                                }
                            }
                            let params =
                                avatar.lock().map(|value| value.clone()).unwrap_or_default();
                            let result = sender
                                .as_ref()
                                .ok_or_else(AppError::osc_disabled)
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
                                status.latest = Some(frame);
                                status.last_received_ms = Some(start.elapsed().as_millis());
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
                            }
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
        std::thread::spawn(move || {
            let _ = handle.join();
        });
        Ok(())
    }
    #[tauri::command]
    pub fn stop_livelink(state: State<'_, AppState>) -> Result<(), AppError> {
        if let Some(cancel) = state
            .livelink_cancel
            .lock()
            .map_err(|_| AppError::livelink_no_data())?
            .as_ref()
            .cloned()
        {
            cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        Ok(())
    }
    #[tauri::command]
    pub fn refresh_oscquery(state: State<'_, AppState>) -> Result<usize, AppError> {
        let endpoints = osc::discover_oscquery()?;
        let mut found = unified::AvatarParameterSet::default();
        for endpoint in endpoints {
            if let Ok(parameters) = osc::fetch_avatar_parameters(&endpoint) {
                found = parameters;
                break;
            }
        }
        let count = found.parameters.len();
        *state.avatar.lock().map_err(|_| AppError::osc_disabled())? = found;
        if count == 0 {
            if let Ok(mut status) = state.osc_status.lock() {
                *status = Some("OscDisabledOrNoResponse".into());
            }
            Err(AppError::osc_disabled())
        } else {
            if let Ok(mut status) = state.osc_status.lock() {
                *status = None;
            }
            Ok(count)
        }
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
        for (name, index) in [
            ("HeadYaw", 52),
            ("HeadPitch", 53),
            ("HeadRoll", 54),
            ("EyeLeftX", 55),
            ("EyeLeftY", 56),
            ("EyeRightX", 57),
            ("EyeRightY", 58),
            ("EyeLeftZ", 59),
            ("EyeRightZ", 60),
        ] {
            if let Some(raw) = frame.blendshapes.get(index) {
                values.insert(name.into(), *raw);
            }
        }
        for (name, raw) in values {
            let calibration = value
                .calibration
                .entry(name)
                .or_insert(settings::Calibration {
                    neutral: raw,
                    min: 0.0,
                    max: 1.0,
                });
            calibration.neutral = raw;
        }
        settings::save(&value)
    }
    #[tauri::command]
    pub fn set_calibration_recording(
        enabled: bool,
        state: State<'_, AppState>,
    ) -> Result<(), AppError> {
        state
            .calibration_recording
            .store(enabled, std::sync::atomic::Ordering::Relaxed);
        if !enabled {
            let value = state
                .settings
                .lock()
                .map_err(|_| AppError::settings("設定ロックを取得できません。"))?;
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
        let socket =
            std::net::UdpSocket::bind("0.0.0.0:0").map_err(|_| AppError::rtsp_connect_failed())?;
        socket
            .connect("8.8.8.8:80")
            .map_err(|_| AppError::rtsp_connect_failed())?;
        socket
            .local_addr()
            .map(|a| a.ip().to_string())
            .map_err(|_| AppError::rtsp_connect_failed())
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
#[cfg(feature = "desktop")]
pub fn run() {
    let initial = settings::load().unwrap_or_default();
    let state = AppState {
        settings: std::sync::Arc::new(Mutex::new(initial)),
        ..Default::default()
    };
    let avatar = state.avatar.clone();
    let osc_status = state.osc_status.clone();
    std::thread::spawn(move || {
        let socket = osc::watch_avatar_change(9001).ok();
        let mut buffer = [0u8; 2048];
        let mut last_scan = std::time::Instant::now() - std::time::Duration::from_secs(10);
        loop {
            let changed = socket
                .as_ref()
                .and_then(|socket| socket.recv_from(&mut buffer).ok())
                .map(|(size, _)| osc::is_avatar_change(&buffer[..size]))
                .unwrap_or(false);
            if changed || last_scan.elapsed() >= std::time::Duration::from_secs(10) {
                let result = osc::discover_oscquery().and_then(|endpoints| {
                    for endpoint in endpoints {
                        if let Ok(found) = osc::fetch_avatar_parameters(&endpoint) {
                            if !found.parameters.is_empty() {
                                *avatar.lock().map_err(|_| AppError::osc_disabled())? = found;
                                return Ok(());
                            }
                        }
                    }
                    Err(AppError::osc_disabled())
                });
                if let Ok(mut status) = osc_status.lock() {
                    *status = result.err().map(|error| error.code);
                }
                last_scan = std::time::Instant::now();
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    });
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
        .run(tauri::generate_context!())
        .unwrap_or(());
}
