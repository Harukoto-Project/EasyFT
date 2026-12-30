use crate::{
    error::AppError,
    unified::{osc_messages, AvatarParameterSet},
};
use mdns_sd::{ServiceDaemon, ServiceEvent};
use rosc::{encoder, OscPacket};
use std::{collections::BTreeMap, net::UdpSocket, time::Duration};

pub fn send(
    host: &str,
    port: u16,
    values: &BTreeMap<String, f32>,
    avatar: &AvatarParameterSet,
) -> Result<usize, AppError> {
    let socket = UdpSocket::bind("0.0.0.0:0").map_err(|_| AppError::osc_disabled())?;
    let target = format!("{host}:{port}");
    let messages = osc_messages(values, avatar);
    for message in &messages {
        let bytes = encoder::encode(&OscPacket::Message(message.clone()))
            .map_err(|_| AppError::osc_disabled())?;
        socket
            .send_to(&bytes, &target)
            .map_err(|_| AppError::osc_disabled())?;
    }
    Ok(messages.len())
}

pub fn discover_oscquery() -> Result<Vec<String>, AppError> {
    let daemon = ServiceDaemon::new().map_err(|_| AppError::osc_disabled())?;
    let receiver = daemon
        .browse("_oscjson._tcp.local.")
        .map_err(|_| AppError::osc_disabled())?;
    let mut endpoints = Vec::new();
    let deadline = std::time::Instant::now() + Duration::from_secs(3);
    while std::time::Instant::now() < deadline {
        match receiver.recv_timeout(Duration::from_millis(250)) {
            Ok(ServiceEvent::ServiceResolved(info)) => {
                let name = info.get_fullname();
                if name.starts_with("VRChat-Client-") {
                    if let Some(host) = info.get_addresses().iter().next() {
                        endpoints.push(format!("http://{host}:{}", info.get_port()));
                    }
                }
            }
            Ok(_) => {}
            Err(_) => break,
        }
    }
    let _ = daemon.shutdown();
    if endpoints.is_empty() {
        Err(AppError::osc_disabled())
    } else {
        Ok(endpoints)
    }
}

pub fn fetch_avatar_parameters(endpoint: &str) -> Result<AvatarParameterSet, AppError> {
    let url = format!("{}/avatar/parameters", endpoint.trim_end_matches('/'));
    let value: serde_json::Value = reqwest::blocking::Client::new()
        .get(url)
        .timeout(Duration::from_secs(3))
        .send()
        .and_then(|r| r.error_for_status())
        .and_then(|r| r.json())
        .map_err(|_| AppError::osc_disabled())?;
    Ok(crate::unified::parse_oscquery_json(&value))
}

pub fn watch_avatar_change(port: u16) -> Result<UdpSocket, AppError> {
    let socket = UdpSocket::bind(("127.0.0.1", port)).map_err(|_| AppError::osc_disabled())?;
    let _ = socket.set_nonblocking(true);
    Ok(socket)
}

pub fn is_avatar_change(data: &[u8]) -> bool {
    rosc::decoder::decode_udp(data)
        .map(|(_, packet)| match packet {
            OscPacket::Message(message) => message.addr == "/avatar/change",
            OscPacket::Bundle(bundle) => bundle.content.iter().any(|packet| match packet {
                OscPacket::Message(message) => message.addr == "/avatar/change",
                OscPacket::Bundle(_) => false,
            }),
        })
        .unwrap_or(false)
}
