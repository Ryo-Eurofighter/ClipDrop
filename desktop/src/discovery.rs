use crate::sender::ping_device;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, UdpSocket};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

pub const DISCOVERY_PORT: u16 = 48766;
pub const DEFAULT_RECEIVER_PORT: u16 = 48765;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredDevice {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub device_id: String,
    pub via: String,
}

#[derive(Deserialize)]
struct DiscoveryReply {
    #[serde(rename = "type")]
    msg_type: String,
    name: Option<String>,
    port: Option<u16>,
    device_id: Option<String>,
}

fn is_usable_ipv4(ip: Ipv4Addr) -> bool {
    if ip.is_loopback() || ip.is_unspecified() || ip.is_link_local() || ip.is_multicast() {
        return false;
    }
    true
}

/// Returns true for LAN / common VPN ranges safe to /24-sweep.
fn is_sweepable_subnet(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    // 192.168.0.0/16
    (o[0] == 192 && o[1] == 168)
        // 10.0.0.0/8
        || o[0] == 10
        // 172.16.0.0/12
        || (o[0] == 172 && (16..=31).contains(&o[1]))
}

fn local_ipv4_interfaces() -> Vec<(String, Ipv4Addr)> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    if let Ok(list) = local_ip_address::list_afinet_netifas() {
        for (name, addr) in list {
            if let IpAddr::V4(v4) = addr {
                if is_usable_ipv4(v4) && seen.insert(v4) {
                    out.push((name, v4));
                }
            }
        }
    }
    out
}

/// Discovers ClipDrop receivers using:
/// 1) Per-interface UDP broadcast (255.255.255.255 + subnet directed broadcast)
/// 2) Fast parallel TCP+HTTP sweep of local /24 subnets (works even when UDP broadcast
///    is blocked by AP isolation, 2.4/5 GHz bridge quirks, VPNs, or Windows Firewall).
pub fn discover_devices(target_port: u16) -> Vec<DiscoveredDevice> {
    let port = if target_port == 0 {
        DEFAULT_RECEIVER_PORT
    } else {
        target_port
    };

    let ifaces = local_ipv4_interfaces();
    let results: Arc<Mutex<Vec<DiscoveredDevice>>> = Arc::new(Mutex::new(Vec::new()));
    let seen: Arc<Mutex<HashSet<String>>> = Arc::new(Mutex::new(HashSet::new()));

    // Phase 1: Per-interface UDP broadcast
    let mut udp_handles = Vec::new();
    let bind_ips: Vec<Ipv4Addr> = if ifaces.is_empty() {
        vec![Ipv4Addr::UNSPECIFIED]
    } else {
        ifaces.iter().map(|(_, ip)| *ip).collect()
    };

    for bind_ip in bind_ips {
        let res_cl = results.clone();
        let seen_cl = seen.clone();
        udp_handles.push(thread::spawn(move || {
            let Ok(sock) = UdpSocket::bind(SocketAddr::from((bind_ip, 0))) else {
                return;
            };
            let _ = sock.set_broadcast(true);
            let _ = sock.set_read_timeout(Some(Duration::from_millis(200)));

            let payload = br#"{"type":"clipdrop_discover","version":1}"#;
            let _ = sock.send_to(payload, (Ipv4Addr::BROADCAST, DISCOVERY_PORT));

            if bind_ip != Ipv4Addr::UNSPECIFIED {
                let o = bind_ip.octets();
                let directed = Ipv4Addr::new(o[0], o[1], o[2], 255);
                let _ = sock.send_to(payload, (directed, DISCOVERY_PORT));
            }

            let mut buf = [0u8; 2048];
            let deadline = Instant::now() + Duration::from_millis(900);
            while Instant::now() < deadline {
                if let Ok((len, src)) = sock.recv_from(&mut buf) {
                    if let Ok(reply) = serde_json::from_slice::<DiscoveryReply>(&buf[..len]) {
                        if reply.msg_type == "clipdrop_device" {
                            let host = src.ip().to_string();
                            let rport = reply.port.unwrap_or(port);
                            let key = format!("{host}:{rport}");
                            if let Ok(mut s) = seen_cl.lock() {
                                if s.insert(key) {
                                    if let Ok(mut r) = res_cl.lock() {
                                        r.push(DiscoveredDevice {
                                            name: reply
                                                .name
                                                .unwrap_or_else(|| "Android Device".to_string()),
                                            host,
                                            port: rport,
                                            device_id: reply.device_id.unwrap_or_default(),
                                            via: "UDP".to_string(),
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }));
    }

    for h in udp_handles {
        let _ = h.join();
    }

    // Phase 2: Fast parallel TCP+HTTP sweep of local /24 subnets
    let mut subnets: HashSet<(u8, u8, u8)> = HashSet::new();
    let mut own_ips: HashSet<Ipv4Addr> = HashSet::new();
    for (_, ip) in &ifaces {
        own_ips.insert(*ip);
        if is_sweepable_subnet(*ip) {
            let o = ip.octets();
            subnets.insert((o[0], o[1], o[2]));
        }
    }

    // Build candidate list (cap at 3 subnets to keep scan under ~2s)
    let mut candidates = Vec::new();
    for (a, b, c) in subnets.into_iter().take(3) {
        for d in 1u8..=254u8 {
            let ip = Ipv4Addr::new(a, b, c, d);
            if !own_ips.contains(&ip) {
                candidates.push(ip);
            }
        }
    }

    if !candidates.is_empty() {
        let chunks: Vec<Vec<Ipv4Addr>> = candidates
            .chunks((candidates.len() / 48).max(1))
            .map(|c| c.to_vec())
            .collect();

        let mut sweep_handles = Vec::new();
        for chunk in chunks {
            let res_cl = results.clone();
            let seen_cl = seen.clone();
            sweep_handles.push(thread::spawn(move || {
                for ip in chunk {
                    let host = ip.to_string();
                    let key = format!("{host}:{port}");
                    if seen_cl.lock().map(|s| s.contains(&key)).unwrap_or(false) {
                        continue;
                    }
                    let addr = SocketAddr::from((ip, port));
                    if TcpStream::connect_timeout(&addr, Duration::from_millis(160)).is_ok() {
                        if let Ok(info) = ping_device(&host, port) {
                            if info.app.eq_ignore_ascii_case("ClipDrop") {
                                if let Ok(mut s) = seen_cl.lock() {
                                    if s.insert(key) {
                                        if let Ok(mut r) = res_cl.lock() {
                                            r.push(DiscoveredDevice {
                                                name: info.name,
                                                host,
                                                port,
                                                device_id: info.device_id,
                                                via: "LAN".to_string(),
                                            });
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }));
        }

        for h in sweep_handles {
            let _ = h.join();
        }
    }

    results.lock().map(|r| r.clone()).unwrap_or_default()
}
