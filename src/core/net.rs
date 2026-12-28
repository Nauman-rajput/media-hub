use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::str::FromStr;
use std::time::Duration;
use url::Url;

pub fn normalize_ip(ip: &str) -> String {
    let trimmed = ip.trim().to_ascii_lowercase();
    let no_brackets = trimmed
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(&trimmed);
    no_brackets.split('%').next().unwrap_or("").to_string()
}

pub fn is_loopback(ip: &str) -> bool {
    let n = normalize_ip(ip);
    n == "127.0.0.1" || n == "::1" || n == "::ffff:127.0.0.1" || n.starts_with("127.")
}

pub fn is_private_ipv4(ip: &str) -> bool {
    let Ok(v4) = Ipv4Addr::from_str(ip) else {
        return false;
    };
    let [a, b, _, _] = v4.octets();
    a == 10 || (a == 172 && (16..=31).contains(&b)) || (a == 192 && b == 168)
}

pub fn is_blocked_ipv4(ip: &str) -> bool {
    let Ok(v4) = Ipv4Addr::from_str(ip) else {
        return true;
    };
    let [a, b, c, _] = v4.octets();
    if a == 0 { return true; }
    if a == 10 { return true; }
    if a == 100 && (64..=127).contains(&b) { return true; }
    if a == 127 { return true; }
    if a == 169 && b == 254 { return true; }
    if a == 172 && (16..=31).contains(&b) { return true; }
    if a == 192 && b == 0 && c == 0 { return true; }
    if a == 192 && b == 168 { return true; }
    if a == 198 && (b == 18 || b == 19) { return true; }
    if a >= 224 { return true; }
    false
}

pub fn is_blocked_remote_ip(ip: &str) -> bool {
    let n = normalize_ip(ip);
    if n.is_empty() {
        return true;
    }
    if Ipv4Addr::from_str(&n).is_ok() {
        return is_blocked_ipv4(&n);
    }
    let Ok(v6) = Ipv6Addr::from_str(&n) else {
        return true;
    };
    if v6.is_unspecified() || v6.is_loopback() {
        return true;
    }
    if let Some(v4) = v6.to_ipv4_mapped() {
        return is_blocked_ipv4(&v4.to_string());
    }
    let segs = v6.segments();
    // fc00::/7 (ULA)
    if (segs[0] & 0xfe00) == 0xfc00 {
        return true;
    }
    // fe80::/10 (link-local)
    if (segs[0] & 0xffc0) == 0xfe80 {
        return true;
    }
    // 64:ff9b::/96 (NAT64)
    if segs[0] == 0x0064 && segs[1] == 0xff9b {
        return true;
    }
    // 2002::/16 (6to4)
    if segs[0] == 0x2002 {
        return true;
    }
    false
}

pub fn is_private_peer(ip: &str) -> bool {
    let n = normalize_ip(ip);
    if is_loopback(&n) {
        return true;
    }
    if let Some(v4_str) = n.strip_prefix("::ffff:") {
        return is_private_ipv4(v4_str);
    }
    if Ipv4Addr::from_str(&n).is_ok() {
        return is_private_ipv4(&n);
    }
    if let Ok(v6) = Ipv6Addr::from_str(&n) {
        let segs = v6.segments();
        return (segs[0] & 0xfe00) == 0xfc00 || (segs[0] & 0xffc0) == 0xfe80;
    }
    false
}

pub fn parse_host(host_header: &str) -> String {
    let raw = host_header.trim().to_ascii_lowercase();
    if raw.is_empty() {
        return String::new();
    }
    if raw.starts_with('[') {
        if let Some(end) = raw.find(']') {
            return raw[..=end].to_string();
        }
        return raw;
    }
    raw.split(':').next().unwrap_or("").to_string()
}

pub fn get_lan_addresses() -> Vec<String> {
    use once_cell::sync::Lazy;
    use std::sync::Mutex;
    use std::time::Instant;

    static LAN_CACHE: Lazy<Mutex<Option<(Instant, Vec<String>)>>> = Lazy::new(|| Mutex::new(None));
    if let Ok(guard) = LAN_CACHE.lock() {
        if let Some((at, ref cached)) = *guard {
            if at.elapsed() < Duration::from_secs(10) {
                return cached.clone();
            }
        }
    }

    let mut out = Vec::new();
    if let Ok(ifaces) = if_addrs::get_if_addrs() {
        for iface in ifaces {
            if iface.is_loopback() {
                continue;
            }
            if let IpAddr::V4(v4) = iface.ip() {
                if v4.is_link_local() {
                    continue;
                }
                let s = v4.to_string();
                if !out.contains(&s) {
                    out.push(s);
                }
            }
        }
    }
    if let Ok(mut guard) = LAN_CACHE.lock() {
        *guard = Some((Instant::now(), out.clone()));
    }
    out
}

#[derive(Debug, Clone)]
pub struct ValidatedUrl {
    pub parsed: Url,
    pub address: IpAddr,
}

pub async fn assert_safe_url(raw_url: &str) -> Result<ValidatedUrl, String> {
    assert_safe_url_with_resolver(raw_url, |host, port| async move {
        let addrs = tokio::net::lookup_host((host.as_str(), port))
            .await
            .map_err(|_| "Could not resolve hostname.".to_string())?;
        Ok(addrs.map(|sa| sa.ip()).collect::<Vec<_>>())
    })
    .await
}

pub async fn assert_safe_url_with_resolver<F, Fut>(
    raw_url: &str,
    resolver: F,
) -> Result<ValidatedUrl, String>
where
    F: FnOnce(String, u16) -> Fut,
    Fut: std::future::Future<Output = Result<Vec<IpAddr>, String>>,
{
    let parsed = Url::parse(raw_url.trim())
        .map_err(|_| "Enter a valid http:// or https:// URL.".to_string())?;
    let scheme = parsed.scheme();
    if scheme != "http" && scheme != "https" {
        return Err("Only http:// and https:// URLs are supported.".to_string());
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("URLs with embedded credentials are not supported.".to_string());
    }
    let host_raw = parsed.host_str().unwrap_or("");
    let host = normalize_ip(host_raw);
    if host.is_empty() || host == "localhost" || host.ends_with(".localhost") {
        return Err("Private or local network URLs are blocked.".to_string());
    }
    if let Ok(ip) = IpAddr::from_str(&host) {
        if is_blocked_remote_ip(&ip.to_string()) {
            return Err("Private or local network URLs are blocked.".to_string());
        }
        return Ok(ValidatedUrl { parsed, address: ip });
    }

    let port = parsed.port_or_known_default().unwrap_or(80);
    let ips = resolver(host, port).await?;
    if ips.is_empty() {
        return Err("Could not resolve hostname.".to_string());
    }
    for ip in &ips {
        if is_blocked_remote_ip(&ip.to_string()) {
            return Err("Private or local network URLs are blocked.".to_string());
        }
    }
    Ok(ValidatedUrl {
        parsed,
        address: ips[0],
    })
}

pub struct PinnedHttpResponse {
    pub response: reqwest::Response,
    pub final_url: String,
    pub address: IpAddr,
}

pub async fn open_pinned_http(
    raw_url: &str,
    method: reqwest::Method,
    extra_headers: &[(String, String)],
    max_redirects: usize,
    timeout_ms: u64,
) -> Result<PinnedHttpResponse, String> {
    open_pinned_http_inner(raw_url, method, extra_headers, max_redirects, timeout_ms, false).await
}

pub async fn open_pinned_http_stream(
    raw_url: &str,
    method: reqwest::Method,
    extra_headers: &[(String, String)],
    max_redirects: usize,
    connect_timeout_ms: u64,
) -> Result<PinnedHttpResponse, String> {
    open_pinned_http_inner(raw_url, method, extra_headers, max_redirects, connect_timeout_ms, true).await
}

async fn open_pinned_http_inner(
    raw_url: &str,
    method: reqwest::Method,
    extra_headers: &[(String, String)],
    max_redirects: usize,
    timeout_ms: u64,
    streaming: bool,
) -> Result<PinnedHttpResponse, String> {
    let mut current_url = raw_url.to_string();

    for hop in 0..=max_redirects {
        let validated = assert_safe_url(&current_url).await?;
        let port = validated.parsed.port_or_known_default().unwrap_or(80);
        let host = validated.parsed.host_str().unwrap_or("").to_string();
        let sock_addr = SocketAddr::new(validated.address, port);

        let mut builder = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_millis(timeout_ms));

        builder = if streaming {
            // Do NOT set a total .timeout() on media streams, or playback aborts mid-track.
            builder.read_timeout(Duration::from_secs(30))
        } else {
            builder.timeout(Duration::from_millis(timeout_ms.max(15_000)))
        };

        if IpAddr::from_str(&normalize_ip(&host)).is_err() {
            builder = builder.resolve(&host, sock_addr);
        }

        let client = builder
            .build()
            .map_err(|e| format!("HTTP client error: {}", e))?;

        let mut hdrs = HeaderMap::new();
        hdrs.insert(
            reqwest::header::USER_AGENT,
            HeaderValue::from_static("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/131.0.0.0 Safari/537.36"),
        );
        for (k, v) in extra_headers {
            if let (Ok(hn), Ok(hv)) = (
                HeaderName::from_bytes(k.as_bytes()),
                HeaderValue::from_str(v),
            ) {
                hdrs.insert(hn, hv);
            }
        }

        let resp = client
            .request(method.clone(), validated.parsed.as_str())
            .headers(hdrs)
            .send()
            .await
            .map_err(|e| {
                if e.is_timeout() {
                    "Remote server timed out.".to_string()
                } else {
                    format!("Remote request failed: {}", e)
                }
            })?;

        let status = resp.status().as_u16();
        if matches!(status, 301 | 302 | 303 | 307 | 308) {
            if let Some(loc) = resp.headers().get(reqwest::header::LOCATION).and_then(|v| v.to_str().ok()) {
                if hop == max_redirects {
                    return Err("Too many redirects.".to_string());
                }
                let next_url = validated
                    .parsed
                    .join(loc)
                    .map_err(|_| "Invalid redirect URL.".to_string())?;
                current_url = next_url.to_string();
                continue;
            }
        }

        return Ok(PinnedHttpResponse {
            response: resp,
            final_url: validated.parsed.to_string(),
            address: validated.address,
        });
    }

    Err("Too many redirects.".to_string())
}
