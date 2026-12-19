//! # Kremis HTTP API Module
//!
//! This module implements the HTTP REST API server using axum.
//!
//! ## Endpoints
//!
//! - `POST /signal` - Ingest a new signal
//! - `POST /signals` - Ingest a sequence of signals (creates edges)
//! - `POST /query` - Execute a query
//! - `POST /certify` - Execute a query and return a Verifiable Query Certificate
//! - `GET /status` - Get graph status
//! - `GET /stage` - Get current developmental stage
//! - `POST /export` - Export graph in canonical format
//! - `GET /health` - Health check
//! - `GET /hash` - BLAKE3 cryptographic hash of graph
//! - `GET /metrics` - Prometheus metrics
//!
//! ## Security Configuration
//!
//! Security settings are loaded from `kremis.toml` or environment variables
//! (see [`crate::config::AppConfig`]).

mod auth;
mod handlers;
mod middleware;
mod types;

// Re-export handlers and types for integration tests (via `kremis::api::*`)
#[allow(unused_imports)]
pub use handlers::{
    batch_ingest_handler, certify_handler, export_handler, hash_handler, health_handler,
    ingest_handler, metrics_handler, query_handler, retract_handler, stage_handler, status_handler,
};
#[allow(unused_imports)]
pub use types::{
    BatchIngestRequest, BatchIngestResponse, CertifyResponse, EdgeJson, ExportResponse,
    HealthResponse, IngestRequest, IngestResponse, QueryRequest, QueryResponse, RetractRequest,
    RetractResponse, StageResponse, StatusResponse,
};

use axum::{
    Router,
    extract::{Request, State},
    http::{HeaderValue, Method, header},
    middleware::{self as axum_middleware, Next},
    response::Response,
    routing::{get, post},
};
use kremis_core::{KremisError, Session};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tokio::sync::RwLock;
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;

use crate::config::AppConfig;
use middleware::create_rate_limiter;

// =============================================================================
// SERVER STATE
// =============================================================================

/// Shared server state containing the graph session and security config.
#[derive(Clone)]
pub struct AppState {
    /// The session containing the graph.
    pub session: Arc<RwLock<Session>>,
    /// API key for Bearer token authentication. `None` disables auth.
    pub api_key: Option<String>,
}

impl AppState {
    /// Create new app state with a session (no authentication).
    /// Used by integration tests.
    #[must_use]
    #[allow(dead_code)]
    pub fn new(session: Session) -> Self {
        Self {
            session: Arc::new(RwLock::new(session)),
            api_key: None,
        }
    }

    /// Create new app state with a session and optional API key.
    #[must_use]
    pub fn with_api_key(session: Session, api_key: Option<String>) -> Self {
        Self {
            session: Arc::new(RwLock::new(session)),
            api_key,
        }
    }
}

// =============================================================================
// CORS CONFIGURATION
// =============================================================================

/// Build CORS layer from the provided origins list.
///
/// - `["*"]` or a list containing `"*"` enables permissive CORS (dev only).
/// - Empty list defaults to localhost only (restrictive default).
/// - Otherwise parses each entry as an allowed origin.
fn build_cors_layer(origins: &[String]) -> CorsLayer {
    // Single wildcard entry → permissive
    if origins.iter().any(|o| o == "*") {
        tracing::warn!(
            event = "cors_insecure",
            "CORS: Allowing ALL origins. This is insecure for production!"
        );
        return CorsLayer::permissive();
    }

    if origins.is_empty() {
        tracing::info!("CORS: No origins configured, defaulting to localhost only");
        return build_localhost_cors();
    }

    // Parse each entry as a HeaderValue
    let allowed_origins: Vec<HeaderValue> = origins
        .iter()
        .filter_map(|s| match s.parse::<HeaderValue>() {
            Ok(hv) => {
                tracing::info!("CORS: Allowing origin: {}", s);
                Some(hv)
            }
            Err(e) => {
                tracing::warn!("CORS: Invalid origin '{}': {}", s, e);
                None
            }
        })
        .collect();

    if allowed_origins.is_empty() {
        tracing::warn!("CORS: No valid origins parsed, defaulting to localhost only");
        build_localhost_cors()
    } else {
        CorsLayer::new()
            .allow_origin(allowed_origins)
            .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
            .allow_headers([header::CONTENT_TYPE, header::AUTHORIZATION])
    }
}

/// Build a restrictive CORS layer that only allows localhost origins.
fn build_localhost_cors() -> CorsLayer {
    let localhost_origins = vec![
        "http://localhost:3000".parse::<HeaderValue>().ok(),
        "http://localhost:8080".parse::<HeaderValue>().ok(),
        "http://127.0.0.1:3000".parse::<HeaderValue>().ok(),
        "http://127.0.0.1:8080".parse::<HeaderValue>().ok(),
    ];
    let origins: Vec<HeaderValue> = localhost_origins.into_iter().flatten().collect();

    CorsLayer::new()
        .allow_origin(origins)
        .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
        .allow_headers([header::CONTENT_TYPE, header::AUTHORIZATION])
}

// =============================================================================
// ROUTER CREATION
// =============================================================================

/// Create the axum router with all endpoints and middleware.
///
/// Loads configuration via [`AppConfig::load`] so env var overrides work.
/// Middleware stack (outer to inner):
/// 1. CORS - handles preflight requests
/// 2. Tracing - logs all requests
/// 3. Rate Limiting - protects against DoS (if enabled)
/// 4. Authentication - validates API key (if configured)
///
/// Used by integration tests.
#[allow(dead_code)]
pub fn create_router(state: AppState) -> Router {
    let (config, _) = AppConfig::load();
    // Merge api_key from state (explicitly set) with config (env/file).
    // State takes priority if already populated; otherwise use config.
    let merged_key = state
        .api_key
        .clone()
        .or_else(|| config.security.api_key.clone());
    let merged_state = AppState {
        session: state.session.clone(),
        api_key: merged_key,
    };
    create_router_with_config(merged_state, &config)
}

/// Create the axum router using an explicit [`AppConfig`].
pub fn create_router_with_config(state: AppState, config: &AppConfig) -> Router {
    let cors = build_cors_layer(&config.cors.origins);

    let rate_limit = config.api.rate_limit;
    let rate_limiter = if rate_limit > 0 {
        tracing::info!("Rate limiting enabled: {} requests/second", rate_limit);
        Some(create_rate_limiter(rate_limit))
    } else {
        tracing::info!("Rate limiting disabled");
        None
    };

    let has_auth = state.api_key.is_some();
    if has_auth {
        tracing::info!("API key authentication enabled");
    } else {
        tracing::warn!(
            "API key authentication DISABLED - all endpoints are publicly accessible! \
             Set KREMIS_API_KEY environment variable or kremis.toml [security] api_key to enable."
        );
    }

    // Health endpoint: exempt from rate limiter and auth (healthcheck contract)
    let health_router = Router::new().route("/health", get(handlers::health_handler));

    // All other endpoints: subject to auth + rate limiter
    let mut api_router = Router::new()
        .route("/status", get(handlers::status_handler))
        .route("/stage", get(handlers::stage_handler))
        .route("/signal", post(handlers::ingest_handler))
        .route("/signal/retract", post(handlers::retract_handler))
        .route("/signals", post(handlers::batch_ingest_handler))
        .route("/query", post(handlers::query_handler))
        .route("/certify", post(handlers::certify_handler))
        .route("/export", post(handlers::export_handler))
        .route("/hash", get(handlers::hash_handler))
        .route("/metrics", get(handlers::metrics_handler));

    if has_auth {
        api_router = api_router.layer(axum_middleware::from_fn_with_state(
            state.api_key.clone(),
            auth::api_key_auth_middleware,
        ));
    }

    if let Some(limiter) = rate_limiter {
        api_router = api_router.layer(axum_middleware::from_fn_with_state(
            limiter,
            middleware::rate_limit_middleware,
        ));
    }

    health_router
        .merge(api_router)
        .layer(axum::extract::DefaultBodyLimit::max(MAX_BODY_BYTES))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

/// Largest request body the server accepts, in bytes. Requests come from
/// the network, so this bounds what one request can make the server parse;
/// the CLI checks a batch against it before sending one (`cli::remote`).
pub const MAX_BODY_BYTES: usize = 2 * 1024 * 1024;

// =============================================================================
// SERVER STARTUP
// =============================================================================

/// What [`run_server`] does besides serving.
#[derive(Debug, Clone, Default)]
pub struct ServeOptions {
    /// Publish the address the server listens on in this file once bound,
    /// and remove it on shutdown (see [`crate::endpoint`]).
    pub endpoint_file: Option<PathBuf>,
    /// Shut down after this long without a request. `None` serves until a
    /// shutdown signal.
    pub idle_timeout: Option<Duration>,
}

/// Start the HTTP server using the provided [`AppConfig`].
pub async fn run_server(
    addr: &str,
    session: Session,
    config: &AppConfig,
    options: ServeOptions,
) -> Result<(), KremisError> {
    let state = AppState::with_api_key(session, config.security.api_key.clone());
    let activity = Arc::new(Activity::new());
    let router = create_router_with_config(state, config).layer(
        axum_middleware::from_fn_with_state(activity.clone(), track_activity),
    );

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .map_err(|e| KremisError::IoError(format!("Bind failed: {}", e)))?;
    // With port 0 the OS picks the port: report the one actually bound.
    let local = listener
        .local_addr()
        .map_err(|e| KremisError::IoError(format!("Bind failed: {}", e)))?;
    let url = crate::endpoint::local_url(local);

    tracing::info!(
        event = "server_start",
        addr = %local,
        "Kremis HTTP server listening on {}",
        local
    );
    println!("Listening on {url}");

    let pid = std::process::id();
    if let Some(path) = &options.endpoint_file {
        let endpoint = crate::endpoint::Endpoint {
            url,
            pid,
            version: env!("CARGO_PKG_VERSION").to_string(),
        };
        // Serving does not depend on the file: without it, local clients
        // only lose the ability to find this server on their own.
        if let Err(e) = crate::endpoint::write(path, &endpoint) {
            tracing::warn!(error = %e, path = %path.display(), "could not write endpoint file");
        }
    }

    let idle_timeout = options.idle_timeout;
    let shutdown = async move {
        tokio::select! {
            () = shutdown_signal() => {}
            () = idle_shutdown(activity, idle_timeout) => {}
        }
    };

    let served = axum::serve(listener, router)
        .with_graceful_shutdown(shutdown)
        .await
        .map_err(|e| KremisError::IoError(format!("Server error: {}", e)));

    if let Some(path) = &options.endpoint_file
        && let Err(e) = crate::endpoint::remove_if_owned(path, pid)
    {
        tracing::warn!(error = %e, path = %path.display(), "could not remove endpoint file");
    }
    served
}

/// Time of the most recent request, for [`ServeOptions::idle_timeout`].
///
/// This is wall-clock bookkeeping in the app layer; it never reaches the
/// core, whose results stay independent of time.
struct Activity {
    start: Instant,
    /// Milliseconds after `start` at which the last request was seen.
    last_ms: AtomicU64,
}

impl Activity {
    fn new() -> Self {
        Self {
            start: Instant::now(),
            last_ms: AtomicU64::new(0),
        }
    }

    fn touch(&self) {
        self.last_ms
            .store(self.start.elapsed().as_millis() as u64, Ordering::Relaxed);
    }

    fn idle_for(&self) -> Duration {
        let last = Duration::from_millis(self.last_ms.load(Ordering::Relaxed));
        self.start.elapsed().saturating_sub(last)
    }
}

/// Record every request, at arrival and at completion, so a long request
/// does not count as idle time.
async fn track_activity(
    State(activity): State<Arc<Activity>>,
    request: Request,
    next: Next,
) -> Response {
    activity.touch();
    let response = next.run(request).await;
    activity.touch();
    response
}

/// Resolves once no request has arrived for `timeout`; never, if `None`.
async fn idle_shutdown(activity: Arc<Activity>, timeout: Option<Duration>) {
    let Some(timeout) = timeout else {
        return std::future::pending::<()>().await;
    };
    loop {
        let idle = activity.idle_for();
        if idle >= timeout {
            break;
        }
        // Sleep exactly until the deadline the last request set; a request
        // in the meantime moves it, and the loop checks again.
        tokio::time::sleep(timeout.saturating_sub(idle)).await;
    }
    tracing::info!(
        event = "idle_shutdown",
        idle_secs = timeout.as_secs(),
        "No request for {}s, shutting down",
        timeout.as_secs()
    );
}

/// Resolves when the process receives a shutdown signal.
///
/// Listens for `Ctrl+C` on all platforms and, additionally, `SIGTERM` on Unix
/// (the signal sent by `docker stop`, `systemd`, and most orchestrators).
///
/// Handler installation is panic-free: if a handler cannot be installed, that
/// branch is disabled (replaced by a future that never resolves) and a warning
/// is logged, so the server keeps serving rather than crashing at startup.
async fn shutdown_signal() {
    let ctrl_c = async {
        match tokio::signal::ctrl_c().await {
            Ok(()) => {}
            Err(e) => {
                tracing::warn!(error = %e, "Failed to install Ctrl+C handler");
                std::future::pending::<()>().await;
            }
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut sigterm) => {
                sigterm.recv().await;
            }
            Err(e) => {
                tracing::warn!(error = %e, "Failed to install SIGTERM handler");
                std::future::pending::<()>().await;
            }
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {}
        _ = terminate => {}
    }

    tracing::info!(
        event = "server_shutdown",
        "Shutdown signal received, draining in-flight requests"
    );
}
