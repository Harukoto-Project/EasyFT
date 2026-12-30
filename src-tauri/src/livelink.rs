use crate::error::AppError;
use serde::Serialize;
use std::{
    net::UdpSocket,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Debug, Default, Serialize)]
pub struct LiveLinkStatus {
    pub running: bool,
    pub fps: f32,
    pub last_received_ms: Option<u128>,
    pub latest: Option<LiveLinkFrame>,
    pub no_data: bool,
    pub port_in_use: bool,
    pub sending_parameter_count: usize,
    pub state: String,
    pub invalid_packets: u64,
    pub send_error: Option<String>,
    pub listener_error: Option<String>,
}

pub fn spawn_listener(
    port: u16,
    cancel: Arc<AtomicBool>,
    status: Arc<Mutex<LiveLinkStatus>>,
) -> Result<thread::JoinHandle<()>, AppError> {
    let mut listener = LiveLinkListener::bind(port)?;
    Ok(thread::spawn(move || {
        let start = Instant::now();
        let mut count = 0u64;
        let mut window = Instant::now();
        if let Ok(mut state) = status.lock() {
            state.running = true;
            state.no_data = false;
            state.state = "受信待機中".into();
        }
        while !cancel.load(Ordering::Relaxed) {
            match listener.receive() {
                Ok(Some(mut frame)) => {
                    frame.blendshapes.truncate(61);
                    count += 1;
                    if let Ok(mut state) = status.lock() {
                        state.latest = Some(frame);
                        state.last_received_ms = Some(start.elapsed().as_millis());
                        state.no_data = false;
                        state.state = "受信中".into();
                    }
                    if window.elapsed() >= Duration::from_secs(1) {
                        if let Ok(mut state) = status.lock() {
                            state.fps = count as f32 / window.elapsed().as_secs_f32();
                        }
                        count = 0;
                        window = Instant::now();
                    }
                }
                Ok(None) => {}
                Err(_) => {
                    if let Ok(mut state) = status.lock() {
                        if listener
                            .last_data
                            .map(|v| v.elapsed() >= Duration::from_secs(3))
                            .unwrap_or(listener.started.elapsed() >= Duration::from_secs(3))
                        {
                            state.no_data = true;
                            state.fps = 0.0;
                            state.state = "データ未受信".into();
                        }
                    }
                }
            }
        }
        if let Ok(mut state) = status.lock() {
            state.running = false;
            state.fps = 0.0;
            state.sending_parameter_count = 0;
            state.state = "停止中".into();
        }
    }))
}

#[derive(Clone, Debug, Serialize)]
pub struct LiveLinkFrame {
    pub version: u8,
    pub device_id: String,
    pub subject_name: String,
    pub frame: i32,
    pub subframe: i32,
    pub fps: i32,
    pub denominator: i32,
    pub blendshapes: Vec<f32>,
}

pub fn parse_livelink_packet(data: &[u8]) -> Result<LiveLinkFrame, AppError> {
    let mut pos = 0;
    fn take<'a>(data: &'a [u8], pos: &mut usize, len: usize) -> Option<&'a [u8]> {
        let end = pos.checked_add(len)?;
        let part = data.get(*pos..end)?;
        *pos = end;
        Some(part)
    }
    fn string(data: &[u8], pos: &mut usize) -> Option<String> {
        let raw_len: [u8; 4] = take(data, pos, 4)?.try_into().ok()?;
        let len = u32::from_be_bytes(raw_len) as usize;
        if len > 1024 {
            return None;
        }
        String::from_utf8(take(data, pos, len)?.to_vec()).ok()
    }
    fn i32v(data: &[u8], pos: &mut usize) -> Option<i32> {
        Some(i32::from_be_bytes(take(data, pos, 4)?.try_into().ok()?))
    }
    let version = *take(data, &mut pos, 1)
        .ok_or_else(AppError::livelink_no_data)?
        .first()
        .ok_or_else(AppError::livelink_no_data)?;
    if version != 6 {
        return Err(AppError::livelink_no_data());
    }
    let device_id = string(data, &mut pos).ok_or_else(AppError::livelink_no_data)?;
    let subject_name = string(data, &mut pos).ok_or_else(AppError::livelink_no_data)?;
    let frame = i32v(data, &mut pos).ok_or_else(AppError::livelink_no_data)?;
    let subframe = i32v(data, &mut pos).ok_or_else(AppError::livelink_no_data)?;
    let fps = i32v(data, &mut pos).ok_or_else(AppError::livelink_no_data)?;
    let denominator = i32v(data, &mut pos).ok_or_else(AppError::livelink_no_data)?;
    let count = *take(data, &mut pos, 1)
        .ok_or_else(AppError::livelink_no_data)?
        .first()
        .ok_or_else(AppError::livelink_no_data)? as usize;
    if count != 61 {
        return Err(AppError::livelink_no_data());
    }
    let mut blendshapes = Vec::with_capacity(count);
    for _ in 0..count {
        let bytes: [u8; 4] = take(data, &mut pos, 4)
            .and_then(|x| x.try_into().ok())
            .ok_or_else(AppError::livelink_no_data)?;
        let value = f32::from_be_bytes(bytes);
        if !value.is_finite() {
            return Err(AppError::livelink_no_data());
        }
        blendshapes.push(value);
    }
    if pos != data.len() {
        return Err(AppError::livelink_no_data());
    }
    Ok(LiveLinkFrame {
        version,
        device_id,
        subject_name,
        frame,
        subframe,
        fps,
        denominator,
        blendshapes,
    })
}

pub struct LiveLinkListener {
    socket: UdpSocket,
    sender: Option<std::net::SocketAddr>,
    last_data: Option<Instant>,
    received: u64,
    started: Instant,
    invalid_packets: u64,
}
impl LiveLinkListener {
    pub fn bind(port: u16) -> Result<Self, AppError> {
        let socket = UdpSocket::bind(("0.0.0.0", port)).map_err(|error| {
            if error.kind() == std::io::ErrorKind::AddrInUse {
                AppError::livelink_port_in_use()
            } else {
                AppError::livelink_socket_error(&error.to_string())
            }
        })?;
        let _ = socket.set_read_timeout(Some(Duration::from_millis(250)));
        Ok(Self {
            socket,
            sender: None,
            last_data: None,
            received: 0,
            started: Instant::now(),
            invalid_packets: 0,
        })
    }
    pub fn receive(&mut self) -> Result<Option<LiveLinkFrame>, AppError> {
        let mut buf = [0u8; 4096];
        match self.socket.recv_from(&mut buf) {
            Ok((size, sender)) => {
                if self
                    .sender
                    .is_some_and(|allowed| allowed.ip() != sender.ip())
                {
                    return Ok(None);
                }
                let parsed = match parse_livelink_packet(&buf[..size]) {
                    Ok(value) => value,
                    Err(_) => {
                        self.invalid_packets += 1;
                        return Ok(None);
                    }
                };
                if self.sender.is_none() {
                    self.sender = Some(sender);
                }
                self.last_data = Some(Instant::now());
                self.received += 1;
                Ok(Some(parsed))
            }
            Err(e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                if self
                    .last_data
                    .map(|t| t.elapsed() > Duration::from_secs(3))
                    .unwrap_or(self.started.elapsed() > Duration::from_secs(3))
                {
                    Err(AppError::livelink_no_data())
                } else {
                    Ok(None)
                }
            }
            Err(error) => Err(AppError::livelink_socket_error(&error.to_string())),
        }
    }
    pub fn fps(&self) -> f32 {
        self.received as f32 / self.started.elapsed().as_secs_f32().max(0.001)
    }

    pub fn port(&self) -> Result<u16, AppError> {
        self.socket
            .local_addr()
            .map(|address| address.port())
            .map_err(|_| AppError::livelink_no_data())
    }

    pub fn invalid_packets(&self) -> u64 {
        self.invalid_packets
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn packet(count: u8) -> Vec<u8> {
        let mut v = vec![6];
        v.extend(1u32.to_be_bytes());
        v.push(b'd');
        v.extend(1u32.to_be_bytes());
        v.push(b's');
        for n in [2i32, 0, 60, 1] {
            v.extend(n.to_be_bytes());
        }
        v.push(count);
        for n in 0..count {
            v.extend((f32::from(n) / 100.0).to_be_bytes());
        }
        v
    }
    #[test]
    fn parses_61_values() {
        let parsed = parse_livelink_packet(&packet(61));
        assert!(matches!(parsed, Ok(frame) if frame.blendshapes.len() == 61));
    }
    #[test]
    fn rejects_short_and_corrupt_data() {
        assert!(parse_livelink_packet(&[]).is_err());
        assert!(parse_livelink_packet(&packet(51)).is_err());
        assert!(parse_livelink_packet(&packet(61)[..30]).is_err());
    }

    #[test]
    fn rejects_trailing_data_and_unsupported_version() {
        let mut trailing = packet(61);
        trailing.push(0);
        assert!(parse_livelink_packet(&trailing).is_err());
        let mut unsupported = packet(61);
        unsupported[0] = 7;
        assert!(parse_livelink_packet(&unsupported).is_err());
    }
}
