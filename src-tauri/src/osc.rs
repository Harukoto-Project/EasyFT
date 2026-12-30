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
    send_on(&socket, host, port, values, avatar)
}

pub fn send_on(
    socket: &UdpSocket,
    host: &str,
    port: u16,
    values: &BTreeMap<String, f32>,
    avatar: &AvatarParameterSet,
) -> Result<usize, AppError> {
    let host = host.trim().trim_start_matches('[').trim_end_matches(']');
    let target = if host.parse::<std::net::Ipv6Addr>().is_ok() {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    };
    let messages = osc_messages(values, avatar);
    for message in &messages {
        let bytes = encoder::encode(&OscPacket::Message(message.clone()))
            .map_err(|_| AppError::osc_send_failed())?;
        socket
            .send_to(&bytes, &target)
            .map_err(|_| AppError::osc_send_failed())?;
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
                    if let Some(host) = info
                        .get_addresses()
                        .iter()
                        .find(|address| address.is_loopback())
                    {
                        let host_text = if host.is_ipv6() {
                            format!("[{host}]")
                        } else {
                            host.to_string()
                        };
                        endpoints.push(format!("http://{host_text}:{}", info.get_port()));
                    }
                }
            }
            Ok(_) => {}
            Err(_) => continue,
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
    let parsed = url::Url::parse(&url).map_err(|_| AppError::osc_disabled())?;
    if !matches!(parsed.scheme(), "http" | "https")
        || !parsed.host().is_some_and(|host| match host {
            url::Host::Ipv4(address) => address.is_loopback(),
            url::Host::Ipv6(address) => address.is_loopback(),
            url::Host::Domain(domain) => domain.eq_ignore_ascii_case("localhost"),
        })
    {
        return Err(AppError::osc_disabled());
    }
    let client = reqwest::blocking::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(3))
        .build()
        .map_err(|_| AppError::osc_disabled())?;
    let response = client
        .get(url)
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(|_| AppError::osc_disabled())?;
    if response
        .content_length()
        .is_some_and(|length| length > 1_048_576)
    {
        return Err(AppError::osc_disabled());
    }
    let bytes = response.bytes().map_err(|_| AppError::osc_disabled())?;
    if bytes.len() > 1_048_576 {
        return Err(AppError::osc_disabled());
    }
    let value: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|_| AppError::osc_disabled())?;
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
