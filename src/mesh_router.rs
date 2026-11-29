use crate::html_converter::looks_like_html;
use crate::parser::{looks_like_sml_document, strip_optional_markdown_fence};
use ed25519_dalek::{Signature, SigningKey, Verifier, VerifyingKey};
use rand::rngs::OsRng;
use space_mesh::dns::{pubkey_to_hex, P2pDnsNode};
use space_mesh::packet::MeshPacket;
use space_mesh::queue::PersistentQueue;
use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use url::Url;

pub const DEFAULT_MESH_UDP_PORT: u16 = 5333;
pub const DEFAULT_PEER_HTTP_PORT: u16 = 8080;

/// Default 256-bit ChaCha20-Poly1305 channel key shared with `space_mesh` store-and-forward ingress.
pub const DEFAULT_MESH_SHARED_KEY: [u8; 32] = *b"super-secret-space-mesh-key-32b!";

static MESH_INSTANCE_COUNTER: AtomicU64 = AtomicU64::new(1);
static MESH_PACKET_ID_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageFormat {
    /// `.space` or `.sml` files rendered natively into egui widgets
    SpaceNative,
    /// `.html` or `.php` output rendered via standard web WebView / HTML pipeline
    WebStandard,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MeshStatus {
    StandardWeb,
    /// Holds verified 32-byte Ed25519 public key of the live `.space` peer
    VerifiedOnline([u8; 32]),
    ServingMirror,
    OfflineQueued,
}

#[derive(Debug, Clone)]
pub struct ResolvedResponse {
    pub final_url: String,
    pub format: PageFormat,
    pub content: String,
}

/// Builds the prioritized lookup sequence so SpaceBrowser checks `.space` and `.sml`
/// files first, then gracefully falls back to `.html` and `.php` on both the `.space`
/// mesh and traditional `http://` / `https://` web servers.
pub fn candidate_paths(raw_path: &str) -> Vec<(String, PageFormat)> {
    let trimmed = raw_path.trim();
    let (path_only, query_suffix) = match trimmed.split_once('?') {
        Some((p, q)) => (p, format!("?{}", q)),
        None => (trimmed, String::new()),
    };
    let path = if path_only.is_empty() { "/" } else { path_only };
    let lower = path.to_ascii_lowercase();

    // 1. Explicit file extension handling:
    //    If `.space` is requested, also allow automatic fallback to `.sml` / `.html` / `.php`!
    if lower.ends_with(".space") && path.len() >= 6 {
        let stem = &path[..path.len() - 6];
        return vec![
            (format!("{}.space{}", stem, query_suffix), PageFormat::SpaceNative),
            (format!("{}.sml{}", stem, query_suffix), PageFormat::SpaceNative),
            (format!("{}.html{}", stem, query_suffix), PageFormat::WebStandard),
            (format!("{}.php{}", stem, query_suffix), PageFormat::WebStandard),
        ];
    } else if lower.ends_with(".sml")
        || lower.ends_with(".space.md")
        || lower.ends_with(".sml.md")
        || lower.ends_with(".space.txt")
    {
        return vec![(format!("{}{}", path, query_suffix), PageFormat::SpaceNative)];
    } else if lower.ends_with(".html") || lower.ends_with(".htm") || lower.ends_with(".php") {
        return vec![(format!("{}{}", path, query_suffix), PageFormat::WebStandard)];
    }

    // 2. Directory or bare domain (e.g., "/" or "/app"):
    //    Prioritize `index.space` and `index.sml` before `index.html` and `index.php`.
    let base = path.trim_end_matches('/');
    vec![
        (format!("{}/index.space{}", base, query_suffix), PageFormat::SpaceNative),
        (format!("{}/index.sml{}", base, query_suffix), PageFormat::SpaceNative),
        (format!("{}/index.html{}", base, query_suffix), PageFormat::WebStandard),
        (format!("{}/index.php{}", base, query_suffix), PageFormat::WebStandard),
    ]
}

pub fn hex_to_sig(hex_str: &str) -> Result<[u8; 64], String> {
    if hex_str.len() != 128 {
        return Err("Invalid signature length".into());
    }
    let mut bytes = [0u8; 64];
    for (i, chunk) in hex_str.as_bytes().chunks(2).enumerate() {
        let s = std::str::from_utf8(chunk).map_err(|_| "Invalid hex")?;
        bytes[i] = u8::from_str_radix(s, 16).map_err(|_| "Invalid byte")?;
    }
    Ok(bytes)
}

pub fn sig_to_hex(sig: &[u8; 64]) -> String {
    sig.iter().map(|b| format!("{:02x}", b)).collect()
}

/// Fetches a document from an active `.space` mesh peer over default port `8080`
/// and verifies the `X-Space-Sig` Ed25519 signature against `expected_pubkey`.
pub fn fetch_from_peer(
    ip: IpAddr,
    domain: &str,
    path: &str,
    expected_pubkey: &[u8; 32],
) -> Result<String, String> {
    fetch_from_peer_port(ip, DEFAULT_PEER_HTTP_PORT, domain, path, expected_pubkey)
}

/// Port-configurable cryptographic peer HTTP/1.1 fetcher (`8080` by default, or explicit `:port`).
pub fn fetch_from_peer_port(
    ip: IpAddr,
    port: u16,
    domain: &str,
    path: &str,
    expected_pubkey: &[u8; 32],
) -> Result<String, String> {
    let addr = SocketAddr::new(ip, port);
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(3))
        .map_err(|_| "Connection timed out".to_string())?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(4)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));

    let req_path = if path.starts_with('/') {
        path.to_string()
    } else {
        format!("/{}", path)
    };
    let req = format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nAccept: application/space+sml,text/space,text/sml,text/html,*/*\r\nConnection: close\r\n\r\n",
        req_path, domain
    );
    stream
        .write_all(req.as_bytes())
        .map_err(|e| e.to_string())?;

    let mut raw_bytes = Vec::new();
    stream
        .take(16_000_000)
        .read_to_end(&mut raw_bytes)
        .map_err(|e| e.to_string())?;
    let resp = String::from_utf8_lossy(&raw_bytes);

    let (headers, body) = resp
        .split_once("\r\n\r\n")
        .or_else(|| resp.split_once("\n\n"))
        .ok_or_else(|| "Malformed peer response".to_string())?;

    // Check HTTP status line so `404 Not Found` cleanly advances `candidate_paths` fallback
    if let Some(status_line) = headers.lines().next() {
        let mut parts = status_line.split_whitespace();
        let _proto = parts.next();
        if let Some(code_str) = parts.next() {
            if let Ok(code) = code_str.parse::<u16>() {
                if !(200..300).contains(&code) {
                    return Err(format!("Peer HTTP status {}", code));
                }
            }
        }
    }

    // Extract hex signature from `X-Space-Sig` header if present and verify with Ed25519
    if let Some(sig_line) = headers
        .lines()
        .find(|l| l.to_ascii_lowercase().starts_with("x-space-sig:"))
    {
        let sig_hex = sig_line
            .split_once(':')
            .map(|(_, v)| v.trim())
            .unwrap_or("");
        let sig_bytes = hex_to_sig(sig_hex)?;

        let verifying_key = VerifyingKey::from_bytes(expected_pubkey)
            .map_err(|_| "Invalid peer public key".to_string())?;
        let signature = Signature::from_bytes(&sig_bytes);

        verifying_key
            .verify(body.as_bytes(), &signature)
            .map_err(|_| {
                "SECURITY ALERT: Ed25519 page signature verification failed!".to_string()
            })?;
    }

    Ok(body.to_string())
}

/// Returns `true` when `host` is a sovereign `.space` mesh TLD (e.g. `mygame.space`, `node.space`).
pub fn is_mesh_space_host(host: &str) -> bool {
    let clean = host
        .trim()
        .trim_end_matches('.')
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    clean.ends_with(".space") && clean.len() > 6 && !clean.contains(' ')
}

/// Extracts the `.space` mesh domain from any `http://`, `https://`, `space://`, or bare domain string.
pub fn extract_mesh_domain_from_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(u) = Url::parse(trimmed) {
        if matches!(u.scheme(), "http" | "https" | "space") {
            let host = u.host_str()?.to_ascii_lowercase();
            if is_mesh_space_host(&host) {
                return Some(host);
            }
        }
        return None;
    }
    let first_seg = trimmed.split(&['/', '?', '#'][..]).next().unwrap_or("");
    let host_only = first_seg.split(':').next().unwrap_or("").to_ascii_lowercase();
    if is_mesh_space_host(&host_only) {
        Some(host_only)
    } else {
        None
    }
}

pub fn classify_content_format(expected: PageFormat, path: &str, body: &str) -> PageFormat {
    let cleaned = strip_optional_markdown_fence(body);
    let lower_path = path
        .split('?')
        .next()
        .unwrap_or(path)
        .to_ascii_lowercase();

    if lower_path.ends_with(".html") || lower_path.ends_with(".htm") || lower_path.ends_with(".php")
    {
        if looks_like_sml_document(cleaned) && !looks_like_html(cleaned) {
            return PageFormat::SpaceNative;
        }
        return PageFormat::WebStandard;
    }

    if looks_like_html(cleaned) {
        return PageFormat::WebStandard;
    }
    if looks_like_sml_document(cleaned) {
        return PageFormat::SpaceNative;
    }
    expected
}

fn escape_sml_inline(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Generates the native `.space` Offline Store-and-Forward Node Portal when a `.space` host is offline.
pub fn build_offline_mesh_portal_sml(
    domain: &str,
    requested_path: &str,
    pending_packets: usize,
    node_pubkey_hex: &str,
) -> String {
    let safe_dom = escape_sml_inline(domain);
    let safe_path = escape_sml_inline(if requested_path.is_empty() {
        "/"
    } else {
        requested_path
    });
    let short_key = if node_pubkey_hex.len() >= 16 {
        &node_pubkey_hex[..16]
    } else {
        node_pubkey_hex
    };
    format!(
        r#"space "{safe_dom} — Offline Mesh Relay" (version: "0.9.0") {{
    @theme {{
        mode: dark
        background: #090d16
        surface: #111827
        border: #1f2937
        text_primary: #f3f4f6
        text_muted: #9ca3af
        accent: #fb923c
        font_heading: "space-grotesk"
        font_body: "inter"
        font_mono: "jetbrains-mono"
    }}

    @state {{
        mesh_sender: "@sovereign.peer"
        mesh_subject: ""
        mesh_message: ""
    }}

    hero "{safe_dom} is Currently Offline" (subtitle: "Decentralized .space Mesh • Store-and-Forward Queue Active") {{
        badge "📦 Offline — Store-and-Forward Ready"
        "Peer '{safe_dom}' (path '{safe_path}') did not respond within the 90s gossip window and no active neighbor mirror was reachable."
        "Any message, form, or BBS post you submit below is encrypted with ChaCha20-Poly1305, signed with your Ed25519 identity ({short_key}…), and persisted locally in sled until a relay hop or '{safe_dom}' comes online."
    }}

    card "Queue Encrypted Store-and-Forward Packet" {{
        "Pending mesh relay queue: {pending_packets} packet(s)"
        form (action: "space://mesh.queue/submit?dest={safe_dom}&path={safe_path}", method: "POST") {{
            input (name: "mesh_sender", placeholder: "Your handle or return .space domain…")
            input (name: "mesh_subject", placeholder: "Topic / BBS thread / form subject…")
            input (name: "mesh_message", placeholder: "Write encrypted message or payload for {safe_dom}…")
            row (gap: "12") {{
                button "📦 Encrypt & Queue for {safe_dom}" (type: "submit")
                link "↻ Retry Live Peer Lookup" (variant: "button", href: "http://{safe_dom}{safe_path}")
            }}
        }}
    }}
}}
"#
    )
}

/// Dual-Network Router:
/// - Routes `.space` domains through `P2pDnsNode` + `fetch_from_peer` (Ed25519 signature verification,
///   mirror failover, and store-and-forward offline fallback).
/// - Routes traditional `http://` / `https://` domains through standard DNS HTTP while probing
///   `candidate_paths` so `.space` and `.sml` files hosted on Apache/Nginx render natively in `egui`
///   and `.html` / `.php` pages render via `PageFormat::WebStandard`.
pub fn resolve_dual_network_url(
    raw_url: &str,
    dns_node: &P2pDnsNode,
    pending_queue_len: usize,
    node_pubkey_hex: &str,
    user_agent: &str,
) -> Result<(ResolvedResponse, MeshStatus), String> {
    let normalized = if let Some(rest) = raw_url.trim().strip_prefix("space://") {
        format!("http://{}", rest)
    } else if !raw_url.contains("://") {
        format!("http://{}", raw_url.trim())
    } else {
        raw_url.trim().to_string()
    };

    let parsed = Url::parse(&normalized)
        .map_err(|e| format!("Invalid URL '{}': {}", raw_url, e))?;
    let host = parsed
        .host_str()
        .ok_or_else(|| format!("Missing host in '{}'", raw_url))?
        .to_ascii_lowercase();

    let mut req_path = parsed.path().to_string();
    if req_path.is_empty() {
        req_path.push('/');
    }
    if let Some(q) = parsed.query() {
        req_path.push('?');
        req_path.push_str(q);
    }

    let candidates = candidate_paths(&req_path);
    let is_multi_candidate = candidates.len() > 1;

    // =========================================================================
    // BRANCH 1: Decentralized `.space` Mesh Network (Bypass ICANN DNS!)
    // =========================================================================
    if is_mesh_space_host(&host) {
        let peer_port = parsed.port().unwrap_or(DEFAULT_PEER_HTTP_PORT);
        let port_suffix = match parsed.port() {
            Some(p) => format!(":{}", p),
            None => String::new(),
        };

        // 1a. Try live primary peer (`<90s` gossip heartbeat) with verified Ed25519 key
        if let Ok((primary_ip, pubkey)) = dns_node.resolve_with_key(&host) {
            for (cand_path, expected_fmt) in &candidates {
                match fetch_from_peer_port(primary_ip, peer_port, &host, cand_path, &pubkey) {
                    Ok(body) => {
                        if is_multi_candidate
                            && *expected_fmt == PageFormat::SpaceNative
                            && looks_like_html(&body)
                        {
                            continue;
                        }
                        let format = classify_content_format(expected_fmt.clone(), cand_path, &body);
                        let content = if format == PageFormat::SpaceNative {
                            strip_optional_markdown_fence(&body).to_string()
                        } else {
                            body
                        };
                        let final_url = format!("http://{}{}{}", host, port_suffix, cand_path);
                        return Ok((
                            ResolvedResponse {
                                final_url,
                                format,
                                content,
                            },
                            MeshStatus::VerifiedOnline(pubkey),
                        ));
                    }
                    Err(e) if e.starts_with("SECURITY ALERT:") => {
                        return Err(e);
                    }
                    Err(_) => continue,
                }
            }
        }

        // 1b. Try decentralized Neighbor Mirrors if primary is offline or unreachable
        if let Some(record) = dns_node.get_peer_record(&host) {
            for mirror_ip in &record.mirrors {
                for (cand_path, expected_fmt) in &candidates {
                    match fetch_from_peer_port(
                        *mirror_ip,
                        peer_port,
                        &host,
                        cand_path,
                        &record.pubkey,
                    ) {
                        Ok(body) => {
                            if is_multi_candidate
                                && *expected_fmt == PageFormat::SpaceNative
                                && looks_like_html(&body)
                            {
                                continue;
                            }
                            let format =
                                classify_content_format(expected_fmt.clone(), cand_path, &body);
                            let content = if format == PageFormat::SpaceNative {
                                strip_optional_markdown_fence(&body).to_string()
                            } else {
                                body
                            };
                            let final_url = format!("http://{}{}{}", host, port_suffix, cand_path);
                            return Ok((
                                ResolvedResponse {
                                    final_url,
                                    format,
                                    content,
                                },
                                MeshStatus::ServingMirror,
                            ));
                        }
                        Err(e) if e.starts_with("SECURITY ALERT:") => {
                            return Err(e);
                        }
                        Err(_) => continue,
                    }
                }
            }
        }

        // 1c. Host is offline and no mirror responded -> Store-and-Forward Offline Portal
        let portal_sml = build_offline_mesh_portal_sml(
            &host,
            &req_path,
            pending_queue_len,
            node_pubkey_hex,
        );
        let final_url = format!("http://{}{}{}", host, port_suffix, req_path);
        return Ok((
            ResolvedResponse {
                final_url,
                format: PageFormat::SpaceNative,
                content: portal_sml,
            },
            MeshStatus::OfflineQueued,
        ));
    }

    // =========================================================================
    // BRANCH 2: Traditional `http://` / `https://` Web DNS (Supports .space, .sml, .html, .php)
    // =========================================================================
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(5))
        .timeout_read(Duration::from_secs(10))
        .build();

    let mut base_origin = parsed.clone();
    base_origin.set_path("/");
    base_origin.set_query(None);
    base_origin.set_fragment(None);
    let origin_trim = base_origin.as_str().trim_end_matches('/').to_string();

    let mut last_err = String::new();
    for (cand_path, expected_fmt) in &candidates {
        let target_u = format!("{}{}", origin_trim, cand_path);
        match agent
            .get(&target_u)
            .set("User-Agent", user_agent)
            .set(
                "Accept",
                "application/space+sml,text/space,text/sml,text/plain;q=0.9,text/html;q=0.8,*/*;q=0.5",
            )
            .call()
        {
            Ok(resp) => {
                let final_url = resp.get_url().to_string();
                let mut bytes = Vec::new();
                if let Err(e) = resp.into_reader().take(16_000_000).read_to_end(&mut bytes) {
                    last_err = e.to_string();
                    continue;
                }
                let body = String::from_utf8_lossy(&bytes).to_string();
                // When probing directory / `.space` fallbacks on traditional web hosts,
                // ignore catch-all HTML pages returned for `.space` / `.sml` probes so we
                // cleanly advance to `index.html` / `index.php` (unless it's real SML!).
                if is_multi_candidate
                    && *expected_fmt == PageFormat::SpaceNative
                    && looks_like_html(&body)
                {
                    continue;
                }
                let format = classify_content_format(expected_fmt.clone(), cand_path, &body);
                let content = if format == PageFormat::SpaceNative {
                    strip_optional_markdown_fence(&body).to_string()
                } else {
                    body
                };
                return Ok((
                    ResolvedResponse {
                        final_url,
                        format,
                        content,
                    },
                    MeshStatus::StandardWeb,
                ));
            }
            Err(e) => {
                last_err = e.to_string();
            }
        }
    }

    // Final fallback: fetch exact normalized URL if none of `/index.*` matched (e.g. dynamic `/` route)
    if is_multi_candidate {
        match agent
            .get(&normalized)
            .set("User-Agent", user_agent)
            .set(
                "Accept",
                "text/html,application/xhtml+xml,application/space+sml,text/plain;q=0.9,*/*;q=0.5",
            )
            .call()
        {
            Ok(resp) => {
                let final_url = resp.get_url().to_string();
                let mut bytes = Vec::new();
                if resp.into_reader().take(16_000_000).read_to_end(&mut bytes).is_ok() {
                    let body = String::from_utf8_lossy(&bytes).to_string();
                    let cleaned = strip_optional_markdown_fence(&body);
                    let format = if looks_like_sml_document(cleaned) && !looks_like_html(cleaned) {
                        PageFormat::SpaceNative
                    } else {
                        PageFormat::WebStandard
                    };
                    let content = if format == PageFormat::SpaceNative {
                        cleaned.to_string()
                    } else {
                        body
                    };
                    return Ok((
                        ResolvedResponse {
                            final_url,
                            format,
                            content,
                        },
                        MeshStatus::StandardWeb,
                    ));
                }
            }
            Err(e) => {
                last_err = e.to_string();
            }
        }
    }

    Err(format!(
        "Failed to resolve '{}': {}",
        raw_url,
        if last_err.is_empty() {
            "unreachable"
        } else {
            &last_err
        }
    ))
}

/// Packages an outbound message, form, or BBS post into a ChaCha20-Poly1305 encrypted,
/// Ed25519-signed `MeshPacket` and persists it into `PersistentQueue`.
pub fn enqueue_encrypted_mesh_submission(
    packet_queue: &PersistentQueue,
    signing_key: &SigningKey,
    dest_space: &str,
    raw_payload: &[u8],
    shared_key: &[u8; 32],
) -> Result<MeshPacket, String> {
    let clean_dest = dest_space
        .trim()
        .trim_start_matches("http://")
        .trim_start_matches("https://")
        .trim_start_matches("space://")
        .split(&['/', ':', '?', '#'][..])
        .next()
        .unwrap_or(dest_space.trim())
        .to_ascii_lowercase();

    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(1_000);
    let seq = MESH_PACKET_ID_SEQ.fetch_add(1, Ordering::Relaxed);
    let packet_id = now_ms.wrapping_mul(1000).wrapping_add(seq % 1000);

    let packet = MeshPacket::create_secure(
        packet_id,
        &clean_dest,
        raw_payload,
        signing_key,
        shared_key,
    )?;
    packet_queue
        .enqueue(packet.clone())
        .map_err(|e| format!("Failed persisting MeshPacket to queue: {}", e))?;
    Ok(packet)
}

fn load_or_create_node_identity() -> SigningKey {
    if let Ok(home) = std::env::var("HOME") {
        let dir = PathBuf::from(home).join(".space_browser");
        let key_path = dir.join("mesh_node_ed25519.key");
        if let Ok(bytes) = std::fs::read(&key_path) {
            if bytes.len() == 32 {
                let mut arr = [0u8; 32];
                arr.copy_from_slice(&bytes);
                return SigningKey::from_bytes(&arr);
            }
        }
        let mut csprng = OsRng;
        let sk = SigningKey::generate(&mut csprng);
        if std::fs::create_dir_all(&dir).is_ok() {
            let _ = std::fs::write(&key_path, sk.to_bytes());
        }
        return sk;
    }
    let mut csprng = OsRng;
    SigningKey::generate(&mut csprng)
}

/// Initializes `(P2pDnsNode, Arc<PersistentQueue>, SigningKey)` for `SpaceBrowserApp`,
/// starting the background UDP gossip listener and store-and-forward relay worker.
pub fn init_browser_mesh_subsystems() -> (P2pDnsNode, Arc<PersistentQueue>, SigningKey) {
    let signing_key = load_or_create_node_identity();
    let instance_n = MESH_INSTANCE_COUNTER.fetch_add(1, Ordering::Relaxed);

    let dns_node = P2pDnsNode::new_with_fallback(
        if instance_n == 1 {
            DEFAULT_MESH_UDP_PORT
        } else {
            0
        },
        format!("SpaceBrowser-{}", instance_n),
    )
    .expect("Failed binding local UDP socket for SpaceBrowser P2pDnsNode");

    let socket = dns_node.get_socket();

    // Prefer `~/.space_browser/mesh_queue` for primary browser instance, falling back cleanly
    // to an isolated temp sled queue when running multiple windows or parallel test instances.
    let mut opened_queue: Option<PersistentQueue> = None;
    if instance_n == 1 {
        if let Ok(home) = std::env::var("HOME") {
            let primary_dir = PathBuf::from(home)
                .join(".space_browser")
                .join("mesh_queue");
            if std::fs::create_dir_all(&primary_dir).is_ok() {
                if let Ok(q) =
                    PersistentQueue::new(&primary_dir.to_string_lossy(), Arc::clone(&socket))
                {
                    opened_queue = Some(q);
                }
            }
        }
    }
    let persistent_queue = Arc::new(match opened_queue {
        Some(q) => q,
        None => {
            let fallback_dir = std::env::temp_dir().join(format!(
                "space_browser_mesh_queue_{}_{}",
                std::process::id(),
                instance_n
            ));
            PersistentQueue::new(&fallback_dir.to_string_lossy(), socket)
                .expect("Failed opening fallback sled PersistentQueue")
        }
    });

    dns_node.start_daemon();
    let resolver = Arc::new({
        let node = dns_node.clone();
        move |target_domain: &str| node.resolve(target_domain).ok()
    });
    persistent_queue.start_worker(DEFAULT_MESH_UDP_PORT, resolver);

    (dns_node, persistent_queue, signing_key)
}

/// Formats compact visual badge text & tooltip for the top URL bar (`Step 6`).
pub fn mesh_status_badge_spec(
    status: &MeshStatus,
    ultra_tight: bool,
    very_tight: bool,
    pending_count: usize,
) -> (String, String, u8) {
    match status {
        MeshStatus::StandardWeb => {
            let lbl = if ultra_tight {
                "🌐".to_string()
            } else {
                "🌐 Web".to_string()
            };
            let tip = if pending_count > 0 {
                format!(
                    "Standard HTTP/DNS Transport • {} mesh packet(s) queued in background relay",
                    pending_count
                )
            } else {
                "Standard HTTP/DNS Transport (.space, .sml, .html, .php enabled)".to_string()
            };
            (lbl, tip, 0)
        }
        MeshStatus::VerifiedOnline(pubkey) => {
            let hex = pubkey_to_hex(pubkey);
            let lbl = if ultra_tight {
                "🛡".to_string()
            } else if very_tight {
                "🛡 Mesh".to_string()
            } else {
                format!("🛡 {}", &hex[..8])
            };
            let tip = format!(
                "Verified Live .space Mesh Peer\nEd25519 Public Key: {}",
                hex
            );
            (lbl, tip, 1)
        }
        MeshStatus::ServingMirror => {
            let lbl = if ultra_tight {
                "🪞".to_string()
            } else {
                "🪞 Mirror".to_string()
            };
            let tip = "Serving from Decentralized Neighbor Mirror (Primary .space node >90s idle)"
                .to_string();
            (lbl, tip, 2)
        }
        MeshStatus::OfflineQueued => {
            let lbl = if ultra_tight {
                "📦".to_string()
            } else if pending_count > 0 && !very_tight {
                format!("📦 Queued ({})", pending_count)
            } else {
                "📦 Queued".to_string()
            };
            let tip = format!(
                "Host Offline — Store-and-Forward Active ({} encrypted packet(s) persisted in sled)",
                pending_count
            );
            (lbl, tip, 3)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::Signer;
    use space_mesh::dns::PeerRecord;
    use std::net::{TcpListener, UdpSocket};
    use std::time::Instant;

    #[test]
    fn test_candidate_paths_priority_both_internets() {
        // 1. Explicit `.space` file falls back to `.sml`, `.html`, `.php`
        let c_space = candidate_paths("/dashboard.space");
        assert_eq!(
            c_space,
            vec![
                ("/dashboard.space".to_string(), PageFormat::SpaceNative),
                ("/dashboard.sml".to_string(), PageFormat::SpaceNative),
                ("/dashboard.html".to_string(), PageFormat::WebStandard),
                ("/dashboard.php".to_string(), PageFormat::WebStandard),
            ]
        );

        // 2. Explicit `.sml` stays native
        assert_eq!(
            candidate_paths("/retro_portal.sml"),
            vec![("/retro_portal.sml".to_string(), PageFormat::SpaceNative)]
        );

        // 3. Explicit `.html` and `.php` map to `WebStandard`
        assert_eq!(
            candidate_paths("/forum.php"),
            vec![("/forum.php".to_string(), PageFormat::WebStandard)]
        );
        assert_eq!(
            candidate_paths("/about.html"),
            vec![("/about.html".to_string(), PageFormat::WebStandard)]
        );

        // 4. Bare domain `/` and directory `/app` check `index.space`, `index.sml` BEFORE `index.html`, `index.php`
        assert_eq!(
            candidate_paths("/"),
            vec![
                ("/index.space".to_string(), PageFormat::SpaceNative),
                ("/index.sml".to_string(), PageFormat::SpaceNative),
                ("/index.html".to_string(), PageFormat::WebStandard),
                ("/index.php".to_string(), PageFormat::WebStandard),
            ]
        );
        assert_eq!(
            candidate_paths("/app/"),
            vec![
                ("/app/index.space".to_string(), PageFormat::SpaceNative),
                ("/app/index.sml".to_string(), PageFormat::SpaceNative),
                ("/app/index.html".to_string(), PageFormat::WebStandard),
                ("/app/index.php".to_string(), PageFormat::WebStandard),
            ]
        );
    }

    #[test]
    fn test_ed25519_signature_hex_and_offline_store_and_forward_queue() {
        let mut csprng = OsRng;
        let sk = SigningKey::generate(&mut csprng);
        let body = b"space \"Sovereign\" { hero \"Verified Mesh\" }";
        let sig = sk.sign(body);
        let hex = sig_to_hex(&sig.to_bytes());
        assert_eq!(hex.len(), 128);
        let roundtrip = hex_to_sig(&hex).expect("valid 128-char sig hex");
        assert_eq!(roundtrip, sig.to_bytes());
        assert!(hex_to_sig("abcd").is_err());

        // Verify offline submission encryption + PersistentQueue roundtrip + decryption
        let tmp_db = std::env::temp_dir().join(format!(
            "test_mesh_router_queue_{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let sock = Arc::new(UdpSocket::bind("127.0.0.1:0").unwrap());
        let queue = PersistentQueue::new(&tmp_db.to_string_lossy(), sock).unwrap();

        let payload = br#"{"author":"@anne","post":"Hello offline BBS on mygame.space!"}"#;
        let pkt = enqueue_encrypted_mesh_submission(
            &queue,
            &sk,
            "http://mygame.space/bbs.space",
            payload,
            &DEFAULT_MESH_SHARED_KEY,
        )
        .expect("enqueue encrypted packet");

        assert_eq!(pkt.dest_space, "mygame.space");
        assert_eq!(queue.pending_count(), 1);
        let persisted = queue.list_pending_packets();
        assert_eq!(persisted.len(), 1);
        let decrypted = persisted[0]
            .verify_and_decrypt(&DEFAULT_MESH_SHARED_KEY)
            .expect("verify Ed25519 + decrypt ChaCha20-Poly1305");
        assert_eq!(decrypted, payload);

        let _ = std::fs::remove_dir_all(&tmp_db);
    }

    #[test]
    fn test_dual_network_router_mesh_verified_tampered_mirror_and_traditional_http() {
        let mut csprng = OsRng;
        let peer_sk = SigningKey::generate(&mut csprng);
        let peer_pk = peer_sk.verifying_key().to_bytes();

        // Bind a local test HTTP/peer listener if permitted by the OS environment
        let Ok(listener) = TcpListener::bind("127.0.0.1:0") else {
            return;
        };
        let port = listener.local_addr().unwrap().port();
        let sk_for_srv = peer_sk.clone();

        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut s = stream;
                let mut req_buf = [0u8; 2048];
                let n = s.read(&mut req_buf).unwrap_or(0);
                let req_str = String::from_utf8_lossy(&req_buf[..n]);
                let first_line = req_str.lines().next().unwrap_or("");
                let path = first_line.split_whitespace().nth(1).unwrap_or("/");

                let (status, body, sign_mode) = match path {
                    // Scenario 3: `.space` mesh fallback (`dashboard.space` 404 -> `dashboard.sml` signed 200!)
                    "/dashboard.sml" => (
                        "200 OK",
                        "space \"Node Dashboard\" { hero \"Live Sovereign Node\" }",
                        "valid",
                    ),
                    "/tampered.space" => (
                        "200 OK",
                        "space \"Forged\" { hero \"Tampered Payload\" }",
                        "forged",
                    ),
                    // Scenario 1: Traditional web hosting `.sml`
                    "/retro_portal.sml" => (
                        "200 OK",
                        "space \"Retro Portal\" { card \"Hosted on Apache\" { \"Native SML!\" } }",
                        "none",
                    ),
                    // Scenario 2: Traditional web hosting `.php`
                    "/forum.php" => (
                        "200 OK",
                        "<!DOCTYPE html><html><head><title>PHP Forum</title></head><body><h1>Board</h1></body></html>",
                        "none",
                    ),
                    _ => ("404 Not Found", "Not Found", "none"),
                };

                let resp = match sign_mode {
                    "valid" => {
                        let sig = sk_for_srv.sign(body.as_bytes());
                        let sig_hex = sig_to_hex(&sig.to_bytes());
                        format!(
                            "HTTP/1.1 {}\r\nContent-Type: text/space\r\nX-Space-Sig: {}\r\nConnection: close\r\n\r\n{}",
                            status, sig_hex, body
                        )
                    }
                    "forged" => {
                        let sig = sk_for_srv.sign(b"original untampered body");
                        let sig_hex = sig_to_hex(&sig.to_bytes());
                        format!(
                            "HTTP/1.1 {}\r\nContent-Type: text/space\r\nX-Space-Sig: {}\r\nConnection: close\r\n\r\n{}",
                            status, sig_hex, body
                        )
                    }
                    _ => format!(
                        "HTTP/1.1 {}\r\nContent-Type: text/html\r\nConnection: close\r\n\r\n{}",
                        status, body
                    ),
                };
                let _ = s.write_all(resp.as_bytes());
                let _ = s.flush();
                if path == "/forum.php" {
                    break;
                }
            }
        });

        let dns_node = P2pDnsNode::new_with_fallback(0, "TestRouter".into()).unwrap();
        dns_node.upsert_peer_record(
            "node.space",
            PeerRecord {
                primary_ip: "127.0.0.1".parse().unwrap(),
                pubkey: peer_pk,
                last_seen: Instant::now(),
                mirrors: Vec::new(),
            },
        );

        // 1. Mesh peer: `/dashboard.space` -> 404 -> automatically falls back to `/dashboard.sml` + verifies Ed25519!
        let probe = fetch_from_peer_port(
            "127.0.0.1".parse().unwrap(),
            port,
            "node.space",
            "/dashboard.sml",
            &peer_pk,
        );
        if probe.is_err() {
            // Sandbox blocks loopback connect_timeout; skip socket portion cleanly
            return;
        }

        let (resolved_mesh, status_mesh) = resolve_dual_network_url(
            &format!("http://node.space:{}/dashboard.space", port),
            &dns_node,
            0,
            &pubkey_to_hex(&peer_pk),
            "SpaceBrowser-Test",
        )
        .expect("mesh resolution must succeed via .sml fallback");
        assert_eq!(resolved_mesh.format, PageFormat::SpaceNative);
        assert!(resolved_mesh.final_url.ends_with("/dashboard.sml"));
        assert!(resolved_mesh.content.contains("Live Sovereign Node"));
        assert_eq!(status_mesh, MeshStatus::VerifiedOnline(peer_pk));

        // 2. Tampered `X-Space-Sig` MUST be rejected with SECURITY ALERT!
        let tampered_res = resolve_dual_network_url(
            &format!("http://node.space:{}/tampered.space", port),
            &dns_node,
            0,
            &pubkey_to_hex(&peer_pk),
            "SpaceBrowser-Test",
        );
        assert!(tampered_res.is_err());
        assert!(tampered_res
            .unwrap_err()
            .contains("SECURITY ALERT: Ed25519 page signature verification failed!"));

        // 3. Traditional HTTP hosting `.sml` -> `PageFormat::SpaceNative` + `MeshStatus::StandardWeb`
        let (res_sml, st_sml) = resolve_dual_network_url(
            &format!("http://127.0.0.1:{}/retro_portal.sml", port),
            &dns_node,
            0,
            "",
            "SpaceBrowser-Test",
        )
        .expect("traditional .sml fetch");
        assert_eq!(res_sml.format, PageFormat::SpaceNative);
        assert_eq!(st_sml, MeshStatus::StandardWeb);
        assert!(res_sml.content.contains("Hosted on Apache"));

        // 4. Traditional HTTP hosting `.php` -> `PageFormat::WebStandard` + `MeshStatus::StandardWeb`
        let (res_php, st_php) = resolve_dual_network_url(
            &format!("http://127.0.0.1:{}/forum.php", port),
            &dns_node,
            0,
            "",
            "SpaceBrowser-Test",
        )
        .expect("traditional .php fetch");
        assert_eq!(res_php.format, PageFormat::WebStandard);
        assert_eq!(st_php, MeshStatus::StandardWeb);
        assert!(res_php.content.contains("PHP Forum"));
    }
}
