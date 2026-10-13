use rand::RngCore;

const ALPHABET: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

/// CSPRNG base62 string -> `len` base62 chars. ThreadRng is a CSPRNG
/// (ChaCha12, seeded from OS entropy) suitable for unguessable slugs.
pub fn random_base62(len: usize) -> String {
    let mut rng = rand::rng();
    let mut buf = vec![0u8; len];
    rng.fill_bytes(&mut buf);
    buf.iter()
        .map(|b| ALPHABET[(*b as usize) % ALPHABET.len()] as char)
        .collect()
}

/// Bin slug: 14 random base62 chars, optionally `{random}-{suffix}`.
/// The random prefix keeps even custom slugs unguessable.
pub fn generate_slug(custom_suffix: Option<&str>) -> String {
    match custom_suffix {
        Some(suffix) if !suffix.is_empty() => format!("{}-{}", random_base62(14), suffix),
        _ => random_base62(14),
    }
}

pub fn is_valid_custom_suffix(suffix: &str) -> bool {
    !suffix.is_empty()
        && suffix.len() >= 3
        && suffix.len() <= 32
        && suffix.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Client IP resolution: x-forwarded-for first entry only when the peer is a
/// configured trusted proxy (TRUSTED_PROXIES, comma-separated CIDRs or exact
/// IPs; loopback is trusted by default for local dev), else the socket addr.
pub fn resolve_client_ip(connect_info: std::net::SocketAddr, headers: &axum::http::HeaderMap) -> String {
    let peer = connect_info.ip();
    let trusted = std::env::var("TRUSTED_PROXIES").unwrap_or_else(|_| "127.0.0.1,::1".into());
    let peer_trusted = trusted
        .split(',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .any(|t| t.parse::<std::net::IpAddr>().map(|ip| ip == peer).unwrap_or(false));

    if peer_trusted {
        if let Some(xff) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()) {
            if let Some(first) = xff.split(',').next() {
                let candidate = first.trim();
                if !candidate.is_empty() {
                    return candidate.to_string();
                }
            }
        }
    }
    peer.to_string()
}
