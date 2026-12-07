//! Realtime updates over WebSockets. The app publishes broadcasts to a Pusher-protocol server
//! (Reverb: `reverb:start`, Laravel Cloud's managed Reverb, or any Pusher-compatible server) at
//! `REVERB_SCHEME://REVERB_HOST:REVERB_PORT`; browsers connect to `REVERB_PUBLIC_URL`, or the same
//! address when that's unset. Browsers learn where to connect from the shared `realtime` prop at
//! runtime, so one build works on every host.

use laravel::config::Section;
use laravel::config::broadcasting::{Broadcasting, ConnectionConfig};
use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Clone, Section)]
pub struct RealtimeConfig {
    /// Where browsers open the WebSocket, such as `wss://ws.example.com`, when it isn't the address
    /// the app publishes to (inside Docker, for example, the app reaches `http://reverb:8080`).
    #[env("REVERB_PUBLIC_URL")]
    pub public_url: Option<String>,
}

/// What the browser needs to connect: never the app secret.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct RealtimeClient {
    pub key: String,
    pub host: String,
    pub port: u16,
    pub tls: bool,
}

impl RealtimeClient {
    /// `wss://ws.example.com:443`, for the content security policy's `connect-src`.
    pub fn websocket_origin(&self) -> String {
        let scheme = if self.tls { "wss" } else { "ws" };
        let host = match self.host.contains(':') {
            true => format!("[{}]", self.host),
            false => self.host.clone(),
        };

        format!("{scheme}://{host}:{}", self.port)
    }
}

/// The connection details for browsers, or `None` when broadcasting doesn't go to a WebSocket
/// server (`BROADCAST_CONNECTION=log` or `discard`), in which case pages simply aren't live.
pub fn client() -> Option<RealtimeClient> {
    let config = laravel::config();
    let broadcasting = config.section::<Broadcasting>();

    let Some(ConnectionConfig::Reverb(reverb)) = broadcasting.connections.get(&broadcasting.default) else {
        return None;
    };

    let public_url = config.section::<RealtimeConfig>().public_url.clone();

    parse(public_url.as_deref().unwrap_or(&reverb.endpoint), &reverb.key)
}

/// `wss://ws.example.com` → host `ws.example.com`, port 443, TLS. Accepts `http(s)` and `ws(s)`.
pub fn parse(url: &str, key: &str) -> Option<RealtimeClient> {
    let (rest, tls) = match url.trim().split_once("://")? {
        ("https" | "wss", rest) => (rest, true),
        ("http" | "ws", rest) => (rest, false),
        _ => return None,
    };

    let authority = rest.split('/').next().filter(|authority| !authority.is_empty())?;
    let default_port = if tls { 443 } else { 80 };

    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) if !port.contains(']') => (host, port.parse().ok()?),
        _ => (authority, default_port),
    };

    Some(RealtimeClient {
        key: key.to_owned(),
        host: host.trim_start_matches('[').trim_end_matches(']').to_owned(),
        port,
        tls,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_scheme_host_and_port() {
        let client = parse("wss://ws.example.com", "key").unwrap();
        assert_eq!(
            (client.host.as_str(), client.port, client.tls),
            ("ws.example.com", 443, true)
        );

        let client = parse("http://localhost:8080", "key").unwrap();
        assert_eq!(
            (client.host.as_str(), client.port, client.tls),
            ("localhost", 8080, false)
        );

        let client = parse("http://[::1]:9000/", "key").unwrap();
        assert_eq!((client.host.as_str(), client.port), ("::1", 9000));
    }

    #[test]
    fn rejects_other_schemes() {
        assert_eq!(parse("ftp://example.com", "key"), None);
        assert_eq!(parse("example.com", "key"), None);
    }
}
