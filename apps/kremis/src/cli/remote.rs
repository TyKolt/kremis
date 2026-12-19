//! # Client mode
//!
//! redb lets one process open a database. While a `kremis server` holds one,
//! CLI commands on the same database go through that server instead of
//! failing: the server publishes its address in `<database>.endpoint`
//! ([`crate::endpoint`]).
//!
//! - Read-only commands load a snapshot of the graph from `POST /export` (the
//!   canonical `KREX` bytes) and run their usual code on it, so their output
//!   is the same as when they open the database themselves.
//! - `ingest` sends its signals to `POST /signals`, which applies them with
//!   the same `ingest_sequence` the CLI uses.
//!
//! The server is local: the endpoint file only ever names a loopback or
//! bound address of this machine. The client speaks the small subset of
//! HTTP/1.1 it needs over a plain socket, synchronously, like the commands
//! that call it.

use crate::endpoint::{endpoint_path, read};
use base64::Engine;
use kremis_core::export::import_canonical;
use kremis_core::{KremisError, Session, Signal};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::time::Duration;

/// Time allowed to connect to the local server.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(2);
/// Time allowed between two reads of a response.
const READ_TIMEOUT: Duration = Duration::from_secs(30);

/// The server holding a database, reachable from this process.
pub struct Remote {
    url: String,
    addr: SocketAddr,
    api_key: Option<String>,
}

impl Remote {
    /// The server named by the endpoint file of `database`, if it answers
    /// `GET /health`. A file left behind by a crashed server yields `None`.
    pub fn find(database: &Path) -> Option<Self> {
        let endpoint = read(&endpoint_path(database))?;
        let addr: SocketAddr = endpoint.url.strip_prefix("http://")?.parse().ok()?;
        let (config, _) = crate::config::AppConfig::load();
        let remote = Self {
            url: endpoint.url,
            addr,
            api_key: config.security.api_key,
        };
        let (status, _) = remote.request("GET", "/health", None).ok()?;
        (status == 200).then_some(remote)
    }

    /// Base URL of the server, for messages.
    pub fn url(&self) -> &str {
        &self.url
    }

    /// A snapshot of the served graph, loaded in memory.
    pub fn snapshot(&self) -> Result<Session, KremisError> {
        let response = self.post_json("/export", &serde_json::json!({}))?;
        let data = response["data"]
            .as_str()
            .ok_or_else(|| server_error(&response, "export returned no data"))?;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(data)
            .map_err(|e| KremisError::SerializationError(format!("Export from server: {e}")))?;
        let (graph, _) = import_canonical(&bytes)?;
        Ok(Session::with_graph(graph))
    }

    /// Ingest `signals` as one sequence; returns the node and edge counts
    /// afterwards.
    pub fn ingest(&self, signals: &[Signal]) -> Result<(usize, usize), KremisError> {
        let body = serde_json::json!({
            "signals": signals
                .iter()
                .map(|s| serde_json::json!({
                    "entity_id": s.entity.0,
                    "attribute": s.attribute.as_str(),
                    "value": s.value.as_str(),
                }))
                .collect::<Vec<_>>(),
        });
        let body = serde_json::to_vec(&body)
            .map_err(|e| KremisError::SerializationError(e.to_string()))?;
        // The server parses one request at a time up to a fixed size. A batch
        // above it is refused whole rather than split: splitting would apply
        // it in several transactions, and a retry after a partial failure
        // would add the weight of the edges already written a second time.
        if body.len() > crate::api::MAX_BODY_BYTES {
            return Err(KremisError::SerializationError(format!(
                "the signals take {} bytes as JSON, over the {} bytes the server at {} \
                 accepts in one request: split the file, or stop the server and ingest again",
                body.len(),
                crate::api::MAX_BODY_BYTES,
                self.url
            )));
        }
        let response = self.json("POST", "/signals", Some(&body))?;
        if response["success"] != serde_json::json!(true) {
            return Err(server_error(&response, "ingest failed"));
        }
        let status = self.get_json("/status")?;
        let count = |field: &str| {
            status[field]
                .as_u64()
                .map(|n| n as usize)
                .ok_or_else(|| server_error(&status, "status returned no counts"))
        };
        Ok((count("node_count")?, count("edge_count")?))
    }

    fn get_json(&self, path: &str) -> Result<serde_json::Value, KremisError> {
        self.json("GET", path, None)
    }

    fn post_json(
        &self,
        path: &str,
        body: &serde_json::Value,
    ) -> Result<serde_json::Value, KremisError> {
        let body =
            serde_json::to_vec(body).map_err(|e| KremisError::SerializationError(e.to_string()))?;
        self.json("POST", path, Some(&body))
    }

    fn json(
        &self,
        method: &str,
        path: &str,
        body: Option<&[u8]>,
    ) -> Result<serde_json::Value, KremisError> {
        let (status, body) = self.request(method, path, body)?;
        let value: serde_json::Value = serde_json::from_slice(&body).map_err(|e| {
            KremisError::SerializationError(format!(
                "{method} {path}: HTTP {status}, unreadable body: {e}"
            ))
        })?;
        if !(200..300).contains(&status) {
            return Err(server_error(
                &value,
                &format!("{method} {path} returned HTTP {status}"),
            ));
        }
        Ok(value)
    }

    /// One HTTP/1.1 exchange on a fresh connection: status and body.
    fn request(
        &self,
        method: &str,
        path: &str,
        body: Option<&[u8]>,
    ) -> Result<(u16, Vec<u8>), KremisError> {
        let io = |e: std::io::Error| KremisError::IoError(format!("{} {path}: {e}", self.url));
        let mut stream = TcpStream::connect_timeout(&self.addr, CONNECT_TIMEOUT).map_err(io)?;
        stream.set_read_timeout(Some(READ_TIMEOUT)).map_err(io)?;

        let body = body.unwrap_or_default();
        let mut head = format!(
            "{method} {path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nContent-Length: {}\r\n",
            self.addr,
            body.len()
        );
        if !body.is_empty() {
            head.push_str("Content-Type: application/json\r\n");
        }
        if let Some(key) = &self.api_key {
            head.push_str(&format!("Authorization: Bearer {key}\r\n"));
        }
        head.push_str("\r\n");
        stream.write_all(head.as_bytes()).map_err(io)?;
        stream.write_all(body).map_err(io)?;

        // `Connection: close`: the response ends where the stream does.
        let mut raw = Vec::new();
        stream.read_to_end(&mut raw).map_err(io)?;
        parse_response(&raw).ok_or_else(|| {
            KremisError::IoError(format!("{} {path}: malformed HTTP response", self.url))
        })
    }
}

/// Split a complete HTTP/1.1 response into status and body, decoding a
/// chunked body.
fn parse_response(raw: &[u8]) -> Option<(u16, Vec<u8>)> {
    let split = raw.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = std::str::from_utf8(&raw[..split]).ok()?;
    let body = &raw[split + 4..];
    let status: u16 = head.split(' ').nth(1)?.parse().ok()?;
    let chunked = head.lines().any(|line| {
        let line = line.to_ascii_lowercase();
        line.starts_with("transfer-encoding:") && line.contains("chunked")
    });
    let body = if chunked {
        decode_chunked(body)?
    } else {
        body.to_vec()
    };
    Some((status, body))
}

fn decode_chunked(mut data: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let line_end = data.windows(2).position(|w| w == b"\r\n")?;
        let size_field = std::str::from_utf8(&data[..line_end]).ok()?;
        let size_hex = size_field.split(';').next()?.trim();
        let size = usize::from_str_radix(size_hex, 16).ok()?;
        data = &data[line_end + 2..];
        if size == 0 {
            return Some(out);
        }
        out.extend_from_slice(data.get(..size)?);
        data = data.get(size + 2..)?;
    }
}

/// An error carrying the server's own message when it sent one.
fn server_error(response: &serde_json::Value, context: &str) -> KremisError {
    match response["error"].as_str() {
        Some(message) => KremisError::IoError(format!("{context}: {message}")),
        None => KremisError::IoError(context.to_string()),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn plain_response_is_split_into_status_and_body() {
        let raw = b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\n{}";
        assert_eq!(parse_response(raw), Some((200, b"{}".to_vec())));
    }

    #[test]
    fn chunked_response_is_decoded() {
        let raw = b"HTTP/1.1 404 Not Found\r\nTransfer-Encoding: chunked\r\n\r\n3\r\n{\"a\r\n4;x=y\r\n\":1}\r\n0\r\n\r\n";
        assert_eq!(parse_response(raw), Some((404, b"{\"a\":1}".to_vec())));
    }

    #[test]
    fn truncated_or_garbage_responses_are_rejected() {
        assert_eq!(parse_response(b"HTTP/1.1 200 OK\r\n"), None);
        assert_eq!(parse_response(b"garbage\r\n\r\n"), None);
        let truncated = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nff\r\nabc";
        assert_eq!(parse_response(truncated), None);
    }
}
