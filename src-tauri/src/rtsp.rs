use crate::error::AppError;
use base64::Engine;
use image::ImageEncoder;
use serde::Serialize;
use url::Url;

pub fn validate_url(value: &str) -> Result<(), AppError> {
    let parsed = Url::parse(value).map_err(|_| AppError::rtsp_invalid_url())?;
    if !matches!(parsed.scheme(), "rtsp" | "rtsps") || parsed.host_str().is_none() {
        return Err(AppError::rtsp_invalid_url());
    }
    Ok(())
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct RtspStatus {
    pub running: bool,
    pub fps: f32,
    pub preview: Option<String>,
    pub error: Option<String>,
}

#[cfg(windows)]
struct ChildCleanup {
    child: std::process::Child,
    workers: Vec<std::thread::JoinHandle<()>>,
}

#[cfg(windows)]
impl ChildCleanup {
    fn new(child: std::process::Child) -> Self {
        Self {
            child,
            workers: Vec::new(),
        }
    }

    fn join_workers(&mut self) {
        for worker in self.workers.drain(..) {
            let _ = worker.join();
        }
    }
}

#[cfg(windows)]
impl Drop for ChildCleanup {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        self.join_workers();
    }
}

pub fn preview_data_url(frame: &[u8], width: u32, height: u32) -> Result<String, AppError> {
    let source = image::RgbImage::from_raw(width, height, frame.to_vec())
        .ok_or_else(AppError::rtsp_connect_failed)?;
    let scaled = image::imageops::thumbnail(&source, 640, 360);
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 75)
        .write_image(
            scaled.as_raw(),
            scaled.width(),
            scaled.height(),
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|_| AppError::rtsp_connect_failed())?;
    Ok(format!(
        "data:image/jpeg;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(jpeg)
    ))
}

pub fn transform_rgb(
    frame: &[u8],
    width: usize,
    height: usize,
    rotation: &str,
    flip: bool,
) -> Result<(Vec<u8>, usize, usize), AppError> {
    if width == 0 || height == 0 || frame.len() != width.saturating_mul(height).saturating_mul(3) {
        return Err(AppError::rtsp_connect_failed());
    }
    let turns = match rotation {
        "rotate_90" => 1,
        "rotate_180" => 2,
        "rotate_270" => 3,
        "none" | "rotate_0" => 0,
        _ => return Err(AppError::rtsp_invalid_url()),
    };
    let (ow, oh) = if turns % 2 == 1 {
        (height, width)
    } else {
        (width, height)
    };
    let mut out = vec![0; frame.len()];
    for y in 0..height {
        for x in 0..width {
            let (rx, ry) = match turns {
                1 => (height - 1 - y, x),
                2 => (width - 1 - x, height - 1 - y),
                3 => (y, width - 1 - x),
                _ => (x, y),
            };
            let dx = if flip { ow - 1 - rx } else { rx };
            let src = (y * width + x) * 3;
            let dst = (ry * ow + dx) * 3;
            out[dst..dst + 3].copy_from_slice(&frame[src..src + 3]);
        }
    }
    Ok((out, ow, oh))
}

#[cfg(windows)]
pub fn platform_unavailable() -> Result<(), AppError> {
    Ok(())
}
#[cfg(not(windows))]
pub fn platform_unavailable() -> Result<(), AppError> {
    Err(AppError::virtualcam_not_registered())
}

#[cfg(windows)]
pub fn run(
    url: String,
    ffmpeg_path: std::path::PathBuf,
    low_latency: bool,
    rotation: std::sync::Arc<std::sync::Mutex<String>>,
    flip: std::sync::Arc<std::sync::atomic::AtomicBool>,
    cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    status: std::sync::Arc<std::sync::Mutex<RtspStatus>>,
) -> Result<(), AppError> {
    use std::{
        io::Read,
        os::windows::process::CommandExt,
        process::{Command, Stdio},
        thread,
        time::{Duration, Instant},
    };
    use virtualcam::{Camera, PixelFormat, VirtualCamError};
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    let probe_path = ffmpeg_path.with_file_name("ffprobe.exe");
    let probe = Command::new(if probe_path.is_file() {
        probe_path.as_os_str()
    } else {
        std::ffi::OsStr::new("ffprobe")
    })
    .args([
        "-v",
        "error",
        "-rtsp_transport",
        "tcp",
        "-select_streams",
        "v:0",
        "-show_entries",
        "stream=width,height",
        "-of",
        "csv=p=0",
        &url,
    ])
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .creation_flags(CREATE_NO_WINDOW)
    .spawn()
    .map_err(|_| AppError::ffmpeg_not_found())?;
    let start = Instant::now();
    let mut probe = ChildCleanup::new(probe);
    loop {
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            let _ = probe.child.kill();
            return Ok(());
        }
        if probe
            .child
            .try_wait()
            .map_err(|_| AppError::rtsp_connect_failed())?
            .is_some()
        {
            break;
        }
        if start.elapsed() >= Duration::from_secs(15) {
            let _ = probe.child.kill();
            return Err(AppError::rtsp_connect_failed());
        }
        thread::sleep(Duration::from_millis(50));
    }
    let mut output = String::new();
    if let Some(mut stdout) = probe.child.stdout.take() {
        stdout
            .read_to_string(&mut output)
            .map_err(|_| AppError::rtsp_connect_failed())?;
    }
    if !probe
        .child
        .wait()
        .map_err(|_| AppError::rtsp_connect_failed())?
        .success()
    {
        return Err(AppError::rtsp_connect_failed());
    }
    let dimensions = output.trim().split(',').collect::<Vec<_>>();
    let width = dimensions
        .first()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|v| *v > 0)
        .ok_or_else(AppError::rtsp_connect_failed)?;
    let height = dimensions
        .get(1)
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|v| *v > 0)
        .ok_or_else(AppError::rtsp_connect_failed)?;
    let mut args = vec![
        "-rtsp_transport",
        "tcp",
        "-i",
        &url,
        "-an",
        "-sn",
        "-dn",
        "-nostats",
        "-loglevel",
        "warning",
        "-f",
        "rawvideo",
        "-pix_fmt",
        "rgb24",
        "-",
    ];
    if low_latency {
        args.splice(
            0..0,
            [
                "-fflags",
                "nobuffer",
                "-flags",
                "low_delay",
                "-analyzeduration",
                "500000",
                "-probesize",
                "500000",
                "-max_delay",
                "0",
                "-avioflags",
                "direct",
            ],
        );
    }
    let child = Command::new(if ffmpeg_path.is_file() {
        ffmpeg_path.as_os_str()
    } else {
        std::ffi::OsStr::new("ffmpeg")
    })
    .args(args)
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .creation_flags(CREATE_NO_WINDOW)
    .spawn()
    .map_err(|_| AppError::ffmpeg_not_found())?;
    let mut child = ChildCleanup::new(child);
    let mut stdout = child
        .child
        .stdout
        .take()
        .ok_or_else(AppError::ffmpeg_crashed)?;
    let stderr = child
        .child
        .stderr
        .take()
        .ok_or_else(AppError::ffmpeg_crashed)?;
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    let error_reader = thread::spawn(move || {
        let mut recent = std::collections::VecDeque::with_capacity(32);
        for line in std::io::BufRead::lines(std::io::BufReader::new(stderr))
            .map_while(std::result::Result::ok)
        {
            if recent.len() == 32 {
                recent.pop_front();
            }
            recent.push_back(line);
        }
        let _ = tx.send(recent.into_iter().collect::<Vec<_>>().join("\n"));
    });
    child.workers.push(error_reader);
    let mut camera: Option<Camera> = None;
    let mut count = 0u64;
    let mut fps_start = Instant::now();
    let frame_size = width
        .checked_mul(height)
        .and_then(|v| v.checked_mul(3))
        .ok_or_else(AppError::rtsp_connect_failed)?;
    let (frame_tx, frame_rx) = std::sync::mpsc::sync_channel(1);
    let frame_reader = thread::spawn(move || loop {
        let mut data = vec![0u8; frame_size];
        if stdout.read_exact(&mut data).is_err() || frame_tx.send(data).is_err() {
            break;
        }
    });
    child.workers.push(frame_reader);
    let mut frame = vec![0u8; frame_size];
    let mut last_frame = Instant::now();
    loop {
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            let _ = child.child.kill();
            break;
        }
        match frame_rx.recv_timeout(Duration::from_millis(250)) {
            Ok(data) => {
                frame = data;
                last_frame = Instant::now();
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout)
                if last_frame.elapsed() < Duration::from_secs(8) =>
            {
                continue
            }
            Err(_) => {
                drop(frame_rx);
                let _ = child.child.kill();
                let _ = child.child.wait();
                child.join_workers();
                let details = rx.try_recv().unwrap_or_default();
                return Err(AppError::new(
                    "FfmpegCrashed",
                    "FFmpegが停止しました",
                    &format!("映像を8秒間受信できませんでした。{}", details.trim()),
                    "RTSP URL、ネットワーク、FFmpegログを確認してください。",
                ));
            }
        }
        let rotation_name = rotation
            .lock()
            .map(|v| v.clone())
            .unwrap_or_else(|_| "none".into());
        let is_flip = flip.load(std::sync::atomic::Ordering::Relaxed);
        let (transformed, out_w, out_h) =
            transform_rgb(&frame, width, height, &rotation_name, is_flip)?;
        if camera
            .as_ref()
            .map(|c| (c.width() as usize, c.height() as usize))
            != Some((out_w, out_h))
        {
            drop(camera.take());
            thread::sleep(Duration::from_millis(150));
            camera = Some(
                Camera::builder(out_w as u32, out_h as u32, 30.0)
                    .format(PixelFormat::RGB)
                    .build()
                    .map_err(|error| match error {
                        VirtualCamError::DeviceInUse(_) => AppError::virtualcam_in_use(),
                        _ => AppError::virtualcam_not_registered(),
                    })?,
            );
        }
        if let Some(cam) = camera.as_mut() {
            cam.send(&transformed).map_err(|error| match error {
                VirtualCamError::DeviceInUse(_) => AppError::virtualcam_in_use(),
                _ => AppError::virtualcam_not_registered(),
            })?;
            cam.sleep_until_next_frame();
        }
        count += 1;
        if count.is_multiple_of(15) {
            if let Ok(preview) = preview_data_url(&transformed, out_w as u32, out_h as u32) {
                if let Ok(mut s) = status.lock() {
                    s.preview = Some(preview);
                    s.running = true;
                    s.error = None;
                }
            }
        }
        if fps_start.elapsed() >= Duration::from_secs(1) {
            if let Ok(mut s) = status.lock() {
                s.fps = count as f32 / fps_start.elapsed().as_secs_f32();
            }
            count = 0;
            fps_start = Instant::now();
        }
    }
    if let Ok(mut s) = status.lock() {
        s.running = false;
        s.fps = 0.0;
        s.preview = None;
    }
    drop(frame_rx);
    let _ = child.child.wait();
    child.join_workers();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rotates_rectangular_frame() {
        let input = [
            1, 0, 0, 2, 0, 0, 3, 0, 0, 4, 0, 0, 5, 0, 0, 6, 0, 0, 7, 0, 0, 8, 0, 0,
        ];
        for (rotation, expected) in [
            ("none", vec![1, 2, 3, 4, 5, 6, 7, 8]),
            ("rotate_90", vec![5, 1, 6, 2, 7, 3, 8, 4]),
            ("rotate_180", vec![8, 7, 6, 5, 4, 3, 2, 1]),
            ("rotate_270", vec![4, 8, 3, 7, 2, 6, 1, 5]),
        ] {
            let (out, _, _) = transform_rgb(&input, 4, 2, rotation, false).unwrap_or_default();
            assert_eq!(out.iter().step_by(3).copied().collect::<Vec<_>>(), expected);
        }
    }
    #[test]
    fn flips_rows_horizontally() {
        let input = [1, 0, 0, 2, 0, 0, 3, 0, 0, 4, 0, 0];
        let (out, _, _) = transform_rgb(&input, 2, 2, "none", true).unwrap_or_default();
        assert_eq!(
            out.iter().step_by(3).copied().collect::<Vec<_>>(),
            vec![2, 1, 4, 3]
        );
    }
    #[test]
    fn validates_rtsp_urls() {
        assert!(validate_url("rtsp://camera.local/live").is_ok());
        assert!(validate_url("https://camera.local/live").is_err());
        assert!(validate_url("rtsp:///live").is_err());
    }
}
