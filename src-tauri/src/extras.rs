//! Extra features: find-in-page, VPN endpoint ping. Scripts run inside the
//! account page only; they never touch other accounts.

use std::net::TcpStream;
use std::time::{Duration, Instant};

pub fn find_script(query: &str) -> String {
    let json = serde_json::to_string(query).unwrap_or_else(|_| "\"\"".into());
    format!("window.find({json}, false, false, true)")
}

/// TCP connect latency to a VPN endpoint (WireGuard is UDP, so
/// this measures reachability+distance, labelled honestly in UI).
pub fn ping_endpoint(host: &str, port: u16) -> Result<u128, String> {
    let addr = format!("{host}:{port}");
    let start = Instant::now();
    let mut last_err = String::new();
    for sock in std::net::ToSocketAddrs::to_socket_addrs(&addr.as_str())
        .map_err(|e| format!("Alamat server {host} tidak ditemukan: {e}"))?
    {
        match TcpStream::connect_timeout(&sock, Duration::from_secs(3)) {
            Ok(_) => return Ok(start.elapsed().as_millis()),
            Err(e) => last_err = e.to_string(),
        }
    }
    Err(format!("Server tidak menjawab: {last_err}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ping_localhost() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        assert!(ping_endpoint("127.0.0.1", port).is_ok());
    }
}
