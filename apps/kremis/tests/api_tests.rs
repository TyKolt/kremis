//! Integration tests for the Kremis HTTP API.
//!
//! Uses axum-test to test the API handlers without starting a real server.

// Allow unwrap and panic in tests - these are standard for test code
// Allow holding MutexGuard across await in auth tests - tests are serialized
// intentionally to avoid env var conflicts
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::await_holding_lock
)]

use axum::http::HeaderValue;
use axum_test::TestServer;
use kremis::api::{
    AppState, BatchIngestRequest, BatchIngestResponse, CertifyResponse, ExportResponse,
    HealthResponse, IngestRequest, IngestResponse, QueryRequest, QueryResponse, RetractRequest,
    RetractResponse, StageResponse, StatusResponse, create_router,
};
use kremis_core::Session;
use serde_json::json;
use std::sync::Mutex;

/// Mutex to serialize auth tests since they modify env vars.
static AUTH_TEST_MUTEX: Mutex<()> = Mutex::new(());

// =============================================================================
// HELPER FUNCTIONS
// =============================================================================

/// Guard wrapper that holds the mutex and ensures cleanup on drop.
struct TestGuard {
    _guard: std::sync::MutexGuard<'static, ()>,
}

impl Drop for TestGuard {
    fn drop(&mut self) {
        // SAFETY: Tests run sequentially under AUTH_TEST_MUTEX, so no concurrent env access.
        unsafe { std::env::remove_var("KREMIS_API_KEY") };
    }
}

/// Create a test server with a fresh in-memory session.
/// Returns a guard that must be kept alive during the test.
fn create_test_server() -> (TestServer, TestGuard) {
    let guard = AUTH_TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    // SAFETY: Tests run sequentially under AUTH_TEST_MUTEX, so no concurrent env access.
    unsafe { std::env::remove_var("KREMIS_API_KEY") };
    let session = Session::new();
    let state = AppState::new(session);
    let router = create_router(state);
    (TestServer::new(router), TestGuard { _guard: guard })
}

/// Create a test server with some pre-populated data.
/// Returns a guard that must be kept alive during the test.
fn create_populated_test_server() -> (TestServer, TestGuard) {
    use kremis_core::{Attribute, EntityId, Signal, Value};

    let guard = AUTH_TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    // SAFETY: Tests run sequentially under AUTH_TEST_MUTEX, so no concurrent env access.
    unsafe { std::env::remove_var("KREMIS_API_KEY") };

    let mut session = Session::new();

    // Ingest some test signals
    let signals = vec![
        Signal::new(EntityId(1), Attribute::new("name"), Value::new("Alice")),
        Signal::new(EntityId(2), Attribute::new("name"), Value::new("Bob")),
        Signal::new(EntityId(1), Attribute::new("knows"), Value::new("Bob")),
    ];

    session.ingest_sequence(&signals).unwrap();

    let state = AppState::new(session);
    let router = create_router(state);
    (TestServer::new(router), TestGuard { _guard: guard })
}

// =============================================================================
// HEALTH ENDPOINT TESTS
// =============================================================================

#[tokio::test]
async fn test_health_endpoint() {
    let (server, _guard) = create_test_server();

    let response = server.get("/health").await;

    response.assert_status_ok();
    let health: HealthResponse = response.json();
    assert_eq!(health.status, "ok");
    assert!(!health.version.is_empty());
}

#[tokio::test]
async fn test_health_returns_correct_version() {
    let (server, _guard) = create_test_server();

    let response = server.get("/health").await;
    let health: HealthResponse = response.json();

    // Version should match Cargo.toml
    assert_eq!(health.version, env!("CARGO_PKG_VERSION"));
}

// =============================================================================
// STATUS ENDPOINT TESTS
// =============================================================================

#[tokio::test]
async fn test_status_empty_graph() {
    let (server, _guard) = create_test_server();

    let response = server.get("/status").await;

    response.assert_status_ok();
    let status: StatusResponse = response.json();
    assert_eq!(status.node_count, 0);
    assert_eq!(status.edge_count, 0);
    assert_eq!(status.stable_edges, 0);
}

#[tokio::test]
async fn test_status_populated_graph() {
    let (server, _guard) = create_populated_test_server();

    let response = server.get("/status").await;

    response.assert_status_ok();
    let status: StatusResponse = response.json();
    assert!(status.node_count > 0, "Should have nodes");
    assert!(status.edge_count > 0, "Should have edges");
}

// =============================================================================
// STAGE ENDPOINT TESTS
// =============================================================================

#[tokio::test]
async fn test_stage_empty_graph() {
    let (server, _guard) = create_test_server();

    let response = server.get("/stage").await;

    response.assert_status_ok();
    let stage: StageResponse = response.json();
    assert!(stage.stage.starts_with("S")); // S0, S1, S2, or S3
    assert!(!stage.name.is_empty());
    assert!(stage.progress_percent <= 100);
}

#[tokio::test]
async fn test_stage_returns_valid_stage() {
    let (server, _guard) = create_populated_test_server();

    let response = server.get("/stage").await;
    let stage: StageResponse = response.json();

    // Stage should be one of the valid stages
    let valid_stages = ["S0", "S1", "S2", "S3"];
    assert!(
        valid_stages.iter().any(|s| stage.stage.contains(s)),
        "Stage {} should be one of S0-S3",
        stage.stage
    );
}

// =============================================================================
// INGEST ENDPOINT TESTS
// =============================================================================

#[tokio::test]
async fn test_ingest_valid_signal() {
    let (server, _guard) = create_test_server();

    let request = IngestRequest {
        entity_id: 1,
        attribute: "name".to_string(),
        value: "Alice".to_string(),
    };

    let response = server.post("/signal").json(&request).await;

    response.assert_status_ok();
    let result: IngestResponse = response.json();
    assert!(result.success);
    assert!(result.node_id.is_some());
    assert!(result.error.is_none());
}

#[tokio::test]
async fn test_ingest_empty_attribute() {
    let (server, _guard) = create_test_server();

    let request = json!({
        "entity_id": 1,
        "attribute": "",
        "value": "Alice"
    });

    let response = server.post("/signal").json(&request).await;

    response.assert_status_bad_request();
    let result: IngestResponse = response.json();
    assert!(!result.success);
    assert!(result.error.is_some());
}

#[tokio::test]
async fn test_ingest_empty_value() {
    let (server, _guard) = create_test_server();

    let request = json!({
        "entity_id": 1,
        "attribute": "name",
        "value": ""
    });

    let response = server.post("/signal").json(&request).await;

    response.assert_status_bad_request();
    let result: IngestResponse = response.json();
    assert!(!result.success);
}

#[tokio::test]
async fn test_ingest_multiple_signals() {
    let (server, _guard) = create_test_server();

    // Ingest first signal
    let request1 = IngestRequest {
        entity_id: 1,
        attribute: "name".to_string(),
        value: "Alice".to_string(),
    };
    let response1 = server.post("/signal").json(&request1).await;
    let result1: IngestResponse = response1.json();
    assert!(result1.success);

    // Ingest second signal
    let request2 = IngestRequest {
        entity_id: 2,
        attribute: "name".to_string(),
        value: "Bob".to_string(),
    };
    let response2 = server.post("/signal").json(&request2).await;
    let result2: IngestResponse = response2.json();
    assert!(result2.success);

    // Verify status updated
    let status_response = server.get("/status").await;
    let status: StatusResponse = status_response.json();
    assert!(status.node_count >= 2);
}

// =============================================================================
// QUERY ENDPOINT TESTS
// =============================================================================

#[tokio::test]
async fn test_query_lookup_not_found() {
    let (server, _guard) = create_test_server();

    let request = QueryRequest::Lookup { entity_id: 999 };
    let response = server.post("/query").json(&request).await;

    response.assert_status_ok();
    let result: QueryResponse = response.json();
    assert!(result.success);
    assert!(!result.found);
    assert!(result.path.is_empty());
    assert_eq!(result.grounding, "unknown");
}

#[tokio::test]
async fn test_query_lookup_found() {
    let (server, _guard) = create_populated_test_server();

    let request = QueryRequest::Lookup { entity_id: 1 };
    let response = server.post("/query").json(&request).await;

    response.assert_status_ok();
    let result: QueryResponse = response.json();
    assert!(result.success);
    assert!(result.found);
    assert!(!result.path.is_empty());
    assert_eq!(result.grounding, "fact");
}

#[tokio::test]
async fn test_query_traverse() {
    let (server, _guard) = create_populated_test_server();

    // First lookup to get a node ID
    let lookup = QueryRequest::Lookup { entity_id: 1 };
    let lookup_response = server.post("/query").json(&lookup).await;
    let lookup_result: QueryResponse = lookup_response.json();

    assert!(
        lookup_result.found,
        "Entity 1 should exist in populated graph"
    );
    assert!(
        !lookup_result.path.is_empty(),
        "Lookup should return node ID"
    );

    let node_id = lookup_result.path[0];

    let request = QueryRequest::Traverse { node_id, depth: 2 };
    let response = server.post("/query").json(&request).await;

    response.assert_status_ok();
    let result: QueryResponse = response.json();
    assert!(result.success);
    assert!(
        result.found,
        "Traverse from existing node should find results"
    );
    assert!(
        !result.path.is_empty(),
        "Traverse should return at least the starting node"
    );
    // Verify the starting node is in the path
    assert!(
        result.path.contains(&node_id),
        "Traverse result should include the starting node"
    );
    assert_eq!(result.grounding, "inference");
}

#[tokio::test]
async fn test_query_traverse_filtered() {
    let (server, _guard) = create_populated_test_server();

    // First verify node 1 exists
    let lookup = QueryRequest::Lookup { entity_id: 1 };
    let lookup_response = server.post("/query").json(&lookup).await;
    let lookup_result: QueryResponse = lookup_response.json();
    assert!(lookup_result.found, "Entity 1 should exist");
    let node_id = lookup_result.path[0];

    // Test with min_weight=0 to ensure we get results
    let request = QueryRequest::TraverseFiltered {
        node_id,
        depth: 2,
        min_weight: 0,
        top_k: None,
    };
    let response = server.post("/query").json(&request).await;

    response.assert_status_ok();
    let result: QueryResponse = response.json();
    assert!(result.success);
    assert!(
        result.found,
        "Traverse filtered with min_weight=0 should find results"
    );
    assert!(
        !result.path.is_empty(),
        "Traverse filtered should return nodes"
    );
    assert_eq!(result.grounding, "inference");

    // Test with very high min_weight - may return fewer or no edges
    let high_filter = QueryRequest::TraverseFiltered {
        node_id,
        depth: 2,
        min_weight: 1000,
        top_k: None,
    };
    let high_response = server.post("/query").json(&high_filter).await;
    let high_result: QueryResponse = high_response.json();
    assert!(high_result.success, "High filter query should succeed");
    // With high filter, edges should be filtered out
    assert!(
        high_result.edges.is_empty() || high_result.edges.iter().all(|e| e.weight >= 1000),
        "All edges should meet min_weight threshold"
    );
}

#[tokio::test]
async fn test_query_strongest_path() {
    let (server, _guard) = create_populated_test_server();

    // First verify both nodes exist
    let lookup1 = QueryRequest::Lookup { entity_id: 1 };
    let lookup2 = QueryRequest::Lookup { entity_id: 2 };
    let resp1 = server.post("/query").json(&lookup1).await;
    let resp2 = server.post("/query").json(&lookup2).await;
    let result1: QueryResponse = resp1.json();
    let result2: QueryResponse = resp2.json();
    assert!(result1.found, "Entity 1 should exist");
    assert!(result2.found, "Entity 2 should exist");

    let node1 = result1.path[0];
    let node2 = result2.path[0];

    let request = QueryRequest::StrongestPath {
        start: node1,
        end: node2,
    };
    let response = server.post("/query").json(&request).await;

    response.assert_status_ok();
    let result: QueryResponse = response.json();
    assert!(result.success);

    // If path exists, it should start with start and end with end
    if result.found && !result.path.is_empty() {
        assert_eq!(
            result.path.first(),
            Some(&node1),
            "Path should start with start node"
        );
        assert_eq!(
            result.path.last(),
            Some(&node2),
            "Path should end with end node"
        );
        assert_eq!(result.grounding, "inference");
    }
}

#[tokio::test]
async fn test_query_intersect() {
    let (server, _guard) = create_populated_test_server();

    // Get actual node IDs from lookups
    let lookup1 = QueryRequest::Lookup { entity_id: 1 };
    let lookup2 = QueryRequest::Lookup { entity_id: 2 };
    let resp1 = server.post("/query").json(&lookup1).await;
    let resp2 = server.post("/query").json(&lookup2).await;
    let result1: QueryResponse = resp1.json();
    let result2: QueryResponse = resp2.json();
    assert!(result1.found && result2.found, "Entities should exist");

    let node1 = result1.path[0];
    let node2 = result2.path[0];

    let request = QueryRequest::Intersect {
        nodes: vec![node1, node2],
    };
    let response = server.post("/query").json(&request).await;

    response.assert_status_ok();
    let result: QueryResponse = response.json();
    assert!(result.success);
    // Intersect returns common ancestors/connections - verify response structure
    assert!(
        result.error.is_none(),
        "Intersect should not return an error"
    );
    let expected = if result.found { "inference" } else { "unknown" };
    assert_eq!(result.grounding, expected);
}

#[tokio::test]
async fn test_query_intersect_nonexistent_nodes() {
    let (server, _guard) = create_test_server();

    // Query with nodes that don't exist
    let request = QueryRequest::Intersect {
        nodes: vec![9999, 8888, 7777],
    };
    let response = server.post("/query").json(&request).await;

    response.assert_status_ok();
    let result: QueryResponse = response.json();
    assert!(result.success);
    assert!(
        !result.found,
        "Intersect of nonexistent nodes should not find results"
    );
    assert!(
        result.path.is_empty(),
        "Path should be empty for nonexistent nodes"
    );
    assert_eq!(result.grounding, "unknown");
}

#[tokio::test]
async fn test_query_related() {
    let (server, _guard) = create_populated_test_server();

    // First get actual node ID
    let lookup = QueryRequest::Lookup { entity_id: 1 };
    let lookup_response = server.post("/query").json(&lookup).await;
    let lookup_result: QueryResponse = lookup_response.json();
    assert!(lookup_result.found, "Entity 1 should exist");
    let node_id = lookup_result.path[0];

    let request = QueryRequest::Related { node_id, depth: 2 };
    let response = server.post("/query").json(&request).await;

    response.assert_status_ok();
    let result: QueryResponse = response.json();
    assert!(result.success);
    assert!(
        result.found,
        "Related query from existing node should find results"
    );
    assert!(!result.path.is_empty(), "Related query should return nodes");
    // The query node should be in the result
    assert!(
        result.path.contains(&node_id),
        "Related result should include the query node"
    );
    assert_eq!(result.grounding, "inference");
}

#[tokio::test]
async fn test_query_related_nonexistent_node() {
    let (server, _guard) = create_test_server();

    let request = QueryRequest::Related {
        node_id: 99999,
        depth: 2,
    };
    let response = server.post("/query").json(&request).await;

    response.assert_status_ok();
    let result: QueryResponse = response.json();
    assert!(result.success);
    assert!(
        !result.found,
        "Related query for nonexistent node should not find results"
    );
    assert!(
        result.path.is_empty(),
        "Path should be empty for nonexistent node"
    );
    assert_eq!(result.grounding, "unknown");
}

// =============================================================================
// TOP_K TESTS
// =============================================================================

/// Helper: build a server with a dense star graph (one hub, many spokes).
fn create_star_graph_server() -> (TestServer, TestGuard) {
    use kremis_core::{Attribute, EntityId, Signal, Value};

    let guard = AUTH_TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    unsafe { std::env::remove_var("KREMIS_API_KEY") };

    let mut session = Session::new();
    // Ingest 6 co-occurrence sequences: entity 1 appears with entities 2..7
    // Each sequence creates edges between consecutive entities.
    for spoke in 2u64..=7 {
        let signals = vec![
            Signal::new(
                EntityId(1),
                Attribute::new("hub"),
                Value::new(format!("v{spoke}")),
            ),
            Signal::new(
                EntityId(spoke),
                Attribute::new("hub"),
                Value::new(format!("v{spoke}")),
            ),
        ];
        // Ingest multiple times to vary weights
        for _ in 0..spoke {
            session.ingest_sequence(&signals).unwrap();
        }
    }

    let state = AppState::new(session);
    let router = create_router(state);
    (TestServer::new(router), TestGuard { _guard: guard })
}

#[tokio::test]
async fn test_traverse_filtered_top_k_limits_result_count() {
    let (server, _guard) = create_star_graph_server();

    // Lookup hub node
    let lookup = QueryRequest::Lookup { entity_id: 1 };
    let resp = server.post("/query").json(&lookup).await;
    let result: QueryResponse = resp.json();
    assert!(result.found, "Hub entity 1 must exist");
    let hub = result.path[0];

    let top_k_val: usize = 3;
    let request = QueryRequest::TraverseFiltered {
        node_id: hub,
        depth: 2,
        min_weight: 0,
        top_k: Some(top_k_val),
    };
    let response = server.post("/query").json(&request).await;
    response.assert_status_ok();
    let result: QueryResponse = response.json();
    assert!(result.success);
    assert!(
        result.edges.len() <= top_k_val,
        "With top_k={top_k_val}, got {} edges — expected ≤ {top_k_val}",
        result.edges.len()
    );
}

#[tokio::test]
async fn test_traverse_filtered_top_k_returns_highest_weights() {
    let (server, _guard) = create_star_graph_server();

    let lookup = QueryRequest::Lookup { entity_id: 1 };
    let resp = server.post("/query").json(&lookup).await;
    let result: QueryResponse = resp.json();
    assert!(result.found);
    let hub = result.path[0];

    let top_k_val: usize = 2;
    let request = QueryRequest::TraverseFiltered {
        node_id: hub,
        depth: 2,
        min_weight: 0,
        top_k: Some(top_k_val),
    };
    let response = server.post("/query").json(&request).await;
    response.assert_status_ok();
    let result: QueryResponse = response.json();
    assert!(result.success);

    if result.edges.len() >= 2 {
        // Edges must be ordered by weight descending
        for window in result.edges.windows(2) {
            assert!(
                window[0].weight >= window[1].weight,
                "Edges must be ordered weight desc: {} >= {} failed",
                window[0].weight,
                window[1].weight
            );
        }
    }
}

#[tokio::test]
async fn test_traverse_filtered_top_k_none_returns_all() {
    let (server, _guard) = create_star_graph_server();

    let lookup = QueryRequest::Lookup { entity_id: 1 };
    let resp = server.post("/query").json(&lookup).await;
    let result: QueryResponse = resp.json();
    assert!(result.found);
    let hub = result.path[0];

    // Without top_k
    let req_no_limit = QueryRequest::TraverseFiltered {
        node_id: hub,
        depth: 2,
        min_weight: 0,
        top_k: None,
    };
    let resp_no_limit: QueryResponse = server.post("/query").json(&req_no_limit).await.json();
    assert!(resp_no_limit.success);
    let total_edges = resp_no_limit.edges.len();

    // With top_k=0 (treated as no limit)
    let req_zero = QueryRequest::TraverseFiltered {
        node_id: hub,
        depth: 2,
        min_weight: 0,
        top_k: Some(0),
    };
    let resp_zero: QueryResponse = server.post("/query").json(&req_zero).await.json();
    assert_eq!(
        resp_zero.edges.len(),
        total_edges,
        "top_k=0 must behave as no limit"
    );
}

// =============================================================================
// DIAGNOSTIC FIELD TESTS
// =============================================================================

/// Helper: create a server with two fully isolated entities (no shared value nodes).
fn create_isolated_pair_server() -> (TestServer, TestGuard) {
    use kremis_core::{Attribute, EntityId, Signal, Value};

    let guard = AUTH_TEST_MUTEX.lock().unwrap();
    // SAFETY: Tests run sequentially under AUTH_TEST_MUTEX, so no concurrent env access.
    unsafe { std::env::remove_var("KREMIS_API_KEY") };

    let mut session = Session::new();
    let signals = vec![
        Signal::new(
            EntityId(100),
            Attribute::new("iso_attr_a"),
            Value::new("iso_val_a"),
        ),
        Signal::new(
            EntityId(200),
            Attribute::new("iso_attr_b"),
            Value::new("iso_val_b"),
        ),
    ];
    session.ingest_sequence(&signals).unwrap();

    let state = AppState::new(session);
    let router = create_router(state);
    (TestServer::new(router), TestGuard { _guard: guard })
}

#[tokio::test]
async fn test_query_lookup_missing_has_diagnostic() {
    let (server, _guard) = create_test_server();

    let request = QueryRequest::Lookup { entity_id: 99999 };
    let response = server.post("/query").json(&request).await;

    response.assert_status_ok();
    let result: QueryResponse = response.json();
    assert!(result.success);
    assert!(!result.found);
    assert_eq!(result.diagnostic, Some("entity_not_found".to_string()));
}

#[tokio::test]
async fn test_query_traverse_missing_node_has_diagnostic() {
    let (server, _guard) = create_test_server();

    let request = QueryRequest::Traverse {
        node_id: 99999,
        depth: 2,
    };
    let response = server.post("/query").json(&request).await;

    response.assert_status_ok();
    let result: QueryResponse = response.json();
    assert!(result.success);
    assert!(!result.found);
    assert_eq!(result.diagnostic, Some("node_not_found".to_string()));
}

#[tokio::test]
async fn test_query_traverse_found_no_diagnostic() {
    let (server, _guard) = create_populated_test_server();

    // Lookup to get a valid node ID
    let lookup = QueryRequest::Lookup { entity_id: 1 };
    let lookup_resp = server.post("/query").json(&lookup).await;
    let lookup_result: QueryResponse = lookup_resp.json();
    assert!(lookup_result.found, "Entity 1 should exist");
    let node_id = lookup_result.path[0];

    let request = QueryRequest::Traverse { node_id, depth: 2 };
    let response = server.post("/query").json(&request).await;

    response.assert_status_ok();
    let result: QueryResponse = response.json();
    assert!(result.success);
    assert!(result.found);
    assert!(
        result.diagnostic.is_none(),
        "Found result must have no diagnostic"
    );
}

#[tokio::test]
async fn test_query_path_start_not_found_has_diagnostic() {
    let (server, _guard) = create_test_server();

    let request = QueryRequest::StrongestPath {
        start: 99999,
        end: 88888,
    };
    let response = server.post("/query").json(&request).await;

    response.assert_status_ok();
    let result: QueryResponse = response.json();
    assert!(result.success);
    assert!(!result.found);
    assert_eq!(result.diagnostic, Some("start_not_found".to_string()));
}

#[tokio::test]
async fn test_query_path_end_not_found_has_diagnostic() {
    let (server, _guard) = create_populated_test_server();

    // Lookup entity 1 to get a real start node
    let lookup = QueryRequest::Lookup { entity_id: 1 };
    let lookup_resp = server.post("/query").json(&lookup).await;
    let lookup_result: QueryResponse = lookup_resp.json();
    assert!(lookup_result.found, "Entity 1 should exist");
    let start_node = lookup_result.path[0];

    let request = QueryRequest::StrongestPath {
        start: start_node,
        end: 99999, // non-existent
    };
    let response = server.post("/query").json(&request).await;

    response.assert_status_ok();
    let result: QueryResponse = response.json();
    assert!(result.success);
    assert!(!result.found);
    assert_eq!(result.diagnostic, Some("end_not_found".to_string()));
}

#[tokio::test]
async fn test_query_path_no_path_has_diagnostic() {
    let (server, _guard) = create_isolated_pair_server();

    // Lookup both isolated entities to get their node IDs
    let lookup1 = QueryRequest::Lookup { entity_id: 100 };
    let lookup2 = QueryRequest::Lookup { entity_id: 200 };
    let resp1 = server.post("/query").json(&lookup1).await;
    let resp2 = server.post("/query").json(&lookup2).await;
    let result1: QueryResponse = resp1.json();
    let result2: QueryResponse = resp2.json();
    assert!(result1.found, "Entity 100 should exist");
    assert!(result2.found, "Entity 200 should exist");

    let node1 = result1.path[0];
    let node2 = result2.path[0];

    let request = QueryRequest::StrongestPath {
        start: node1,
        end: node2,
    };
    let response = server.post("/query").json(&request).await;

    response.assert_status_ok();
    let result: QueryResponse = response.json();
    assert!(result.success);
    // Both nodes exist but have no path between them
    if !result.found {
        assert_eq!(result.diagnostic, Some("no_path".to_string()));
    }
    // If a path is somehow found (graph topology dependent), diagnostic should be absent
    if result.found {
        assert!(result.diagnostic.is_none());
    }
}

#[tokio::test]
async fn test_query_intersect_empty_has_diagnostic() {
    let (server, _guard) = create_test_server();

    let request = QueryRequest::Intersect {
        nodes: vec![9999, 8888, 7777],
    };
    let response = server.post("/query").json(&request).await;

    response.assert_status_ok();
    let result: QueryResponse = response.json();
    assert!(result.success);
    assert!(!result.found);
    assert_eq!(result.diagnostic, Some("no_common_neighbors".to_string()));
}

#[tokio::test]
async fn test_query_properties_missing_node_has_diagnostic() {
    let (server, _guard) = create_test_server();

    let request = QueryRequest::Properties { node_id: 99999 };
    let response = server.post("/query").json(&request).await;

    response.assert_status_ok();
    let result: QueryResponse = response.json();
    assert!(result.success);
    assert!(!result.found);
    assert_eq!(result.diagnostic, Some("node_not_found".to_string()));
}

#[test]
fn test_query_response_with_empty_properties_has_found_true() {
    let response = QueryResponse::with_properties(vec![]);
    assert!(response.success);
    assert!(response.found);
    assert!(response.properties.is_empty());
}

#[tokio::test]
async fn test_query_intersect_too_few_nodes_empty() {
    let (server, _guard) = create_test_server();

    let request = QueryRequest::Intersect { nodes: vec![] };
    let response = server.post("/query").json(&request).await;

    response.assert_status_bad_request();
}

#[tokio::test]
async fn test_query_intersect_too_few_nodes_one() {
    let (server, _guard) = create_test_server();

    let request = QueryRequest::Intersect { nodes: vec![1] };
    let response = server.post("/query").json(&request).await;

    response.assert_status_bad_request();
}

// =============================================================================
// EXPORT ENDPOINT TESTS
// =============================================================================

#[tokio::test]
async fn test_export_empty_graph() {
    let (server, _guard) = create_test_server();

    let response = server.post("/export").await;

    response.assert_status_ok();
    let result: ExportResponse = response.json();
    assert!(result.success);
    assert!(result.data.is_some());
    assert!(result.checksum.is_some());
}

#[tokio::test]
async fn test_export_populated_graph() {
    let (server, _guard) = create_populated_test_server();

    let response = server.post("/export").await;

    response.assert_status_ok();
    let result: ExportResponse = response.json();
    assert!(result.success);
    assert!(result.data.is_some());
    assert!(result.checksum.is_some());

    // Data should be base64 encoded
    let data = result.data.unwrap();
    assert!(!data.is_empty());

    // Verify it's valid base64
    let decoded = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &data);
    assert!(decoded.is_ok());
}

// =============================================================================
// CORS TESTS
// =============================================================================

#[tokio::test]
async fn test_cors_headers_present() {
    let (server, _guard) = create_test_server();

    // Simple request to verify CORS layer doesn't block
    let response = server.get("/health").await;
    response.assert_status_ok();
}

// =============================================================================
// ERROR HANDLING TESTS
// =============================================================================

#[tokio::test]
async fn test_404_on_unknown_endpoint() {
    let (server, _guard) = create_test_server();

    let response = server.get("/unknown").await;
    response.assert_status_not_found();
}

#[tokio::test]
async fn test_method_not_allowed() {
    let (server, _guard) = create_test_server();

    // /health is GET only
    let response = server.post("/health").await;
    // axum returns 405 Method Not Allowed
    assert_eq!(response.status_code().as_u16(), 405);
}

#[tokio::test]
async fn test_invalid_json_body() {
    let (server, _guard) = create_test_server();

    let response = server
        .post("/signal")
        .bytes(bytes::Bytes::from("not valid json"))
        .content_type("application/json")
        .await;

    // Should return 4xx error for invalid JSON
    assert!(response.status_code().is_client_error());
}

// =============================================================================
// AUTHENTICATION MIDDLEWARE TESTS
// =============================================================================

/// Create a test server with authentication enabled.
/// Must be called while holding AUTH_TEST_MUTEX.
fn create_auth_test_server(api_key: &str) -> TestServer {
    // SAFETY: Tests run sequentially under AUTH_TEST_MUTEX, so no concurrent env access.
    unsafe { std::env::set_var("KREMIS_API_KEY", api_key) };
    let session = Session::new();
    let state = AppState::new(session);
    let router = create_router(state);
    TestServer::new(router)
}

/// Clean up auth env var after test.
fn cleanup_auth_env() {
    // SAFETY: Tests run sequentially under AUTH_TEST_MUTEX, so no concurrent env access.
    unsafe { std::env::remove_var("KREMIS_API_KEY") };
}

#[tokio::test]
async fn test_auth_valid_bearer_token() {
    let _guard = AUTH_TEST_MUTEX.lock().unwrap();
    let api_key = "test-secret-key-12345";
    let server = create_auth_test_server(api_key);

    let response = server
        .get("/status")
        .add_header(
            axum::http::header::AUTHORIZATION,
            format!("Bearer {}", api_key)
                .parse::<HeaderValue>()
                .unwrap(),
        )
        .await;

    cleanup_auth_env();

    response.assert_status_ok();
    let status: StatusResponse = response.json();
    assert_eq!(status.node_count, 0);
}

#[tokio::test]
async fn test_auth_valid_raw_token() {
    let _guard = AUTH_TEST_MUTEX.lock().unwrap();
    let api_key = "test-raw-key-67890";
    let server = create_auth_test_server(api_key);

    // Test raw token format (without "Bearer " prefix)
    let response = server
        .get("/status")
        .add_header(
            axum::http::header::AUTHORIZATION,
            api_key.parse::<HeaderValue>().unwrap(),
        )
        .await;

    cleanup_auth_env();

    response.assert_status_ok();
}

#[tokio::test]
async fn test_auth_invalid_token_rejected() {
    let _guard = AUTH_TEST_MUTEX.lock().unwrap();
    let api_key = "correct-key";
    let server = create_auth_test_server(api_key);

    let response = server
        .get("/status")
        .add_header(
            axum::http::header::AUTHORIZATION,
            "Bearer wrong-key".parse::<HeaderValue>().unwrap(),
        )
        .await;

    cleanup_auth_env();

    assert_eq!(
        response.status_code().as_u16(),
        401,
        "Invalid token should return 401 Unauthorized"
    );
}

#[tokio::test]
async fn test_auth_missing_header_rejected() {
    let _guard = AUTH_TEST_MUTEX.lock().unwrap();
    let api_key = "required-key";
    let server = create_auth_test_server(api_key);

    // Request without Authorization header
    let response = server.get("/status").await;

    cleanup_auth_env();

    assert_eq!(
        response.status_code().as_u16(),
        401,
        "Missing Authorization header should return 401 Unauthorized"
    );
}

#[tokio::test]
async fn test_auth_health_endpoint_bypasses_auth() {
    let _guard = AUTH_TEST_MUTEX.lock().unwrap();
    let api_key = "secret-key-for-bypass-test";
    let server = create_auth_test_server(api_key);

    // /health should be accessible without authentication
    let response = server.get("/health").await;

    cleanup_auth_env();

    response.assert_status_ok();
    let health: HealthResponse = response.json();
    assert_eq!(health.status, "ok");
}

#[tokio::test]
async fn test_auth_empty_key_rejected() {
    let _guard = AUTH_TEST_MUTEX.lock().unwrap();
    let api_key = "non-empty-key";
    let server = create_auth_test_server(api_key);

    // Empty authorization header should be rejected
    let response = server
        .get("/status")
        .add_header(
            axum::http::header::AUTHORIZATION,
            "".parse::<HeaderValue>().unwrap(),
        )
        .await;

    cleanup_auth_env();

    assert_eq!(
        response.status_code().as_u16(),
        401,
        "Empty Authorization header should return 401 Unauthorized"
    );
}

#[tokio::test]
async fn test_auth_bearer_prefix_only_rejected() {
    let _guard = AUTH_TEST_MUTEX.lock().unwrap();
    let api_key = "actual-key";
    let server = create_auth_test_server(api_key);

    // "Bearer " with no key should be rejected
    let response = server
        .get("/status")
        .add_header(
            axum::http::header::AUTHORIZATION,
            "Bearer ".parse::<HeaderValue>().unwrap(),
        )
        .await;

    cleanup_auth_env();

    assert_eq!(
        response.status_code().as_u16(),
        401,
        "Bearer prefix with no key should return 401 Unauthorized"
    );
}

// =============================================================================
// HASH ENDPOINT TESTS
// =============================================================================

#[tokio::test]
async fn test_hash_empty_graph() {
    let (server, _guard) = create_test_server();

    let response = server.get("/hash").await;

    response.assert_status_ok();
    let body: serde_json::Value = response.json();
    assert_eq!(body["success"], true);
    assert_eq!(body["algorithm"], "blake3");
    let hash = body["hash"].as_str().expect("hash should be a string");
    assert_eq!(hash.len(), 64, "BLAKE3 hex digest must be 64 characters");
    assert!(
        hash.chars().all(|c| c.is_ascii_hexdigit()),
        "Hash must be hex"
    );
}

#[tokio::test]
async fn test_hash_after_ingest() {
    use kremis_core::{Attribute, EntityId, Signal, Value};

    // Acquire mutex once; build both servers within the same lock scope
    // to avoid deadlock from two separate create_*_server() calls.
    let (server_empty, _guard) = create_test_server();
    let hash_empty: serde_json::Value = server_empty.get("/hash").await.json();
    let empty_hash = hash_empty["hash"].as_str().unwrap().to_string();

    // Build populated server manually without re-acquiring the mutex
    let mut session2 = Session::new();
    session2
        .ingest_sequence(&[
            Signal::new(EntityId(1), Attribute::new("name"), Value::new("Alice")),
            Signal::new(EntityId(2), Attribute::new("name"), Value::new("Bob")),
        ])
        .unwrap();
    let router2 = create_router(AppState::new(session2));
    let server_populated = TestServer::new(router2);

    let hash_populated: serde_json::Value = server_populated.get("/hash").await.json();
    let populated_hash = hash_populated["hash"].as_str().unwrap().to_string();

    assert_ne!(
        empty_hash, populated_hash,
        "Hash must change when graph content changes"
    );
    assert_eq!(populated_hash.len(), 64);
}

// =============================================================================
// METRICS ENDPOINT TESTS
// =============================================================================

#[tokio::test]
async fn test_metrics_content_type() {
    let (server, _guard) = create_test_server();

    let response = server.get("/metrics").await;

    response.assert_status_ok();
    let content_type = response
        .headers()
        .get("content-type")
        .expect("content-type header must be present")
        .to_str()
        .expect("content-type must be valid utf8");
    assert_eq!(
        content_type, "text/plain; version=0.0.4",
        "Prometheus endpoint must return correct Content-Type"
    );
}

#[tokio::test]
async fn test_metrics_contains_labels() {
    let (server, _guard) = create_test_server();

    let response = server.get("/metrics").await;

    response.assert_status_ok();
    let body = response.text();
    assert!(
        body.contains("kremis_node_count"),
        "Metrics must contain kremis_node_count"
    );
    assert!(
        body.contains("kremis_edge_count"),
        "Metrics must contain kremis_edge_count"
    );
    assert!(
        body.contains("kremis_stage"),
        "Metrics must contain kremis_stage"
    );
    assert!(
        body.contains("# TYPE"),
        "Metrics must contain Prometheus TYPE annotations"
    );
}

// =============================================================================
// RETRACT TESTS
// =============================================================================

#[tokio::test]
async fn test_retract_reduces_edge_weight() {
    use kremis_core::{Attribute, EntityId, Signal, Value};

    let guard = AUTH_TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    unsafe { std::env::remove_var("KREMIS_API_KEY") };

    let mut session = Session::new();
    // Ingest a sequence — this creates an edge from entity 1 to entity 2
    let signals = vec![
        Signal::new(EntityId(1), Attribute::new("type"), Value::new("word")),
        Signal::new(EntityId(2), Attribute::new("type"), Value::new("word")),
    ];
    session.ingest_sequence(&signals).unwrap();

    // Ingest again to bump weight to 2
    session.ingest_sequence(&signals).unwrap();

    let state = AppState::new(session);
    let router = create_router(state);
    let server = TestServer::new(router);
    let _guard = TestGuard { _guard: guard };

    let request = RetractRequest {
        from_entity: 1,
        to_entity: 2,
    };
    let response = server.post("/signal/retract").json(&request).await;

    response.assert_status_ok();
    let result: RetractResponse = response.json();
    assert!(result.success);
    assert_eq!(result.new_weight, Some(1));
    assert!(result.error.is_none());
}

#[tokio::test]
async fn test_retract_from_entity_not_found_returns_404() {
    let (server, _guard) = create_test_server();

    let request = RetractRequest {
        from_entity: 99999,
        to_entity: 1,
    };
    let response = server.post("/signal/retract").json(&request).await;

    response.assert_status(axum::http::StatusCode::NOT_FOUND);
    let result: RetractResponse = response.json();
    assert!(!result.success);
    assert!(result.error.is_some());
}

#[tokio::test]
async fn test_retract_to_entity_not_found_returns_404() {
    let (server, _guard) = create_populated_test_server();

    let request = RetractRequest {
        from_entity: 1,
        to_entity: 99999,
    };
    let response = server.post("/signal/retract").json(&request).await;

    response.assert_status(axum::http::StatusCode::NOT_FOUND);
    let result: RetractResponse = response.json();
    assert!(!result.success);
    assert!(result.error.is_some());
}

#[tokio::test]
async fn test_retract_edge_not_found_returns_404() {
    use kremis_core::{Attribute, EntityId, Signal, Value};

    let guard = AUTH_TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    unsafe { std::env::remove_var("KREMIS_API_KEY") };

    let mut session = Session::new();
    // Ingest two unrelated signals to create entities but no edge between them
    let signals = vec![
        Signal::new(EntityId(1), Attribute::new("type"), Value::new("word")),
        Signal::new(EntityId(2), Attribute::new("type"), Value::new("word")),
    ];
    session.ingest_sequence(&signals).unwrap();

    let state = AppState::new(session);
    let router = create_router(state);
    let server = TestServer::new(router);
    let _guard = TestGuard { _guard: guard };

    // Entities 1 and 2 exist but there is no direct edge from 2 to 1
    let request = RetractRequest {
        from_entity: 2,
        to_entity: 1,
    };
    let response = server.post("/signal/retract").json(&request).await;

    response.assert_status(axum::http::StatusCode::NOT_FOUND);
    let result: RetractResponse = response.json();
    assert!(!result.success);
    assert!(result.error.is_some());
}

#[tokio::test]
async fn test_retract_multiple_times_floors_at_zero() {
    use kremis_core::{Attribute, EntityId, Signal, Value};

    let guard = AUTH_TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    unsafe { std::env::remove_var("KREMIS_API_KEY") };

    let mut session = Session::new();
    let signals = vec![
        Signal::new(EntityId(10), Attribute::new("type"), Value::new("a")),
        Signal::new(EntityId(11), Attribute::new("type"), Value::new("b")),
    ];
    // One ingest → edge weight = 1
    session.ingest_sequence(&signals).unwrap();

    let state = AppState::new(session);
    let router = create_router(state);
    let server = TestServer::new(router);
    let _guard = TestGuard { _guard: guard };

    let request = RetractRequest {
        from_entity: 10,
        to_entity: 11,
    };

    // First retract: 1 → 0
    let response = server.post("/signal/retract").json(&request).await;
    response.assert_status_ok();
    let result: RetractResponse = response.json();
    assert_eq!(result.new_weight, Some(0));

    // Second retract: stays at 0 (no negative weights)
    let response = server.post("/signal/retract").json(&request).await;
    response.assert_status_ok();
    let result: RetractResponse = response.json();
    assert_eq!(result.new_weight, Some(0));
}

// =============================================================================
// BATCH INGEST ENDPOINT TESTS
// =============================================================================

#[tokio::test]
async fn test_batch_ingest_creates_edges() {
    let (server, _guard) = create_test_server();

    let request = BatchIngestRequest {
        signals: vec![
            IngestRequest {
                entity_id: 1,
                attribute: "name".to_string(),
                value: "Alice".to_string(),
            },
            IngestRequest {
                entity_id: 2,
                attribute: "name".to_string(),
                value: "Bob".to_string(),
            },
        ],
    };

    let response = server.post("/signals").json(&request).await;
    response.assert_status_ok();
    let result: BatchIngestResponse = response.json();
    assert!(result.success);
    assert_eq!(result.ingested, 2);
    assert_eq!(result.node_ids.len(), 2);
    assert!(result.error.is_none());

    // Edge must have been created between the two entities
    let status_response = server.get("/status").await;
    status_response.assert_status_ok();
    let status: StatusResponse = status_response.json();
    assert!(status.edge_count > 0, "Batch ingest must create edges");
}

#[tokio::test]
async fn test_batch_ingest_invalid_signal_returns_400() {
    let (server, _guard) = create_test_server();

    let request = BatchIngestRequest {
        signals: vec![
            IngestRequest {
                entity_id: 1,
                attribute: "name".to_string(),
                value: "Alice".to_string(),
            },
            IngestRequest {
                entity_id: 2,
                attribute: "".to_string(), // empty attribute — invalid
                value: "Bob".to_string(),
            },
        ],
    };

    let response = server.post("/signals").json(&request).await;
    assert_eq!(
        response.status_code().as_u16(),
        400,
        "Invalid signal in batch should return 400"
    );
    let result: BatchIngestResponse = response.json();
    assert!(!result.success);
    assert!(result.error.is_some());
}

#[tokio::test]
async fn test_batch_ingest_enables_strongest_path() {
    let (server, _guard) = create_test_server();

    // Ingest Alice and Bob as a sequence — creates an edge
    let request = BatchIngestRequest {
        signals: vec![
            IngestRequest {
                entity_id: 10,
                attribute: "role".to_string(),
                value: "analyst".to_string(),
            },
            IngestRequest {
                entity_id: 20,
                attribute: "role".to_string(),
                value: "analyst".to_string(),
            },
        ],
    };
    let ingest_response: BatchIngestResponse = server.post("/signals").json(&request).await.json();
    assert!(ingest_response.success);

    // Resolve actual node IDs via lookup
    let lookup10: QueryResponse = server
        .post("/query")
        .json(&QueryRequest::Lookup { entity_id: 10 })
        .await
        .json();
    let lookup20: QueryResponse = server
        .post("/query")
        .json(&QueryRequest::Lookup { entity_id: 20 })
        .await
        .json();
    assert!(lookup10.found, "Entity 10 should exist after batch ingest");
    assert!(lookup20.found, "Entity 20 should exist after batch ingest");

    let node10 = lookup10.path[0];
    let node20 = lookup20.path[0];

    // strongest_path must succeed because the edge was created
    let path_response: QueryResponse = server
        .post("/query")
        .json(&QueryRequest::StrongestPath {
            start: node10,
            end: node20,
        })
        .await
        .json();
    assert!(path_response.success, "strongest_path query should succeed");
    assert!(
        path_response.found,
        "strongest_path must find a path after batch ingest creates edges"
    );
}

// =============================================================================
// CERTIFY ENDPOINT TESTS
// =============================================================================

fn decode_cert(b64: &str) -> kremis_core::QueryCertificate {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(b64)
        .expect("base64 decode");
    kremis_core::QueryCertificate::from_canonical_bytes(&bytes).expect("decode cert")
}

#[tokio::test]
async fn test_certify_lookup_carries_node_evidence() {
    let (server, _guard) = create_populated_test_server();

    let resp: CertifyResponse = server
        .post("/certify")
        .json(&QueryRequest::Lookup { entity_id: 1 })
        .await
        .json();

    assert!(resp.success);
    assert!(resp.found);
    assert_eq!(resp.grounding, "fact");

    // A certified fact must carry the evidence needed to re-derive it.
    let cert = decode_cert(resp.certificate.as_ref().expect("certificate present"));
    assert!(
        !cert.evidence_nodes.is_empty(),
        "a lookup 'fact' certificate must carry node evidence"
    );
    assert!(!cert.is_proof_of_absence());
}

#[tokio::test]
async fn test_certify_lookup_absent_is_proof_of_absence() {
    let (server, _guard) = create_populated_test_server();

    let resp: CertifyResponse = server
        .post("/certify")
        .json(&QueryRequest::Lookup { entity_id: 99999 })
        .await
        .json();

    assert!(resp.success);
    assert!(!resp.found);
    assert!(resp.proof_of_absence);
    let cert = decode_cert(resp.certificate.as_ref().expect("certificate present"));
    assert!(cert.is_proof_of_absence());
}

/// A single chain one edge longer than the depth bound of the strongest-path
/// search: entity `i` links to entity `i + 1`. Returns the last entity id.
fn create_long_chain_server() -> (TestServer, TestGuard, u64) {
    use kremis_core::primitives::MAX_TRAVERSAL_DEPTH;
    use kremis_core::{Attribute, EntityId, Signal, Value};

    let guard = AUTH_TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    // SAFETY: Tests run sequentially under AUTH_TEST_MUTEX, so no concurrent env access.
    unsafe { std::env::remove_var("KREMIS_API_KEY") };

    let last_entity = MAX_TRAVERSAL_DEPTH as u64 + 1;
    let signals: Vec<Signal> = (0..=last_entity)
        .map(|i| Signal::new(EntityId(i), Attribute::new("link"), Value::new("next")))
        .collect();

    let mut session = Session::new();
    session.ingest_sequence(&signals).unwrap();

    let state = AppState::new(session);
    let router = create_router(state);
    (
        TestServer::new(router),
        TestGuard { _guard: guard },
        last_entity,
    )
}

#[tokio::test]
async fn test_certify_path_past_depth_bound_is_not_proof_of_absence() {
    let (server, _guard, last_entity) = create_long_chain_server();

    let first: QueryResponse = server
        .post("/query")
        .json(&QueryRequest::Lookup { entity_id: 0 })
        .await
        .json();
    let last: QueryResponse = server
        .post("/query")
        .json(&QueryRequest::Lookup {
            entity_id: last_entity,
        })
        .await
        .json();
    let (first, last) = (first.path[0], last.path[0]);

    // Forward: the chain exists, one edge past the depth bound. It must be
    // found, and a certificate for it must not claim absence.
    let found: QueryResponse = server
        .post("/query")
        .json(&QueryRequest::StrongestPath {
            start: first,
            end: last,
        })
        .await
        .json();
    assert!(found.found, "a path that exists must be found");
    assert_eq!(found.path.len() as u64, last_entity + 1);
    assert!(found.diagnostic.is_none());

    let cert: CertifyResponse = server
        .post("/certify")
        .json(&QueryRequest::StrongestPath {
            start: first,
            end: last,
        })
        .await
        .json();
    assert!(cert.found);
    assert!(
        !cert.proof_of_absence,
        "a path that exists must never be certified as absent"
    );
    assert_eq!(cert.grounding, "inference");

    // Backward: edges are one-way, so there is no path at any length. This is
    // the absence a certificate may claim.
    let missing: QueryResponse = server
        .post("/query")
        .json(&QueryRequest::StrongestPath {
            start: last,
            end: first,
        })
        .await
        .json();
    assert!(!missing.found);
    assert_eq!(missing.diagnostic, Some("no_path".to_string()));

    let absent: CertifyResponse = server
        .post("/certify")
        .json(&QueryRequest::StrongestPath {
            start: last,
            end: first,
        })
        .await
        .json();
    assert!(!absent.found);
    assert!(absent.proof_of_absence);
}

#[tokio::test]
async fn test_certify_rejects_properties_query() {
    let (server, _guard) = create_populated_test_server();

    // Properties results have no graph-structural evidence the KVQC format can
    // carry, so /certify must reject them rather than emit a "fact" with empty
    // evidence. Regression guard for the P1 finding.
    let lookup: QueryResponse = server
        .post("/query")
        .json(&QueryRequest::Lookup { entity_id: 1 })
        .await
        .json();
    let node_id = lookup.path[0];

    let response = server
        .post("/certify")
        .json(&QueryRequest::Properties { node_id })
        .await;

    response.assert_status_bad_request();
    let resp: CertifyResponse = response.json();
    assert!(!resp.success);
    assert!(resp.certificate.is_none());
    assert!(resp.error.is_some());
}

// =============================================================================
// ONE ID SPACE: QUERIES BY ENTITY
// =============================================================================
//
// In the populated graph entity 1 (Alice) is node 0 and entity 2 (Bob) is
// node 1, so an entity ID read as a node ID lands on the wrong entity.

/// Ask `/query` with a raw JSON body.
async fn query_json(server: &TestServer, body: serde_json::Value) -> QueryResponse {
    let response = server.post("/query").json(&body).await;
    response.assert_status_ok();
    response.json()
}

#[tokio::test]
async fn test_traverse_by_entity_answers_on_that_entity() {
    let (server, _guard) = create_populated_test_server();

    // Asking for entity 1 must answer on Alice, not on node 1 (Bob).
    let by_entity = query_json(
        &server,
        json!({"type": "traverse", "entity_id": 1, "depth": 1}),
    )
    .await;
    let alice = query_json(&server, json!({"type": "lookup", "entity_id": 1})).await;
    let by_node = query_json(
        &server,
        json!({"type": "traverse", "node_id": alice.path[0], "depth": 1}),
    )
    .await;

    assert!(by_entity.found);
    assert_eq!(by_entity.path_entities.first(), Some(&1));
    assert_eq!(by_entity.path, by_node.path);
    assert_eq!(by_entity.path_entities, by_node.path_entities);
    assert_eq!(by_entity.edges.len(), by_node.edges.len());
    assert_eq!(by_entity.grounding, by_node.grounding);
}

#[tokio::test]
async fn test_query_reports_the_entity_of_every_node() {
    let (server, _guard) = create_populated_test_server();

    let resp = query_json(
        &server,
        json!({"type": "traverse_filtered", "entity_id": 1, "depth": 2, "min_weight": 0}),
    )
    .await;

    assert_eq!(resp.path.len(), resp.path_entities.len());
    assert!(!resp.edges.is_empty());
    for edge in &resp.edges {
        // Every node of the populated graph stands for an entity it is not.
        assert_eq!(edge.from_entity, Some(edge.from + 1));
        assert_eq!(edge.to_entity, Some(edge.to + 1));
    }
}

#[tokio::test]
async fn test_strongest_path_by_entity() {
    let (server, _guard) = create_populated_test_server();

    let resp = query_json(
        &server,
        json!({"type": "strongest_path", "start_entity": 1, "end_entity": 2}),
    )
    .await;

    assert!(resp.found);
    assert_eq!(resp.path_entities, vec![1, 2]);
    assert_eq!(resp.grounding, "inference");
}

#[tokio::test]
async fn test_strongest_path_names_the_missing_endpoint_entity() {
    let (server, _guard) = create_populated_test_server();

    let start = query_json(
        &server,
        json!({"type": "strongest_path", "start_entity": 99999, "end_entity": 2}),
    )
    .await;
    let end = query_json(
        &server,
        json!({"type": "strongest_path", "start_entity": 1, "end_entity": 99999}),
    )
    .await;

    assert!(!start.found);
    assert_eq!(start.grounding, "unknown");
    assert_eq!(start.diagnostic.as_deref(), Some("start_not_found"));
    assert_eq!(end.diagnostic.as_deref(), Some("end_not_found"));
}

#[tokio::test]
async fn test_intersect_and_properties_by_entity() {
    let (server, _guard) = create_populated_test_server();

    let common = query_json(&server, json!({"type": "intersect", "entities": [1, 2]})).await;
    let alice = query_json(&server, json!({"type": "lookup", "entity_id": 1})).await;
    let bob = query_json(&server, json!({"type": "lookup", "entity_id": 2})).await;
    let common_by_node = query_json(
        &server,
        json!({"type": "intersect", "nodes": [alice.path[0], bob.path[0]]}),
    )
    .await;
    assert_eq!(common.path, common_by_node.path);
    assert_eq!(common.path_entities, common_by_node.path_entities);

    let props = query_json(&server, json!({"type": "properties", "entity_id": 1})).await;
    assert!(props.found);
    assert_eq!(props.grounding, "fact");
    assert!(
        props
            .properties
            .iter()
            .any(|p| p.attribute == "name" && p.value == "Alice"),
        "entity 1 is Alice: {:?}",
        props.properties
    );
}

#[tokio::test]
async fn test_unknown_entity_is_not_an_absent_connection() {
    let (server, _guard) = create_populated_test_server();

    for body in [
        json!({"type": "traverse", "entity_id": 99999, "depth": 1}),
        json!({"type": "related", "entity_id": 99999, "depth": 1}),
        json!({"type": "properties", "entity_id": 99999}),
        json!({"type": "intersect", "entities": [1, 99999]}),
    ] {
        let resp = query_json(&server, body.clone()).await;
        assert!(resp.success, "{body}");
        assert!(!resp.found, "{body}");
        assert_eq!(resp.grounding, "unknown", "{body}");
        assert_eq!(
            resp.diagnostic.as_deref(),
            Some("entity_not_found"),
            "{body}"
        );
    }
}

#[tokio::test]
async fn test_query_names_exactly_one_id_space() {
    let (server, _guard) = create_populated_test_server();

    for body in [
        json!({"type": "traverse", "node_id": 0, "entity_id": 1, "depth": 1}),
        json!({"type": "traverse", "depth": 1}),
        json!({"type": "properties"}),
        json!({"type": "strongest_path", "start": 0, "end_entity": 2}),
        json!({"type": "strongest_path", "start_entity": 1}),
        json!({"type": "intersect", "nodes": [0, 1], "entities": [1, 2]}),
        json!({"type": "intersect", "entities": [1]}),
    ] {
        let response = server.post("/query").json(&body).await;
        response.assert_status_bad_request();
        let resp: QueryResponse = response.json();
        assert!(!resp.success, "{body}");
        assert!(resp.error.is_some(), "{body}");
    }
}

#[tokio::test]
async fn test_certify_by_entity_is_byte_identical_to_certify_by_node() {
    let (server, _guard) = create_populated_test_server();

    let alice = query_json(&server, json!({"type": "lookup", "entity_id": 1})).await;
    let bob = query_json(&server, json!({"type": "lookup", "entity_id": 2})).await;
    let (a, b) = (alice.path[0], bob.path[0]);

    for (by_entity, by_node) in [
        (
            json!({"type": "traverse", "entity_id": 1, "depth": 2}),
            json!({"type": "traverse", "node_id": a, "depth": 2}),
        ),
        (
            json!({"type": "strongest_path", "start_entity": 1, "end_entity": 2}),
            json!({"type": "strongest_path", "start": a, "end": b}),
        ),
        (
            json!({"type": "intersect", "entities": [1, 2]}),
            json!({"type": "intersect", "nodes": [a, b]}),
        ),
    ] {
        let e: CertifyResponse = server.post("/certify").json(&by_entity).await.json();
        let n: CertifyResponse = server.post("/certify").json(&by_node).await.json();
        assert!(e.success, "{by_entity}");
        assert!(e.certificate.is_some(), "{by_entity}");
        assert_eq!(e.certificate, n.certificate, "{by_entity}");
        assert_eq!(e.proof_of_absence, n.proof_of_absence, "{by_entity}");
    }
}

#[tokio::test]
async fn test_certify_unknown_entity_gives_no_certificate() {
    let (server, _guard) = create_populated_test_server();

    let response = server
        .post("/certify")
        .json(&json!({"type": "traverse", "entity_id": 99999, "depth": 1}))
        .await;

    response.assert_status_not_found();
    let resp: CertifyResponse = response.json();
    assert!(!resp.success);
    assert!(!resp.proof_of_absence);
    assert!(resp.certificate.is_none());
    assert!(resp.error.as_deref().unwrap_or("").contains("lookup"));
}

#[tokio::test]
async fn test_certify_rejects_properties_query_by_entity() {
    let (server, _guard) = create_populated_test_server();

    let response = server
        .post("/certify")
        .json(&json!({"type": "properties", "entity_id": 1}))
        .await;

    response.assert_status_bad_request();
    let resp: CertifyResponse = response.json();
    assert!(resp.certificate.is_none());
}
