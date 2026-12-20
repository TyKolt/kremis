//! # Server launcher
//!
//! With no `KREMIS_URL` configured, the bridge serves a *database* rather than
//! a URL: it finds the server that owns that database, and starts one if there
//! is none.
//!
//! redb lets a single process open a database, so a server is the only process
//! that touches the file, and every bridge (one per MCP client) talks to it
//! over HTTP. `kremis server` publishes the address it listens on in
//! `<database>.endpoint` (`apps/kremis/src/endpoint.rs`); this module reads
//! that file. A server started here stops by itself after
//! [`IDLE_TIMEOUT_SECS`] without requests, and the next tool call starts it
//! again.

use std::fs::OpenOptions;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

/// A server started by the bridge stops after this long without a request.
pub const IDLE_TIMEOUT_SECS: u64 = 1800;

/// How long to wait for a started server to publish a live endpoint.
const START_TIMEOUT: Duration = Duration::from_secs(15);
const POLL_INTERVAL: Duration = Duration::from_millis(100);
const HEALTH_TIMEOUT: Duration = Duration::from_secs(2);
/// Pause before starting again a server that exited before serving, so a
/// database held for long (by a CLI command, say) is not hit with a start
/// every poll.
const RESTART_DELAY: Duration = Duration::from_millis(500);

/// Finds, or starts, the server for one database.
#[derive(Debug, Clone)]
pub struct Launcher {
    database: PathBuf,
    bin: PathBuf,
}

impl Launcher {
    /// `database` is the database to serve; `bin` the `kremis` binary used to
    /// start a server for it.
    pub fn new(database: PathBuf, bin: PathBuf) -> Self {
        Self { database, bin }
    }

    /// The database this launcher serves.
    pub fn database(&self) -> &Path {
        &self.database
    }

    /// Base URL of a live server for the database, starting one if needed.
    pub async fn ensure(&self, http: &reqwest::Client) -> Result<String, String> {
        if let Some(url) = self.live_url(http).await {
            return Ok(url);
        }
        let deadline = Instant::now() + START_TIMEOUT;
        let mut server = self.start()?;
        loop {
            if let Some(url) = self.live_url(http).await {
                return Ok(url);
            }
            if Instant::now() >= deadline {
                return Err(format!(
                    "the Kremis server for {} did not start within {}s; its output is in {}",
                    self.database.display(),
                    START_TIMEOUT.as_secs(),
                    log_path(&self.database).display()
                ));
            }
            // A server that exits without publishing an endpoint could not
            // open the database, because another process held it. Either a
            // second bridge started a server at the same moment and that one
            // won (the next check finds its endpoint), or a server was still
            // shutting down after its idle timeout or a signal: it stops
            // answering before it releases the database, and releases it when
            // it exits. So start again, until the deadline.
            if matches!(server.try_recv(), Ok(()) | Err(TryRecvError::Disconnected)) {
                tokio::time::sleep(RESTART_DELAY).await;
                if let Some(url) = self.live_url(http).await {
                    return Ok(url);
                }
                tracing::info!(
                    database = %self.database.display(),
                    "the started server exited before serving, starting it again"
                );
                server = self.start()?;
                continue;
            }
            tokio::time::sleep(POLL_INTERVAL).await;
        }
    }

    /// The URL in the endpoint file, if a server answers there.
    async fn live_url(&self, http: &reqwest::Client) -> Option<String> {
        let url = read_endpoint_url(&endpoint_path(&self.database))?;
        let response = http
            .get(format!("{url}/health"))
            .timeout(HEALTH_TIMEOUT)
            .send()
            .await
            .ok()?;
        response.status().is_success().then_some(url)
    }

    /// Start `kremis server` for the database, detached from this process.
    /// The receiver gets a message, or disconnects, when the server exits.
    fn start(&self) -> Result<Receiver<()>, String> {
        if let Some(parent) = self.database.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("could not create {}: {e}", parent.display()))?;
        }

        // stdout is the MCP channel: the server must never write to it.
        let log = log_path(&self.database);
        let out = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log)
            .map_err(|e| format!("could not open {}: {e}", log.display()))?;
        let err = out
            .try_clone()
            .map_err(|e| format!("could not open {}: {e}", log.display()))?;

        let mut command = Command::new(&self.bin);
        command
            .arg("--quiet")
            .arg("--database")
            .arg(&self.database)
            .arg("server")
            .arg("--port")
            .arg("0")
            .arg("--idle-timeout")
            .arg(IDLE_TIMEOUT_SECS.to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::from(out))
            .stderr(Stdio::from(err));
        detach(&mut command);
        keep_stdio_from_children();

        let mut child = command.spawn().map_err(|e| {
            format!(
                "could not start {}: {e}. Set KREMIS_BIN to the kremis binary, \
                 or KREMIS_URL to a server you run yourself",
                self.bin.display()
            )
        })?;
        tracing::info!(
            pid = child.id(),
            database = %self.database.display(),
            "started a Kremis server"
        );

        // Reap the server when it exits (idle, or after losing the database
        // to another server) so it does not linger as a zombie while this
        // bridge runs, and tell `ensure` it is gone.
        let (exited, server) = channel();
        std::thread::spawn(move || {
            let _ = child.wait();
            let _ = exited.send(());
        });
        Ok(server)
    }
}

/// Keep the server out of the MCP client's console and signal group, so it
/// outlives the bridge that started it and serves the next one.
#[cfg(windows)]
fn detach(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    command.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
}

#[cfg(unix)]
fn detach(command: &mut Command) {
    use std::os::unix::process::CommandExt;
    command.process_group(0);
}

#[cfg(not(any(unix, windows)))]
fn detach(_command: &mut Command) {}

/// Make this bridge's stdin, stdout and stderr non-inheritable, so the
/// server it starts does not hold them.
///
/// They are the MCP client's pipes, and the server outlives the bridge. On
/// Windows `Command::spawn` creates the child with handle inheritance on: it
/// receives every inheritable handle of this process, not only the stdio it
/// is given, and the bridge's stdio handles are inheritable, since that is
/// how the client passed them. A server holding them kept the client's pipes
/// open after the bridge exited, for as long as the server ran. The flag
/// only decides what a child receives; the bridge's own use of the handles
/// is unchanged.
///
/// The `unsafe` call below is the exception CONTRIBUTING allows for platform
/// calls: stable std has no safe way to limit what a child inherits.
/// `CommandExt::inherit_handles(false)` (unstable) turns inheritance off
/// altogether, which would also drop the log file the server gets as its
/// stdout and stderr; choosing the handles (`raw_attribute`) is itself
/// `unsafe`.
///
/// On Unix nothing leaks: the child's stdio replaces fds 0 to 2, and std
/// opens every other descriptor close-on-exec.
#[cfg(windows)]
fn keep_stdio_from_children() {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};

    let streams = [
        ("stdin", std::io::stdin().as_raw_handle()),
        ("stdout", std::io::stdout().as_raw_handle()),
        ("stderr", std::io::stderr().as_raw_handle()),
    ];
    for (stream, handle) in streams {
        // Null: the stream is not attached, so there is nothing to inherit.
        if handle.is_null() {
            continue;
        }
        // SAFETY: `handle` is one of this process's standard handles, valid
        // for the life of the process; the call changes only its inherit flag.
        if unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0) } == 0 {
            tracing::warn!(
                stream,
                error = %std::io::Error::last_os_error(),
                "the server may inherit this stream and keep it open after the bridge exits"
            );
        }
    }
}

#[cfg(not(windows))]
fn keep_stdio_from_children() {}

/// `<database>.endpoint`, the file a running server publishes.
pub fn endpoint_path(database: &Path) -> PathBuf {
    with_suffix(database, ".endpoint")
}

/// `<database>.log`, where a server started by the bridge writes its output.
pub fn log_path(database: &Path) -> PathBuf {
    with_suffix(database, ".log")
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut os = path.as_os_str().to_owned();
    os.push(suffix);
    PathBuf::from(os)
}

/// The `url` field of an endpoint file; `None` if missing or malformed.
fn read_endpoint_url(path: &Path) -> Option<String> {
    let data = std::fs::read(path).ok()?;
    let value: serde_json::Value = serde_json::from_slice(&data).ok()?;
    value.get("url")?.as_str().map(str::to_owned)
}

/// The database used when none is configured: `.kremis/kremis.db` in the
/// user's home directory.
pub fn default_database() -> Option<PathBuf> {
    let home = if cfg!(windows) {
        non_empty_var("USERPROFILE").or_else(|| non_empty_var("HOME"))
    } else {
        non_empty_var("HOME")
    }?;
    Some(PathBuf::from(home).join(".kremis").join("kremis.db"))
}

fn non_empty_var(name: &str) -> Option<std::ffi::OsString> {
    std::env::var_os(name).filter(|v| !v.is_empty())
}

/// The `kremis` binary next to this one, as release archives ship them;
/// otherwise `kremis` from `PATH`.
pub fn default_bin() -> PathBuf {
    let name = if cfg!(windows) {
        "kremis.exe"
    } else {
        "kremis"
    };
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(name)))
        .filter(|path| path.is_file())
        .unwrap_or_else(|| PathBuf::from(name))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn sidecar_files_sit_next_to_the_database() {
        let db = Path::new("data/kremis.db");
        assert_eq!(endpoint_path(db), PathBuf::from("data/kremis.db.endpoint"));
        assert_eq!(log_path(db), PathBuf::from("data/kremis.db.log"));
    }

    #[test]
    fn endpoint_url_is_read_from_the_server_format() {
        let dir = std::env::temp_dir().join(format!("kremis-mcp-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("kremis.db.endpoint");

        std::fs::write(
            &path,
            br#"{"url":"http://127.0.0.1:5555","pid":1,"version":"0.0.0"}"#,
        )
        .unwrap();
        assert_eq!(
            read_endpoint_url(&path).as_deref(),
            Some("http://127.0.0.1:5555")
        );

        std::fs::write(&path, b"{}").unwrap();
        assert_eq!(read_endpoint_url(&path), None);
        std::fs::write(&path, b"garbage").unwrap();
        assert_eq!(read_endpoint_url(&path), None);
        std::fs::remove_file(&path).unwrap();
        assert_eq!(read_endpoint_url(&path), None);

        std::fs::remove_dir_all(&dir).unwrap();
    }
}
