use std::net::{IpAddr, SocketAddr};

use reqwest::Url;

/// Whether an address can be reached on the public Internet. Loopback,
/// private, link-local, CGNAT, multicast, unspecified and documentation-like
/// reserved ranges are rejected.
pub fn public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let octets = v4.octets();
            if v4.is_private()
                || v4.is_loopback()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_multicast()
                || v4.is_broadcast()
            {
                return false;
            }
            if octets[0] == 0
                || (octets[0] == 100 && (64..=127).contains(&octets[1]))
                || (octets[0] == 198 && (octets[1] == 18 || octets[1] == 19))
                || octets[0] >= 240
            {
                return false;
            }
            true
        }
        IpAddr::V6(v6) => {
            if v6.is_loopback() || v6.is_unspecified() || v6.is_multicast() {
                return false;
            }
            let segments = v6.segments();
            if (segments[0] & 0xfe00) == 0xfc00
                || (segments[0] & 0xffc0) == 0xfe80
                || (segments[0] & 0xffc0) == 0xfec0
            {
                return false;
            }
            match v6.to_ipv4() {
                Some(v4) => public_ip(IpAddr::V4(v4)),
                None => true,
            }
        }
    }
}

fn parse_http_url(raw: &str) -> Result<(Url, String, u16), String> {
    let url = Url::parse(raw.trim()).map_err(|_| "URL is not valid.".to_string())?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err("URL must use http or https.".into());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("URL must not contain credentials.".into());
    }
    let host = url
        .host_str()
        .filter(|host| !host.is_empty())
        .ok_or_else(|| "URL is missing a host.".to_string())?
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_string();
    let port = url
        .port_or_known_default()
        .filter(|port| *port != 0)
        .ok_or_else(|| "URL has an invalid port.".to_string())?;
    Ok((url, host, port))
}

/// Resolve an HTTP(S) URL and return a single address that may be contacted.
/// The caller should pin that address in its HTTP client so a second DNS
/// answer cannot redirect the request to an internal service.
pub async fn resolve_public_url(
    raw: &str,
    allow_private: bool,
) -> Result<(Url, String, SocketAddr), String> {
    let (url, host, port) = parse_http_url(raw)?;
    let lookup_name = host.clone();
    let addresses = tokio::net::lookup_host((lookup_name.as_str(), port))
        .await
        .map_err(|_| format!("Could not resolve {host}."))?
        .collect::<Vec<_>>();
    let mut fallback = None;
    for address in addresses {
        if allow_private || public_ip(address.ip()) {
            // Prefer IPv4 so a host without IPv6 connectivity still works.
            if address.is_ipv4() {
                return Ok((url, host, address));
            }
            if fallback.is_none() {
                fallback = Some(address);
            }
        }
    }
    if let Some(address) = fallback {
        return Ok((url, host, address));
    }
    Err("URL resolves only to a private, loopback or reserved address.".into())
}

#[cfg(test)]
mod tests {
    use super::public_ip;
    use std::net::IpAddr;

    fn ip(value: &str) -> IpAddr {
        value.parse().unwrap()
    }

    #[tokio::test]
    async fn resolves_only_public_targets_unless_opted_in() {
        assert!(super::resolve_public_url("http://127.0.0.1/hook", false)
            .await
            .is_err());
        assert!(
            super::resolve_public_url("http://169.254.169.254/latest", false)
                .await
                .is_err()
        );
        assert!(super::resolve_public_url("http://127.0.0.1/hook", true)
            .await
            .is_ok());
        assert!(super::resolve_public_url("http://[::1]/hook", false)
            .await
            .is_err());
        assert!(super::resolve_public_url("http://[::1]/hook", true)
            .await
            .is_ok());
        assert!(super::resolve_public_url("file:///etc/passwd", false)
            .await
            .is_err());
        assert!(super::resolve_public_url("http://user:pass@example.com", false)
            .await
            .is_err());
    }

    #[test]
    fn blocks_non_public_addresses() {
        for blocked in [
            "127.0.0.1",
            "10.0.0.2",
            "172.16.1.4",
            "192.168.1.9",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "224.0.0.1",
            "::1",
            "fe80::1",
            "fd00::1",
            "::ffff:127.0.0.1",
        ] {
            assert!(!public_ip(ip(blocked)), "{blocked} must be blocked");
        }
        for allowed in ["8.8.8.8", "1.1.1.1", "2606:4700:4700::1111"] {
            assert!(public_ip(ip(allowed)), "{allowed} must be allowed");
        }
    }
}
