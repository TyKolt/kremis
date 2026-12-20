//! # Kremis HTTP Client
//!
//! Wrapper around the Kremis REST API for use by the MCP server.
//!
//! The client either talks to a fixed URL (`KREMIS_URL`), or serves a
//! database: it asks the [`Launcher`] for the server that owns it, starting
//! one if needed, and asks again when that server has gone away.

use crate::launcher::Launcher;
use reqwest::Method;
use serde_json::Value;
use std::sync::Arc;
use tokio::sync::RwLock;

/// Errors from the HTTP client layer.
#[derive(Debug)]
pub enum ClientError {
    /// The server could not be reached: the request was never delivered.
    Unreachable(String),
    /// The request failed in transit, after it may have been delivered.
    ConnectionFailed(String),
    /// No server could be found or started for the database.
    ServerUnavailable(String),
    /// 401 Unauthorized - invalid or missing API key.
    Unauthorized,
    /// 429 Too Many Requests.
    RateLimited,
    /// Client error (4xx other than 401/429).
    ClientRequestError(u16, String),
    /// Server returned a 5xx error.
    ServerError(u16, String),
    /// Failed to parse response body.
    ParseError(String),
}

impl std::fmt::Display for ClientError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unreachable(detail) => write!(f, "Cannot connect to Kremis at {detail}"),
            Self::ConnectionFailed(detail) => write!(f, "Request to Kremis failed: {detail}"),
            Self::ServerUnavailable(reason) => write!(f, "Kremis server unavailable: {reason}"),
            Self::Unauthorized => write!(f, "Unauthorized: invalid or missing API key"),
            Self::RateLimited => write!(f, "Rate limited: too many requests"),
            Self::ClientRequestError(status, msg) => {
                write!(f, "Client error ({status}): {msg}")
            }
            Self::ServerError(status, msg) => write!(f, "Server error ({status}): {msg}"),
            Self::ParseError(msg) => write!(f, "Parse error: {msg}"),
        }
    }
}

impl std::error::Error for ClientError {}

/// Where the client sends its requests.
#[derive(Debug, Clone)]
pub enum Target {
    /// A server the user runs, at this base URL.
    Fixed(String),
    /// The server for a database, found or started on demand.
    Auto(Launcher),
}

/// HTTP client that wraps calls to the Kremis REST API.
#[derive(Clone)]
pub struct KremisClient {
    http: reqwest::Client,
    target: Target,
    api_key: Option<String>,
    /// In `Auto` mode, the URL of the server last found for the database.
    current: Arc<RwLock<Option<String>>>,
}

impl KremisClient {
    /// Create a client for `target`.
    pub fn new(target: Target, api_key: Option<String>) -> Self {
        Self {
            http: reqwest::Client::new(),
            target,
            api_key,
            current: Arc::new(RwLock::new(None)),
        }
    }

    /// Base URL to send the next request to.
    async fn base_url(&self) -> Result<String, ClientError> {
        match &self.target {
            Target::Fixed(url) => Ok(url.clone()),
            Target::Auto(launcher) => {
                if let Some(url) = self.current.read().await.clone() {
                    return Ok(url);
                }
                self.locate(launcher).await
            }
        }
    }

    /// Find or start the server for the database and remember its URL.
    ///
    /// The write lock makes concurrent tool calls wait for one search instead
    /// of each starting a server.
    async fn locate(&self, launcher: &Launcher) -> Result<String, ClientError> {
        let mut current = self.current.write().await;
        let url = launcher
            .ensure(&self.http)
            .await
            .map_err(ClientError::ServerUnavailable)?;
        *current = Some(url.clone());
        Ok(url)
    }

    /// Send one request and decode the response.
    ///
    /// In `Auto` mode a server that cannot be reached is looked up (and if
    /// necessary started) again, and the request is sent once more. Only an
    /// undelivered request is retried: a mutation that may have reached the
    /// server is never sent twice.
    async fn call(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value, ClientError> {
        let base = self.base_url().await?;
        match self.send(&base, method.clone(), path, body).await {
            Err(ClientError::Unreachable(detail)) => match &self.target {
                Target::Auto(launcher) => {
                    tracing::info!(%detail, "Kremis server unreachable, looking for it again");
                    let base = self.locate(launcher).await?;
                    self.send(&base, method, path, body).await
                }
                Target::Fixed(_) => Err(ClientError::Unreachable(detail)),
            },
            other => other,
        }
    }

    async fn send(
        &self,
        base: &str,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value, ClientError> {
        let mut request = self.http.request(method, format!("{base}{path}"));
        if let Some(key) = &self.api_key {
            request = request.bearer_auth(key);
        }
        if let Some(body) = body {
            request = request.json(body);
        }
        let response = request.send().await.map_err(|e| {
            if e.is_connect() {
                ClientError::Unreachable(format!("{base}: {e}"))
            } else {
                ClientError::ConnectionFailed(format!("{base}: {e}"))
            }
        })?;
        Self::handle_response(response).await
    }

    /// Handle HTTP response: check status codes and parse JSON.
    async fn handle_response(resp: reqwest::Response) -> Result<Value, ClientError> {
        let status = resp.status();
        if status == reqwest::StatusCode::UNAUTHORIZED {
            return Err(ClientError::Unauthorized);
        }
        if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
            return Err(ClientError::RateLimited);
        }
        if status.is_client_error() {
            let body = resp.text().await.unwrap_or_default();
            return Err(ClientError::ClientRequestError(status.as_u16(), body));
        }
        if status.is_server_error() {
            let body = resp.text().await.unwrap_or_default();
            return Err(ClientError::ServerError(status.as_u16(), body));
        }
        resp.json::<Value>()
            .await
            .map_err(|e| ClientError::ParseError(e.to_string()))
    }

    /// GET /status → graph statistics.
    pub async fn status(&self) -> Result<Value, ClientError> {
        self.call(Method::GET, "/status", None).await
    }

    /// POST /signal → ingest a signal.
    pub async fn ingest(
        &self,
        entity_id: u64,
        attribute: &str,
        value: &str,
    ) -> Result<Value, ClientError> {
        let body = serde_json::json!({
            "entity_id": entity_id,
            "attribute": attribute,
            "value": value,
        });
        self.call(Method::POST, "/signal", Some(&body)).await
    }

    /// POST /signals → ingest signals in order, with an edge from each
    /// signal's entity to the next one's.
    ///
    /// Not idempotent: each call increments the edge weights. `call` retries
    /// only a request that never reached the server, so it never sends this
    /// one twice.
    pub async fn ingest_sequence(
        &self,
        signals: &[(u64, &str, &str)],
    ) -> Result<Value, ClientError> {
        let signals: Vec<Value> = signals
            .iter()
            .map(|&(entity_id, attribute, value)| {
                serde_json::json!({
                    "entity_id": entity_id,
                    "attribute": attribute,
                    "value": value,
                })
            })
            .collect();
        let body = serde_json::json!({ "signals": signals });
        self.call(Method::POST, "/signals", Some(&body)).await
    }

    /// POST /query → execute a graph query (generic JSON body).
    pub async fn query(&self, request: Value) -> Result<Value, ClientError> {
        self.call(Method::POST, "/query", Some(&request)).await
    }

    /// POST /signal/retract → decrement edge weight between two entities.
    pub async fn retract(&self, from_entity: u64, to_entity: u64) -> Result<Value, ClientError> {
        let body = serde_json::json!({
            "from_entity": from_entity,
            "to_entity": to_entity,
        });
        self.call(Method::POST, "/signal/retract", Some(&body))
            .await
    }

    /// GET /hash → canonical BLAKE3 hash of the graph.
    pub async fn hash(&self) -> Result<Value, ClientError> {
        self.call(Method::GET, "/hash", None).await
    }

    /// POST /certify → execute a query and return a Verifiable Query Certificate.
    pub async fn certify(&self, request: Value) -> Result<Value, ClientError> {
        self.call(Method::POST, "/certify", Some(&request)).await
    }
}
