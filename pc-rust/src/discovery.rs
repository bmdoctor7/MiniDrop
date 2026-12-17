use crate::config::AppConfig;
use crate::model::DiscoveredPeer;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use tokio::net::UdpSocket;
use tokio::sync::RwLock;
use tokio::time::{interval, Duration};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveryBeacon {
    pub magic: String,
    pub device_id: String,
    pub device_name: String,
    pub platform: String,
    pub http_port: u16,
}

#[derive(Clone)]
pub struct PeerRegistry {
    peers: Arc<RwLock<HashMap<String, DiscoveredPeer>>>,
    active_remote_sse: Arc<AtomicUsize>,
}

impl PeerRegistry {
    pub fn new() -> Self {
        Self {
            peers: Arc::new(RwLock::new(HashMap::new())),
            active_remote_sse: Arc::new(AtomicUsize::new(0)),
        }
    }

    pub fn inc_remote_sse(&self) {
        self.active_remote_sse.fetch_add(1, Ordering::SeqCst);
    }

    pub fn dec_remote_sse(&self) {
        let _ = self
            .active_remote_sse
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |v| {
                Some(v.saturating_sub(1))
            });
    }

    pub fn has_remote_sse(&self) -> bool {
        self.active_remote_sse.load(Ordering::SeqCst) > 0
    }

    pub async fn touch_http_peer(&self, ip: String, name: Option<String>) -> bool {
        let key = format!("http:{ip}");
        let now = Utc::now().to_rfc3339();
        let mut guard = self.peers.write().await;
        let clean_name = name
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        match guard.get_mut(&key) {
            Some(existing) => {
                let mut changed = chrono::DateTime::parse_from_rfc3339(&existing.last_seen)
                    .map(|dt| (Utc::now() - dt.with_timezone(&Utc)).num_seconds() > 15)
                    .unwrap_or(true);
                if let Some(ref n) = clean_name {
                    if &existing.device_name != n {
                        existing.device_name = n.clone();
                        changed = true;
                    }
                }
                existing.last_seen = now;
                changed
            }
            None => {
                guard.insert(
                    key.clone(),
                    DiscoveredPeer {
                        device_id: key,
                        device_name: clean_name.unwrap_or_else(|| "手机".to_string()),
                        platform: "mobile".to_string(),
                        ip,
                        http_port: 0,
                        last_seen: now,
                    },
                );
                true
            }
        }
    }

    pub async fn is_phone_connected(&self) -> bool {
        self.has_remote_sse() || !self.list_active().await.is_empty()
    }

    pub async fn upsert(&self, peer: DiscoveredPeer) {
        let mut guard = self.peers.write().await;
        guard.insert(peer.device_id.clone(), peer);
    }

    pub async fn clear_http_peers(&self) {
        let mut guard = self.peers.write().await;
        guard.retain(|k, _| !k.starts_with("http:"));
    }

    pub async fn remove_http_peer(&self, ip: &str) {
        let key = format!("http:{ip}");
        let mut guard = self.peers.write().await;
        guard.remove(&key);
    }

    pub async fn list_active(&self) -> Vec<DiscoveredPeer> {
        let guard = self.peers.read().await;
        let now = Utc::now();
        guard
            .values()
            .filter(|p| {
                chrono::DateTime::parse_from_rfc3339(&p.last_seen)
                    .map(|dt| (now - dt.with_timezone(&Utc)).num_seconds() <= 15)
                    .unwrap_or(true)
            })
            .cloned()
            .collect()
    }
}

pub fn list_lan_ipv4s() -> Vec<String> {
    let mut preferred = Vec::new();
    let mut fallback = Vec::new();

    if let Ok(ifaces) = local_ip_address::list_afinet_netifas() {
        for (_name, ip) in ifaces {
            if let IpAddr::V4(v4) = ip {
                if v4.is_loopback() || v4.is_link_local() || v4.is_unspecified() {
                    continue;
                }
                let octets = v4.octets();
                let is_private = octets[0] == 10
                    || (octets[0] == 172 && (16..=31).contains(&octets[1]))
                    || (octets[0] == 192 && octets[1] == 168);
                let s = v4.to_string();
                if is_private {
                    if !preferred.contains(&s) {
                        preferred.push(s);
                    }
                } else if !fallback.contains(&s) {
                    fallback.push(s);
                }
            }
        }
    }

    // Prefer 192.168.* (Wi-Fi & mobile hotspots) first
    preferred.sort_by_key(|ip| {
        if ip.starts_with("192.168.") {
            0
        } else if ip.starts_with("10.") {
            1
        } else {
            2
        }
    });
    preferred.extend(fallback);
    preferred
}

pub async fn broadcast_probe_once(config: &AppConfig) {
    let bind_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0);
    let Ok(socket) = UdpSocket::bind(bind_addr).await else {
        return;
    };
    let _ = socket.set_broadcast(true);
    let beacon = DiscoveryBeacon {
        magic: "MINIDROP_V1".to_string(),
        device_id: config.device_id.clone(),
        device_name: config.device_name.clone(),
        platform: std::env::consts::OS.to_string(),
        http_port: config.http_port,
    };
    if let Ok(bytes) = serde_json::to_vec(&beacon) {
        let bcast = SocketAddr::new(IpAddr::V4(Ipv4Addr::BROADCAST), config.discovery_port);
        let _ = socket.send_to(&bytes, bcast).await;
    }
}

pub async fn run_discovery_service(config: AppConfig, registry: PeerRegistry) {
    let bind_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), config.discovery_port);
    let socket = match UdpSocket::bind(bind_addr).await {
        Ok(s) => Arc::new(s),
        Err(e) => {
            eprintln!(
                "[discovery] Failed to bind UDP port {}: {e}",
                config.discovery_port
            );
            return;
        }
    };

    let _ = socket.set_broadcast(true);

    let beacon = DiscoveryBeacon {
        magic: "MINIDROP_V1".to_string(),
        device_id: config.device_id.clone(),
        device_name: config.device_name.clone(),
        platform: std::env::consts::OS.to_string(),
        http_port: config.http_port,
    };
    let beacon_bytes = serde_json::to_vec(&beacon).unwrap_or_default();

    // Periodic broadcast task so peers discover us automatically
    let tx_socket = Arc::clone(&socket);
    let tx_bytes = beacon_bytes.clone();
    let port = config.discovery_port;
    tokio::spawn(async move {
        let mut ticker = interval(Duration::from_secs(5));
        let bcast = SocketAddr::new(IpAddr::V4(Ipv4Addr::BROADCAST), port);
        loop {
            ticker.tick().await;
            let _ = tx_socket.send_to(&tx_bytes, bcast).await;
        }
    });

    let mut buf = [0u8; 2048];
    loop {
        let (len, src_addr) = match socket.recv_from(&mut buf).await {
            Ok(res) => res,
            Err(_) => continue,
        };
        let payload = &buf[..len];
        let trimmed = std::str::from_utf8(payload).unwrap_or("").trim();

        if trimmed == "MINIDROP_DISCOVER" || trimmed == "LANDROP_DISCOVER" {
            let _ = socket.send_to(&beacon_bytes, src_addr).await;
            continue;
        }

        if let Ok(peer_beacon) = serde_json::from_slice::<DiscoveryBeacon>(payload) {
            if (peer_beacon.magic == "MINIDROP_V1" || peer_beacon.magic == "LANDROP_V1")
                && peer_beacon.device_id != config.device_id
            {
                registry
                    .upsert(DiscoveredPeer {
                        device_id: peer_beacon.device_id,
                        device_name: peer_beacon.device_name,
                        platform: peer_beacon.platform,
                        ip: src_addr.ip().to_string(),
                        http_port: peer_beacon.http_port,
                        last_seen: Utc::now().to_rfc3339(),
                    })
                    .await;
            }
        }
    }
}
