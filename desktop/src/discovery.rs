use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::net::UdpSocket;
use std::time::{Duration, Instant};

pub const DISCOVERY_PORT: u16 = 48766;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredDevice {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub device_id: String,
}

#[derive(Deserialize)]
struct DiscoveryReply {
    #[serde(rename = "type")]
    msg_type: String,
    name: Option<String>,
    port: Option<u16>,
    device_id: Option<String>,
}

pub fn discover_devices(timeout: Duration) -> Vec<DiscoveredDevice> {
    let socket = match UdpSocket::bind("0.0.0.0:0") {
        Ok(s) => s,
        Err(_) => return Vec::new(),
    };
    let _ = socket.set_broadcast(true);
    let _ = socket.set_read_timeout(Some(Duration::from_millis(250)));

    let payload = r#"{"type":"clipdrop_discover","version":1}"#;
    let _ = socket.send_to(payload.as_bytes(), ("255.255.255.255", DISCOVERY_PORT));

    let mut seen = HashSet::new();
    let mut results = Vec::new();
    let mut buf = [0u8; 2048];
    let deadline = Instant::now() + timeout;

    while Instant::now() < deadline {
        match socket.recv_from(&mut buf) {
            Ok((len, src)) => {
                if let Ok(reply) = serde_json::from_slice::<DiscoveryReply>(&buf[..len]) {
                    if reply.msg_type == "clipdrop_device" {
                        let host = src.ip().to_string();
                        let port = reply.port.unwrap_or(48765);
                        let key = format!("{host}:{port}");
                        if seen.insert(key) {
                            results.push(DiscoveredDevice {
                                name: reply.name.unwrap_or_else(|| "Android Device".to_string()),
                                host,
                                port,
                                device_id: reply.device_id.unwrap_or_default(),
                            });
                        }
                    }
                }
            }
            Err(_) => continue,
        }
    }

    results
}
