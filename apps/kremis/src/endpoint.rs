//! # Endpoint file
//!
//! redb lets a single process open a database, so the process serving it is
//! the one every other local client has to talk to. A running `kremis server`
//! publishes the address it listens on in a small JSON file next to its
//! database, `<database>.endpoint`, so that clients find it without being told
//! the port:
//!
//! ```json
//! {"url":"http://127.0.0.1:54321","pid":4242,"version":"x.y.z"}
//! ```
//!
//! The MCP bridge (`apps/kremis-mcp`) reads the same file. The file is written
//! once the listener is bound and removed on shutdown; a file left behind by a
//! crash is recognised as stale because nothing answers at its `url`.

use serde::{Deserialize, Serialize};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::path::{Path, PathBuf};

/// Contents of an endpoint file.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Endpoint {
    /// Base URL of the server, e.g. `http://127.0.0.1:54321`.
    pub url: String,
    /// Process id of the server that wrote the file.
    pub pid: u32,
    /// Version of the `kremis` binary that wrote the file.
    pub version: String,
}

/// Path of the endpoint file for `database`: the database path with
/// `.endpoint` appended (`kremis.db` → `kremis.db.endpoint`).
#[must_use]
pub fn endpoint_path(database: &Path) -> PathBuf {
    with_suffix(database, ".endpoint")
}

/// Base URL a local client uses to reach a listener bound to `addr`.
///
/// An unspecified address (`0.0.0.0`, `::`) is reached on loopback. The IPv4
/// loopback is written as `127.0.0.1`, never `localhost`: on Windows
/// `localhost` resolves to `::1` first, and every new connection waits for the
/// IPv6 attempt to fail before falling back.
#[must_use]
pub fn local_url(addr: SocketAddr) -> String {
    let ip = match addr.ip() {
        IpAddr::V4(ip) if ip.is_unspecified() => IpAddr::V4(Ipv4Addr::LOCALHOST),
        IpAddr::V6(ip) if ip.is_unspecified() => IpAddr::V6(Ipv6Addr::LOCALHOST),
        ip => ip,
    };
    format!("http://{}", SocketAddr::new(ip, addr.port()))
}

/// Write `endpoint` to `path`, replacing any previous file.
///
/// The content goes to a temporary file first and is renamed into place, so a
/// reader never sees a half-written file.
pub fn write(path: &Path, endpoint: &Endpoint) -> std::io::Result<()> {
    let tmp = with_suffix(path, ".tmp");
    let json = serde_json::to_vec(endpoint).map_err(std::io::Error::other)?;
    std::fs::write(&tmp, json)?;
    std::fs::rename(&tmp, path)
}

/// Read an endpoint file. `None` if it is missing or not a valid endpoint.
#[must_use]
pub fn read(path: &Path) -> Option<Endpoint> {
    let data = std::fs::read(path).ok()?;
    serde_json::from_slice(&data).ok()
}

/// Remove the endpoint file, but only if it still names process `pid`.
///
/// Another server may have replaced the file since this one wrote it; that
/// file is not this process's to delete.
pub fn remove_if_owned(path: &Path, pid: u32) -> std::io::Result<()> {
    match read(path) {
        Some(endpoint) if endpoint.pid == pid => std::fs::remove_file(path),
        _ => Ok(()),
    }
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut os = path.as_os_str().to_owned();
    os.push(suffix);
    PathBuf::from(os)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn endpoint_path_appends_to_the_database_name() {
        assert_eq!(
            endpoint_path(Path::new("data/kremis.db")),
            PathBuf::from("data/kremis.db.endpoint")
        );
    }

    #[test]
    fn unspecified_addresses_are_reached_on_loopback() {
        let v4: SocketAddr = "0.0.0.0:8080".parse().unwrap();
        let v6: SocketAddr = "[::]:8080".parse().unwrap();
        let bound: SocketAddr = "192.168.1.5:9000".parse().unwrap();
        assert_eq!(local_url(v4), "http://127.0.0.1:8080");
        assert_eq!(local_url(v6), "http://[::1]:8080");
        assert_eq!(local_url(bound), "http://192.168.1.5:9000");
    }

    #[test]
    fn write_read_and_owned_removal() {
        let dir = tempfile::tempdir().unwrap();
        let path = endpoint_path(&dir.path().join("kremis.db"));
        let endpoint = Endpoint {
            url: "http://127.0.0.1:1234".to_string(),
            pid: 42,
            version: "0.0.0".to_string(),
        };
        write(&path, &endpoint).unwrap();
        assert_eq!(read(&path), Some(endpoint));

        // A different process does not remove the file...
        remove_if_owned(&path, 43).unwrap();
        assert!(path.exists());
        // ...the owner does.
        remove_if_owned(&path, 42).unwrap();
        assert!(!path.exists());
        // Removing an absent file is not an error.
        remove_if_owned(&path, 42).unwrap();
    }

    #[test]
    fn garbage_is_not_an_endpoint() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.endpoint");
        std::fs::write(&path, b"not json").unwrap();
        assert_eq!(read(&path), None);
    }
}
