//! End to end: `kremis-mcp` with no `KREMIS_URL` starts the server for its
//! database on first use, and a second bridge on the same database shares
//! that server instead of fighting it for the redb lock.
//!
//! Runs the real binaries: `kremis-mcp` as Cargo supplies it to this test,
//! and `kremis` built by the test itself from the same sources.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::OnceLock;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

const REPLY_TIMEOUT: Duration = Duration::from_secs(60);

/// The `kremis` binary, built from this checkout, once for all the tests in
/// this file.
///
/// Cargo hands a test only its own package's binaries. Picking up a `kremis`
/// that happens to sit in the target directory would fail on a clean
/// checkout, and on a dirty one would test another revision. So the tests ask
/// Cargo to build it (a no-op when it is current) and use the path Cargo
/// reports.
///
/// Once, because the tests run in parallel and each of them used to ask. On
/// macOS, Cargo 1.100 copies a binary into the target directory where other
/// platforms hard-link it (`_link_or_copy` in `cargo-util`), so every
/// `cargo build` removes that copy and writes it again, even one that compiles
/// nothing. A test whose own build had returned could start its server in
/// that gap, and the path Cargo had just reported was "No such file or
/// directory".
fn kremis_bin() -> PathBuf {
    static KREMIS: OnceLock<PathBuf> = OnceLock::new();
    KREMIS.get_or_init(build_kremis).clone()
}

fn build_kremis() -> PathBuf {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = Command::new(env!("CARGO"))
        .current_dir(&workspace)
        .args([
            "build",
            "--package",
            "kremis",
            "--bin",
            "kremis",
            "--message-format=json",
        ])
        .stderr(Stdio::inherit())
        .output()
        .expect("run cargo build");
    assert!(
        output.status.success(),
        "cargo build --package kremis failed"
    );
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|message| message["reason"] == "compiler-artifact")
        .filter(|message| message["target"]["kind"] == json!(["bin"]))
        .find_map(|message| message["executable"].as_str().map(PathBuf::from))
        .expect("cargo reported no kremis executable")
}

/// A running `kremis-mcp` and the lines it writes on stdout.
struct Bridge {
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<String>,
}

impl Bridge {
    fn start(database: &Path, kremis: &Path) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_kremis-mcp"))
            .env_remove("KREMIS_URL")
            .env_remove("KREMIS_API_KEY")
            .env("KREMIS_DATABASE", database)
            .env("KREMIS_BIN", kremis)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn kremis-mcp");
        let stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let (tx, lines) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        let mut bridge = Self {
            child,
            stdin,
            lines,
        };
        bridge.request(
            0,
            "initialize",
            json!({
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": {"name": "auto-server-test", "version": "1"}
            }),
        );
        bridge.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        bridge
    }

    fn send(&mut self, message: &Value) {
        writeln!(self.stdin, "{message}").unwrap();
        self.stdin.flush().unwrap();
    }

    /// Send a request and wait for the reply with the same id.
    fn request(&mut self, id: u64, method: &str, params: Value) -> Value {
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        let deadline = Instant::now() + REPLY_TIMEOUT;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.lines.recv_timeout(left) {
                Ok(line) => {
                    let reply: Value = serde_json::from_str(&line).unwrap();
                    if reply.get("id") == Some(&json!(id)) {
                        return reply;
                    }
                }
                Err(RecvTimeoutError::Timeout) => panic!("no reply to {method} (id {id})"),
                Err(RecvTimeoutError::Disconnected) => panic!("kremis-mcp exited during {method}"),
            }
        }
    }

    /// Call a tool and return the text of its first content item.
    fn call_tool(&mut self, id: u64, name: &str, arguments: Value) -> String {
        let reply = self.request(
            id,
            "tools/call",
            json!({"name": name, "arguments": arguments}),
        );
        reply["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_else(|| panic!("{name} failed: {reply}"))
            .to_string()
    }

    /// Close stdin and wait for the bridge to exit. Returns what is left of
    /// its stdout, so a test can check that the stream ends too.
    fn stop(mut self) -> Receiver<String> {
        drop(self.stdin);
        let deadline = Instant::now() + Duration::from_secs(10);
        while self.child.try_wait().unwrap().is_none() {
            if Instant::now() > deadline {
                let _ = self.child.kill();
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        self.lines
    }
}

/// Whether `lines` reaches end of stream within `within`.
fn ends_within(lines: &Receiver<String>, within: Duration) -> bool {
    let deadline = Instant::now() + within;
    loop {
        match lines.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            Ok(_) => {}
            Err(RecvTimeoutError::Disconnected) => return true,
            Err(RecvTimeoutError::Timeout) => return false,
        }
    }
}

fn endpoint(database: &Path) -> Value {
    let mut path = database.as_os_str().to_owned();
    path.push(".endpoint");
    serde_json::from_slice(&std::fs::read(PathBuf::from(path)).unwrap()).unwrap()
}

/// Stop a server the bridge started (it would otherwise idle for 30 min).
fn kill(pid: u64) {
    assert!(stop(pid), "could not stop server {pid}");
}

fn stop(pid: u64) -> bool {
    let status = if cfg!(windows) {
        Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/F"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
    } else {
        Command::new("kill")
            .arg(pid.to_string())
            .stderr(Stdio::null())
            .status()
    };
    status.is_ok_and(|status| status.success())
}

/// Stops the server a bridge started for `database` when the test ends,
/// however it ends. A test that failed before its own `kill` left the server
/// idling for 30 minutes, and on Windows holding the output pipe the test
/// process inherited from cargo: `cargo test | ...` hung instead of failing.
///
/// Declare it after the temporary directory, so it runs while the endpoint
/// file still exists. It stops only a server that still answers on its port:
/// the PID of one that exited may belong to another process by now.
struct StopServerOnDrop(PathBuf);

impl Drop for StopServerOnDrop {
    fn drop(&mut self) {
        let mut path = self.0.as_os_str().to_owned();
        path.push(".endpoint");
        let Some(endpoint) = std::fs::read(PathBuf::from(path))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        else {
            return;
        };
        let address = endpoint["url"]
            .as_str()
            .and_then(|url| url.strip_prefix("http://"))
            .and_then(|address| address.parse::<SocketAddr>().ok());
        if let (Some(address), Some(pid)) = (address, endpoint["pid"].as_u64())
            && TcpStream::connect_timeout(&address, Duration::from_secs(1)).is_ok()
        {
            stop(pid);
        }
    }
}

#[test]
fn bridges_start_and_share_one_server_per_database() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("memory").join("kremis.db");
    let _server = StopServerOnDrop(database.clone());
    let kremis = kremis_bin();

    // No server exists: the first tool call starts one (and creates the
    // database directory).
    let mut first = Bridge::start(&database, &kremis);
    let text = first.call_tool(
        1,
        "kremis_ingest",
        json!({"entity_id": 1, "attribute": "name", "value": "Alice"}),
    );
    assert!(text.starts_with("Ingested successfully"), "{text}");
    let server = endpoint(&database);
    let pid = server["pid"].as_u64().unwrap();

    // A second bridge on the same database, while the first is still open,
    // finds that server instead of starting a competing one.
    let mut second = Bridge::start(&database, &kremis);
    let status = second.call_tool(1, "kremis_status", json!({}));
    assert!(status.contains("Nodes: 1"), "{status}");
    assert_eq!(endpoint(&database)["pid"].as_u64(), Some(pid));

    first.stop();
    second.stop();

    // The server outlives the bridges that used it: a new bridge picks the
    // same server and the same data.
    let mut third = Bridge::start(&database, &kremis);
    let status = third.call_tool(1, "kremis_status", json!({}));
    assert!(status.contains("Nodes: 1"), "{status}");
    third.stop();

    // If the server dies, the next call starts a new one on the same data.
    kill(pid);
    let mut fourth = Bridge::start(&database, &kremis);
    let status = fourth.call_tool(1, "kremis_status", json!({}));
    assert!(status.contains("Nodes: 1"), "{status}");
    let restarted = endpoint(&database)["pid"].as_u64().unwrap();
    assert_ne!(restarted, pid);
    fourth.stop();

    kill(restarted);
}

/// A server the bridge starts exits at once if another process still holds
/// the database: a server shutting down after its idle timeout or a signal
/// keeps it until it exits, and stops answering before that. The bridge used
/// to start one server and then wait the whole start timeout for an endpoint
/// that never came. It must start again once the database is free.
#[test]
fn a_bridge_starts_again_when_its_server_could_not_open_the_database() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("kremis.db");
    let _server = StopServerOnDrop(database.clone());
    let kremis = kremis_bin();

    // A server holds the database, and its endpoint file is gone: to the
    // bridge it looks like a database no server answers for.
    let mut holder = Command::new(&kremis)
        .arg("--quiet")
        .arg("--database")
        .arg(&database)
        .args(["server", "--port", "0"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("start the server that holds the database");
    let deadline = Instant::now() + REPLY_TIMEOUT;
    let endpoint_file = {
        let mut path = database.as_os_str().to_owned();
        path.push(".endpoint");
        PathBuf::from(path)
    };
    while !endpoint_file.exists() {
        assert!(
            Instant::now() < deadline,
            "the holding server never started"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    std::fs::remove_file(&endpoint_file).unwrap();

    // Free the database two seconds after the bridge's first server has
    // failed to open it, well inside the bridge's start timeout.
    let release = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(2));
        holder.kill().unwrap();
        holder.wait().unwrap();
    });

    let mut bridge = Bridge::start(&database, &kremis);
    let status = bridge.call_tool(1, "kremis_status", json!({}));
    release.join().unwrap();
    assert!(status.contains("Nodes: 0"), "{status}");
    let pid = endpoint(&database)["pid"].as_u64().unwrap();
    bridge.stop();
    kill(pid);
}

/// The server a bridge starts outlives the bridge, so it must not hold the
/// bridge's stdio: those are the MCP client's pipes. On Windows a child
/// inherits every inheritable handle of its parent, and the bridge's stdio
/// handles are inheritable, since that is how the client passed them. A
/// server that kept them left the client reading a stdout that never ended
/// after the bridge had exited, until the server went idle 30 minutes later.
#[test]
fn a_bridge_that_exits_closes_its_stdout_while_its_server_runs() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("kremis.db");
    let _server = StopServerOnDrop(database.clone());
    let kremis = kremis_bin();

    let mut bridge = Bridge::start(&database, &kremis);
    let status = bridge.call_tool(1, "kremis_status", json!({}));
    assert!(status.contains("Nodes: 0"), "{status}");
    let pid = endpoint(&database)["pid"].as_u64().unwrap();

    let stdout = bridge.stop();
    let ended = ends_within(&stdout, Duration::from_secs(10));

    // `kill` fails on a process that is gone: the server was still running
    // when the stream was checked, so it could have held the pipe.
    kill(pid);
    assert!(
        ended,
        "the bridge exited but its stdout did not end: the server it started holds the pipe"
    );
}

/// `kremis_ingest` sends one signal to `POST /signal`, which creates no
/// edge, so an agent using only it got a graph that traverse, path and
/// intersect had nothing to follow in. `kremis_ingest_sequence` sends the
/// signals to `POST /signals`, which links each one to the next.
#[test]
fn a_sequence_through_the_bridge_creates_the_edge_traverse_follows() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("kremis.db");
    let _server = StopServerOnDrop(database.clone());
    let kremis = kremis_bin();
    let mut bridge = Bridge::start(&database, &kremis);

    for (request, entity, name) in [(1, 1, "Alice"), (2, 2, "Bob")] {
        let text = bridge.call_tool(
            request,
            "kremis_ingest",
            json!({"entity_id": entity, "attribute": "name", "value": name}),
        );
        assert!(text.starts_with("Ingested successfully"), "{text}");
    }
    let status = bridge.call_tool(3, "kremis_status", json!({}));
    assert!(
        status.contains("Nodes: 2") && status.contains("Edges: 0"),
        "{status}"
    );

    let ingested = bridge.call_tool(
        4,
        "kremis_ingest_sequence",
        json!({"signals": [
            {"entity_id": 1, "attribute": "knows", "value": "Bob"},
            {"entity_id": 2, "attribute": "role", "value": "engineer"}
        ]}),
    );
    // Entity 1 is node 0 and entity 2 is node 1: the bridge speaks entities.
    assert_eq!(ingested, "Ingested 2 signals. Entity IDs, in order: [1, 2]");
    let status = bridge.call_tool(5, "kremis_status", json!({}));
    assert!(
        status.contains("Nodes: 2") && status.contains("Edges: 1"),
        "{status}"
    );
    let traversed = bridge.call_tool(6, "kremis_traverse", json!({"entity_id": 1, "depth": 2}));
    assert!(traversed.contains("1 --(1)--> 2"), "{traversed}");

    // Asking for entity 1 answers on Alice. Read as a node ID, 1 was Bob,
    // and the answer came back "name: Bob" with grounding `fact`.
    let properties = bridge.call_tool(7, "kremis_properties", json!({"entity_id": 1}));
    assert!(properties.contains("name: Alice"), "{properties}");
    assert!(!properties.contains("name: Bob"), "{properties}");
    assert!(!properties.contains("role: engineer"), "{properties}");
    let path = bridge.call_tool(
        8,
        "kremis_path",
        json!({"start_entity": 1, "end_entity": 2}),
    );
    assert!(path.contains("Path: [1 -> 2]"), "{path}");

    let pid = endpoint(&database)["pid"].as_u64().unwrap();
    bridge.stop();
    kill(pid);
}

/// `kremis_certify` certified only entity lookups, and reported the
/// certificate's length instead of the certificate: an agent asked to prove
/// that one service does not depend on another had no query to certify and no
/// bytes to hand over. It now certifies the query `kremis_path` runs, and the
/// certificate it returns is the one the server issues for that query.
#[test]
fn a_path_certificate_through_the_bridge_is_the_one_the_server_issues() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("kremis.db");
    let _server = StopServerOnDrop(database.clone());
    let kremis = kremis_bin();
    let mut bridge = Bridge::start(&database, &kremis);

    // Two chains that never meet: 1 -> 2 -> 3 and 4 -> 5.
    for (request, chain) in [(1, vec![1, 2, 3]), (2, vec![4, 5])] {
        let signals: Vec<Value> = chain
            .iter()
            .map(|entity| json!({"entity_id": entity, "attribute": "name", "value": format!("s{entity}")}))
            .collect();
        let text = bridge.call_tool(
            request,
            "kremis_ingest_sequence",
            json!({"signals": signals}),
        );
        assert!(text.starts_with("Ingested"), "{text}");
    }
    let path = bridge.call_tool(
        3,
        "kremis_path",
        json!({"start_entity": 1, "end_entity": 5}),
    );
    assert!(path.contains("Grounding: unknown"), "{path}");

    let certified = bridge.call_tool(
        4,
        "kremis_certify",
        json!({"query": "path", "start_entity": 1, "end_entity": 5}),
    );
    assert!(
        certified.starts_with("Proof of absence: no path from entity 1 to entity 5\n"),
        "{certified}"
    );
    let certificate = certified
        .lines()
        .find_map(|line| line.strip_prefix("Certificate (KVQC, base64): "))
        .unwrap_or_else(|| panic!("no certificate: {certified}"));

    // The server's own certificate for the same query, asked over HTTP.
    let url = endpoint(&database)["url"].as_str().unwrap().to_string();
    let issued: Value = tokio::runtime::Runtime::new().unwrap().block_on(async {
        reqwest::Client::new()
            .post(format!("{url}/certify"))
            .json(&json!({"type": "strongest_path", "start_entity": 1, "end_entity": 5}))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap()
    });
    assert_eq!(issued["proof_of_absence"], json!(true), "{issued}");
    assert_eq!(
        Some(certificate),
        issued["certificate"].as_str(),
        "{issued}"
    );

    // A path that exists is certified with the grounding kremis_path reports.
    let path = bridge.call_tool(
        5,
        "kremis_path",
        json!({"start_entity": 1, "end_entity": 3}),
    );
    let grounding = path
        .lines()
        .find(|line| line.starts_with("Grounding: "))
        .unwrap_or_else(|| panic!("no grounding: {path}"));
    let certified = bridge.call_tool(
        6,
        "kremis_certify",
        json!({"query": "path", "start_entity": 1, "end_entity": 3}),
    );
    assert!(
        certified.starts_with(&format!("{grounding}\n")),
        "{certified}"
    );

    let pid = endpoint(&database)["pid"].as_u64().unwrap();
    bridge.stop();
    kill(pid);
}
