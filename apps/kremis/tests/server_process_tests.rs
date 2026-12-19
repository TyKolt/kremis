//! Process-level tests for `kremis server`: the endpoint file it publishes,
//! the idle shutdown, and the CLI commands that go through a running server.
//! They run the real binary, because these behaviours live at the process
//! boundary (a port chosen by the OS, a file other processes read, a process
//! that exits on its own, a database another process holds).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use kremis::endpoint::{endpoint_path, read};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

fn start_server(database: &Path, idle_timeout_secs: u64) -> Child {
    Command::new(env!("CARGO_BIN_EXE_kremis"))
        .arg("--quiet")
        .arg("--database")
        .arg(database)
        .arg("server")
        .arg("--port")
        .arg("0")
        .arg("--idle-timeout")
        .arg(idle_timeout_secs.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn kremis server")
}

/// Poll `check` every 50 ms until it returns `Some`, or panic after `limit`.
fn wait_for<T>(limit: Duration, what: &str, mut check: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + limit;
    loop {
        if let Some(value) = check() {
            return value;
        }
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// `GET /health` over a plain socket; returns the status line.
fn health_status_line(url: &str) -> String {
    let authority = url.trim_start_matches("http://");
    let mut stream = TcpStream::connect(authority).expect("connect to the published url");
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    write!(
        stream,
        "GET /health HTTP/1.1\r\nHost: {authority}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    response.lines().next().unwrap_or_default().to_string()
}

#[test]
fn server_publishes_its_endpoint_and_stops_when_idle() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("kremis.db");
    let endpoint_file = endpoint_path(&database);

    let mut child = start_server(&database, 2);

    // The file appears once the listener is bound, naming this process and
    // the port the OS picked.
    let endpoint = wait_for(Duration::from_secs(30), "the endpoint file", || {
        read(&endpoint_file)
    });
    assert_eq!(endpoint.pid, child.id());
    assert_eq!(endpoint.version, env!("CARGO_PKG_VERSION"));
    assert!(endpoint.url.starts_with("http://127.0.0.1:"));
    assert!(!endpoint.url.ends_with(":0"), "the real port is published");

    // The published address is the server.
    assert!(health_status_line(&endpoint.url).contains("200"));

    // With no further request the server exits on its own, cleanly, and
    // takes its endpoint file with it.
    let status = wait_for(Duration::from_secs(30), "the idle shutdown", || {
        child.try_wait().unwrap()
    });
    assert!(status.success(), "idle shutdown exits with 0, got {status}");
    assert!(
        !endpoint_file.exists(),
        "the endpoint file is removed on shutdown"
    );
}

#[test]
fn a_second_server_on_the_same_database_fails_and_leaves_the_first_alone() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("kremis.db");
    let endpoint_file = endpoint_path(&database);

    let mut first = start_server(&database, 30);
    let endpoint = wait_for(Duration::from_secs(30), "the endpoint file", || {
        read(&endpoint_file)
    });

    // redb lets one process open the database: the second server exits with
    // an error before it binds, and never touches the first one's file.
    let mut second = start_server(&database, 30);
    let status = wait_for(Duration::from_secs(30), "the second server to exit", || {
        second.try_wait().unwrap()
    });
    assert!(!status.success());
    assert_eq!(read(&endpoint_file), Some(endpoint.clone()));
    assert!(health_status_line(&endpoint.url).contains("200"));

    first.kill().unwrap();
    first.wait().unwrap();
}

/// Run a CLI command against `database` with `--json-mode`.
fn kremis_json(database: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_kremis"))
        .arg("--quiet")
        .arg("--json-mode")
        .arg("--database")
        .arg(database)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .expect("run kremis")
}

/// The JSON a successful command printed on stdout.
fn stdout_json(output: &Output) -> serde_json::Value {
    assert!(
        output.status.success(),
        "command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("stdout is JSON")
}

#[test]
fn cli_commands_go_through_the_server_that_holds_the_database() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("kremis.db");
    let signals = dir.path().join("signals.json");
    std::fs::write(
        &signals,
        r#"[
            {"entity_id": 1, "attribute": "name", "value": "Alice"},
            {"entity_id": 2, "attribute": "name", "value": "Bob"},
            {"entity_id": 3, "attribute": "name", "value": "Carol"}
        ]"#,
    )
    .unwrap();

    let mut server = start_server(&database, 10);
    wait_for(Duration::from_secs(30), "the endpoint file", || {
        read(&endpoint_path(&database))
    });

    // redb is held by the server: ingest sends the signals to it.
    let ingest = kremis_json(&database, &["ingest", "--file", signals.to_str().unwrap()]);
    let ingested = stdout_json(&ingest);
    assert!(String::from_utf8_lossy(&ingest.stderr).contains("held by the server"));
    assert_eq!(ingested["ingested"], 3);
    assert_eq!(ingested["nodes"], 3);

    // A batch the CLI accepts but larger than one server request is refused
    // whole, before anything is sent.
    let large = dir.path().join("large.json");
    let filler = "x".repeat(300);
    let batch: Vec<serde_json::Value> = (0..9_000)
        .map(|i| serde_json::json!({"entity_id": 100 + i, "attribute": "note", "value": filler}))
        .collect();
    std::fs::write(&large, serde_json::to_vec(&batch).unwrap()).unwrap();
    let refused = kremis_json(&database, &["ingest", "--file", large.to_str().unwrap()]);
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("split the file"));

    // Read-only commands read a snapshot through it, and see the first
    // ingest only.
    let status = stdout_json(&kremis_json(&database, &["status"]));
    assert_eq!(status["backend"], "server");
    assert_eq!(status["node_count"], ingested["nodes"]);
    assert_eq!(status["edge_count"], ingested["edges"]);
    let through_server = stdout_json(&kremis_json(&database, &["hash"]));

    // Once the server stops on its own, the database opens directly and
    // hashes to the same value: the snapshot is the graph.
    let exit = wait_for(Duration::from_secs(30), "the idle shutdown", || {
        server.try_wait().unwrap()
    });
    assert!(exit.success());
    let direct = stdout_json(&kremis_json(&database, &["hash"]));
    assert_eq!(through_server["hash"], direct["hash"]);
    assert_eq!(through_server["checksum"], direct["checksum"]);
}
