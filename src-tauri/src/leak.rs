//! Built-in leak test page.
//!
//! Served by a tiny loopback HTTP server and opened inside the
//! active account webview, so it runs under the same
//! privacy-isolation script as muse.ai. The exit-IP measurement
//! itself is done by the backend through the local forwarder —
//! the exact upstream account traffic uses. Since issue #3 the
//! page ALSO fetches an IP echo from inside the webview itself
//! (cache: no-store) and flags a leak when the webview-measured
//! IP differs from the backend/forwarder one — that catches a
//! webview that never entered the forwarder at all, which the
//! backend probe alone cannot see. It shows what
//! a website sees: exit IP (+ approximate
//! country from a public IP-info service), timezone/offset,
//! language, geolocation status and WebRTC status, with a plain
//! verdict against the selected VPN profile.
//!
//! DNS resolver identity is not tested: doing that needs a
//! third-party DNS-leak service with unique hostnames. Domain names
//! are forwarded unresolved through the VPN/manual proxy by the
//! forwarder, so resolution happens at the route's end; the page
//! says this honestly instead of faking a result. The only
//! external calls are the IP echo / IP-info lookups, which receive
//! nothing but the exit IP they already see.

use std::io::{Read, Write};
use std::net::TcpListener;

/// Verdict for one leak-test run, computed from what the page saw.
/// Kept in Rust (unit-tested); the page mirrors this logic in JS.
#[derive(Debug, Clone, PartialEq, Eq)]
// Mirrored by the leak page's JS verdict; kept unit-tested here so the
// two implementations cannot drift silently.
#[allow(dead_code)]
pub enum LeakVerdict {
    /// VPN/manual route and the exit IP differs from direct, and
    /// the presented timezone matches the expected one.
    MatchesRoute,
    /// Exit IP equals the direct IP on a VPN/manual route: leak.
    IpLeak,
    /// Timezone presented does not match the route location.
    TimezoneMismatch,
    /// Direct route and the presented timezone matches what isolation
    /// should present (the selected profile's, or system when there
    /// is no profile / System mode): as expected.
    DirectAsExpected,
    /// Not enough data to judge.
    Unknown,
}

#[allow(dead_code)]
pub fn verdict(
    route_is_vpn_or_manual: bool,
    exit_ip: Option<&str>,
    direct_ip: Option<&str>,
    presented_timezone: Option<&str>,
    expected_timezone: Option<&str>,
) -> LeakVerdict {
    if !route_is_vpn_or_manual {
        // Direct still presents the selected profile's timezone in
        // Auto mode, so a mismatch here is the fingerprint leak the
        // owner caught (system timezone next to a profile language).
        if let (Some(presented), Some(expected)) = (presented_timezone, expected_timezone) {
            if presented != expected {
                return LeakVerdict::TimezoneMismatch;
            }
        }
        return LeakVerdict::DirectAsExpected;
    }
    match (exit_ip, direct_ip) {
        (Some(exit), Some(direct)) if crate::route::same_ip(exit, direct) => {
            return LeakVerdict::IpLeak
        }
        (Some(_), Some(_)) => {}
        _ => return LeakVerdict::Unknown,
    }
    if let (Some(presented), Some(expected)) = (presented_timezone, expected_timezone) {
        if presented != expected {
            return LeakVerdict::TimezoneMismatch;
        }
    }
    LeakVerdict::MatchesRoute
}

/// Is the measured exit IP the direct IP the page was opened
/// with? Computed here with `route::same_ip`, not by string
/// compare in the page: different spellings of one IPv6 address
/// (2001:db8::1 vs 2001:0db8:0:0:0:0:0:1) are the same leak.
fn same_as_direct(exit_ip: &str, path: &str) -> bool {
    let Some(query) = path.split_once('?').map(|(_, query)| query) else {
        return false;
    };
    let Some(encoded) = query
        .split('&')
        .find_map(|pair| pair.strip_prefix("directIp="))
    else {
        return false;
    };
    // IPs need only %3A (':') decoded; anything else stays as-is
    // and simply will not parse as the same address.
    let direct = encoded.replace("%3A", ":").replace("%3a", ":");
    !direct.is_empty() && crate::route::same_ip(exit_ip, &direct)
}

/// Start the loopback leak-test server; returns its port. Serves
/// the static page, plus `/exit-ip`: a fresh backend probe of the
/// public IP through `forwarder_proxy_url` (the same SOCKS5
/// forwarder every account webview uses), so the measured exit
/// is the account route's exit by construction. While the
/// forwarder is Blocked the probe fails — fail-closed, no number
/// is invented. Query parameters on the page carry the expected
/// values from the app (route kind, direct IP, expected
/// timezone) so the page can render a verdict.
pub fn start_server(forwarder_proxy_url: String) -> Result<u16, String> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let proxy_url = forwarder_proxy_url.clone();
            std::thread::spawn(move || {
                // A stalled client must not pin a thread forever.
                let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(5)));
                let mut buf = [0u8; 4096];
                let read = stream.read(&mut buf).unwrap_or(0);
                let request = String::from_utf8_lossy(&buf[..read]);
                // DNS-rebinding guard: this loopback server answers
                // only requests addressed to loopback itself. A
                // public site whose hostname resolves to 127.0.0.1
                // must not be able to read the exit IP same-origin.
                // Exactly one Host header, and it must be
                // loopback: a second Host must not smuggle a
                // loopback value past a rebinding name.
                let hosts: Vec<&str> = request
                    .lines()
                    .skip(1)
                    .filter_map(|line| line.split_once(':'))
                    .filter(|(name, _)| name.eq_ignore_ascii_case("host"))
                    .map(|(_, value)| value.trim())
                    .collect();
                let host_ok = hosts.len() == 1
                    && matches!(
                        hosts[0]
                            .rsplit_once(':')
                            .map(|(h, _)| h)
                            .unwrap_or(hosts[0]),
                        "127.0.0.1" | "localhost" | "[::1]"
                    );
                let path = request
                    .lines()
                    .next()
                    .and_then(|line| line.split_whitespace().nth(1))
                    .unwrap_or("/");
                let (status, content_type, body) = if !host_ok {
                    ("403 Forbidden", "text/plain", "forbidden".to_string())
                } else if path == "/exit-ip" || path.starts_with("/exit-ip?") {
                    match crate::ip::probe_public_ip(Some(&proxy_url)) {
                        Ok(ip) => {
                            let location = crate::ip::probe_location(&proxy_url, &ip)
                                .unwrap_or_else(|| "Belum diketahui".to_string());
                            (
                                "200 OK",
                                "application/json",
                                format!(
                                    "{{\"ip\":{},\"location\":{},\"sameAsDirect\":{}}}",
                                    serde_json::to_string(&ip).unwrap_or_default(),
                                    serde_json::to_string(&location).unwrap_or_default(),
                                    same_as_direct(&ip, path)
                                ),
                            )
                        }
                        Err(e) => (
                            "502 Bad Gateway",
                            "application/json",
                            format!(
                                "{{\"error\":{}}}",
                                serde_json::to_string(&e).unwrap_or_default()
                            ),
                        ),
                    }
                } else if path == "/leak" || path.starts_with("/leak?") {
                    ("200 OK", "text/html; charset=utf-8", PAGE_HTML.to_string())
                } else {
                    ("404 Not Found", "text/plain", "not found".to_string())
                };
                let response = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(response.as_bytes());
            });
        }
    });
    Ok(port)
}

const PAGE_HTML: &str = include_str!("../pages/uji-kebocoran.html");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_probes_ip_inside_webview() {
        assert!(PAGE_HTML.contains("api.ipify.org"));
        assert!(PAGE_HTML.contains("webIp !== exitIp"));
        assert!(PAGE_HTML.contains("cache: 'no-store'"));
    }

    #[test]
    fn verdict_logic() {
        assert_eq!(
            verdict(
                true,
                Some("198.51.100.9"),
                Some("203.0.113.7"),
                Some("Asia/Singapore"),
                Some("Asia/Singapore")
            ),
            LeakVerdict::MatchesRoute
        );
        assert_eq!(
            verdict(
                true,
                Some("203.0.113.7"),
                Some("203.0.113.7"),
                Some("Asia/Singapore"),
                Some("Asia/Singapore")
            ),
            LeakVerdict::IpLeak
        );
        assert_eq!(
            verdict(
                true,
                Some("198.51.100.9"),
                Some("203.0.113.7"),
                Some("Asia/Jakarta"),
                Some("Asia/Singapore")
            ),
            LeakVerdict::TimezoneMismatch
        );
        assert_eq!(
            verdict(
                false,
                Some("203.0.113.7"),
                Some("203.0.113.7"),
                Some("Asia/Jakarta"),
                None
            ),
            LeakVerdict::DirectAsExpected
        );
        // Direct with a selected SG profile must present Singapore
        // even with the VPN off; the system timezone is a leak.
        assert_eq!(
            verdict(
                false,
                Some("203.0.113.7"),
                Some("203.0.113.7"),
                Some("Asia/Jakarta"),
                Some("Asia/Singapore")
            ),
            LeakVerdict::TimezoneMismatch
        );
        assert_eq!(
            verdict(
                false,
                Some("203.0.113.7"),
                Some("203.0.113.7"),
                Some("Asia/Singapore"),
                Some("Asia/Singapore")
            ),
            LeakVerdict::DirectAsExpected
        );
        assert_eq!(
            verdict(true, None, Some("203.0.113.7"), None, None),
            LeakVerdict::Unknown
        );
    }

    #[test]
    fn same_ip_verdict_is_computed_in_rust_not_string_compare() {
        // Different spellings of one IPv6 address must still read
        // as a leak; the page used to compare raw strings.
        assert!(same_as_direct(
            "2001:db8:0:0:0:0:0:1",
            "/exit-ip?directIp=2001%3Adb8%3A%3A1"
        ));
        assert!(!same_as_direct(
            "2001:db8::2",
            "/exit-ip?directIp=2001%3Adb8%3A%3A1"
        ));
        assert!(!same_as_direct("203.0.113.9", "/exit-ip"));
        // The page asks the backend instead of comparing strings.
        assert!(PAGE_HTML.contains("sameAsDirect"));
        assert!(!PAGE_HTML.contains("exitIp === directIp"));
    }

    #[test]
    fn server_serves_page() {
        let port = start_server("socks5://127.0.0.1:1".to_string()).unwrap();
        let body = ureq::get(&format!("http://127.0.0.1:{port}/leak"))
            .call()
            .unwrap()
            .into_string()
            .unwrap();
        assert!(body.contains("Uji kebocoran"));
        // Backend endpoint plus in-webview echo probe (issue #3).
        assert!(body.contains("/exit-ip"));
        assert!(body.contains("api.ipify.org?format=json"));
    }

    #[test]
    fn server_refuses_rebinding_host_and_unknown_paths() {
        use std::io::{Read, Write};
        let port = start_server("socks5://127.0.0.1:1".to_string()).unwrap();
        let raw = |request: &str| -> String {
            let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
            stream.write_all(request.as_bytes()).unwrap();
            let mut out = String::new();
            stream.read_to_string(&mut out).unwrap();
            out
        };
        // A public hostname resolving to loopback (DNS rebinding)
        // must not get the page or the exit-IP endpoint.
        let rebound = raw(&format!(
            "GET /exit-ip HTTP/1.1\r\nHost: evil.example:{port}\r\n\r\n"
        ));
        assert!(rebound.contains("403"), "{rebound}");
        let missing = raw(&format!(
            "GET /nope HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n"
        ));
        assert!(missing.contains("404"), "{missing}");
    }

    #[test]
    fn exit_ip_probe_fails_closed_when_forwarder_unreachable() {
        // Port 1 refuses: like the forwarder in Blocked mode, the
        // probe must error instead of inventing an exit IP.
        let port = start_server("socks5://127.0.0.1:1".to_string()).unwrap();
        let err = ureq::get(&format!("http://127.0.0.1:{port}/exit-ip"))
            .call()
            .unwrap_err();
        match err {
            ureq::Error::Status(code, response) => {
                assert_eq!(code, 502);
                assert!(response.into_string().unwrap().contains("error"));
            }
            other => panic!("expected 502, got {other}"),
        }
    }
}
