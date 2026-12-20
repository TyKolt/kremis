//! # API Endpoint Handlers
//!
//! This module implements the actual HTTP endpoint handlers.

use super::{
    AppState,
    types::{
        BatchIngestRequest, BatchIngestResponse, CertifyResponse, ExportResponse, HealthResponse,
        IngestRequest, IngestResponse, PropertyJson, QueryInput, QueryRequest, QueryResponse,
        RetractRequest, RetractResponse, StageResponse, StatusResponse,
    },
};
use axum::{Json, extract::State, http::StatusCode, response::IntoResponse};
use kremis_core::{
    Artifact, EdgeWeight, EntityId, KremisError, NodeId, QueryCertificate, Session,
    certificate::state_hash,
    export::{canonical_checksum, canonical_crypto_hash, export_canonical},
    primitives::{
        MAX_INTERSECT_NODES, MAX_SEQUENCE_LENGTH, MAX_TRAVERSAL_DEPTH, MIN_INTERSECT_NODES,
    },
    system::{GraphMetrics, Stage, StageAssessor},
};
use std::collections::BTreeSet;

// =============================================================================
// HEALTH HANDLER
// =============================================================================

/// Health check endpoint.
pub async fn health_handler() -> impl IntoResponse {
    Json(HealthResponse::default())
}

// =============================================================================
// STATUS HANDLER
// =============================================================================

/// Get graph status.
pub async fn status_handler(State(state): State<AppState>) -> impl IntoResponse {
    let session = state.session.read().await;
    let metrics = GraphMetrics::from_session(&session);

    let response = StatusResponse {
        node_count: metrics.node_count,
        edge_count: metrics.edge_count,
        stable_edges: metrics.stable_edge_count,
        density_millionths: metrics.density_millionths,
    };

    (StatusCode::OK, Json(response))
}

// =============================================================================
// STAGE HANDLER
// =============================================================================

/// Get developmental stage.
pub async fn stage_handler(State(state): State<AppState>) -> impl IntoResponse {
    let session = state.session.read().await;
    let assessor = StageAssessor::new();
    let progress = assessor.progress_to_next_session(&session);

    let response = StageResponse {
        stage: format!("{:?}", progress.current),
        name: progress.current.name().to_string(),
        progress_percent: progress.percent,
        stable_edges_needed: progress.stable_edges_needed,
        stable_edges_current: progress.stable_edges_current,
    };

    (StatusCode::OK, Json(response))
}

// =============================================================================
// INGEST HANDLER
// =============================================================================

/// Ingest a signal.
pub async fn ingest_handler(
    State(state): State<AppState>,
    Json(request): Json<IngestRequest>,
) -> impl IntoResponse {
    // Validate and convert request to signal
    let signal = match request.to_signal() {
        Ok(s) => s,
        Err(e) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(IngestResponse::error(format!("Invalid signal: {}", e))),
            );
        }
    };

    // Get write lock and ingest
    let mut session = state.session.write().await;
    match session.ingest(&signal) {
        Ok(node_id) => (StatusCode::OK, Json(IngestResponse::success(node_id))),
        Err(e) => {
            let status = match &e {
                KremisError::PropertyLimitExceeded(_, _) => StatusCode::BAD_REQUEST,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            };
            (
                status,
                Json(IngestResponse::error(format!("Ingest failed: {}", e))),
            )
        }
    }
}

// =============================================================================
// BATCH INGEST HANDLER
// =============================================================================

/// Ingest a sequence of signals, creating edges between adjacent entities.
pub async fn batch_ingest_handler(
    State(state): State<AppState>,
    Json(request): Json<BatchIngestRequest>,
) -> impl IntoResponse {
    // Reject oversized batches before any allocation (DoS guard — CWE-770).
    if request.signals.len() > MAX_SEQUENCE_LENGTH {
        return (
            StatusCode::BAD_REQUEST,
            Json(BatchIngestResponse::error(format!(
                "Batch too large: {} signals (max {})",
                request.signals.len(),
                MAX_SEQUENCE_LENGTH
            ))),
        );
    }

    // Validate all signals before touching the session
    let mut signals = Vec::new();
    for req in &request.signals {
        match req.to_signal() {
            Ok(s) => signals.push(s),
            Err(e) => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(BatchIngestResponse::error(format!("Invalid signal: {}", e))),
                );
            }
        }
    }

    let mut session = state.session.write().await;
    match session.ingest_sequence(&signals) {
        Ok(node_ids) => (StatusCode::OK, Json(BatchIngestResponse::success(node_ids))),
        Err(e) => {
            let status = match &e {
                KremisError::PropertyLimitExceeded(_, _) => StatusCode::BAD_REQUEST,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            };
            (
                status,
                Json(BatchIngestResponse::error(format!("Ingest failed: {}", e))),
            )
        }
    }
}

// =============================================================================
// RETRACT HANDLER
// =============================================================================

/// Retract a signal — decrement the weight of an edge between two entities.
///
/// Returns 404 if either entity or the edge does not exist.
pub async fn retract_handler(
    State(state): State<AppState>,
    Json(request): Json<RetractRequest>,
) -> impl IntoResponse {
    let mut session = state.session.write().await;

    let from_node = match session.lookup_entity(EntityId(request.from_entity)) {
        Some(n) => n,
        None => {
            return (
                StatusCode::NOT_FOUND,
                Json(RetractResponse::error("from_entity not found")),
            );
        }
    };
    let to_node = match session.lookup_entity(EntityId(request.to_entity)) {
        Some(n) => n,
        None => {
            return (
                StatusCode::NOT_FOUND,
                Json(RetractResponse::error("to_entity not found")),
            );
        }
    };

    match session.decrement_edge(from_node, to_node) {
        Ok(()) => {
            // Intentional degradation: decrement already succeeded, weight read
            // is best-effort for the response body only.
            let new_weight = match session.get_edge(from_node, to_node) {
                Ok(Some(w)) => w.value(),
                Ok(None) | Err(_) => 0,
            };
            (StatusCode::OK, Json(RetractResponse::success(new_weight)))
        }
        Err(KremisError::EdgeNotFound(_, _)) => (
            StatusCode::NOT_FOUND,
            Json(RetractResponse::error("edge not found")),
        ),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(RetractResponse::error(format!("retract failed: {}", e))),
        ),
    }
}

// =============================================================================
// QUERY HANDLER
// =============================================================================

/// Execute a query.
pub async fn query_handler(
    State(state): State<AppState>,
    Json(input): Json<QueryInput>,
) -> impl IntoResponse {
    let session = state.session.read().await;
    let request = match resolve_query(&session, input) {
        Ok(Resolved::Query(request)) => request,
        Ok(Resolved::MissingEntity(reason)) => {
            return (
                StatusCode::OK,
                Json(QueryResponse::not_found().with_diagnostic(reason)),
            );
        }
        Err(msg) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(QueryResponse::error(format!("Invalid query: {msg}"))),
            );
        }
    };
    match execute_query_session(&session, &request)
        .and_then(|response| attach_entities(&session, response))
    {
        Ok(response) => (StatusCode::OK, Json(response)),
        Err(e) => {
            let status = match &e {
                KremisError::InvalidSignal => StatusCode::BAD_REQUEST,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            };
            (
                status,
                Json(QueryResponse::error(format!("Query failed: {}", e))),
            )
        }
    }
}

/// An incoming query once the entities it names are resolved.
enum Resolved {
    /// The query in node space: what runs and what a certificate describes.
    Query(QueryRequest),
    /// The request names an entity the graph does not contain. Carries the
    /// diagnostic: an absent entity is not an absent connection.
    MissingEntity(&'static str),
}

/// The node a request names, given as a node ID or as an entity ID.
///
/// `Ok(None)`: the request names an entity the graph does not contain. A node
/// ID passes through unchecked, so the node form behaves exactly as before.
fn named_node(
    session: &Session,
    node_id: Option<u64>,
    entity_id: Option<u64>,
) -> Result<Option<u64>, String> {
    match (node_id, entity_id) {
        (Some(node), None) => Ok(Some(node)),
        (None, Some(entity)) => Ok(session.lookup_entity(EntityId(entity)).map(|n| n.0)),
        _ => Err("give exactly one of node_id and entity_id".to_string()),
    }
}

/// Resolve the entities a request names to nodes, before anything runs.
///
/// `Err` carries the reason the request is malformed (a 400).
fn resolve_query(session: &Session, input: QueryInput) -> Result<Resolved, String> {
    const ENTITY_NOT_FOUND: &str = "entity_not_found";
    let resolved = match input {
        QueryInput::Lookup { entity_id } => Resolved::Query(QueryRequest::Lookup { entity_id }),
        QueryInput::Traverse {
            node_id,
            entity_id,
            depth,
        } => match named_node(session, node_id, entity_id)? {
            Some(node_id) => Resolved::Query(QueryRequest::Traverse { node_id, depth }),
            None => Resolved::MissingEntity(ENTITY_NOT_FOUND),
        },
        QueryInput::TraverseFiltered {
            node_id,
            entity_id,
            depth,
            min_weight,
            top_k,
        } => match named_node(session, node_id, entity_id)? {
            Some(node_id) => Resolved::Query(QueryRequest::TraverseFiltered {
                node_id,
                depth,
                min_weight,
                top_k,
            }),
            None => Resolved::MissingEntity(ENTITY_NOT_FOUND),
        },
        QueryInput::StrongestPath {
            start,
            end,
            start_entity,
            end_entity,
        } => match (start, end, start_entity, end_entity) {
            (Some(start), Some(end), None, None) => {
                Resolved::Query(QueryRequest::StrongestPath { start, end })
            }
            (None, None, Some(start_entity), Some(end_entity)) => {
                let start = session.lookup_entity(EntityId(start_entity));
                let end = session.lookup_entity(EntityId(end_entity));
                match (start, end) {
                    (Some(start), Some(end)) => Resolved::Query(QueryRequest::StrongestPath {
                        start: start.0,
                        end: end.0,
                    }),
                    (None, _) => Resolved::MissingEntity("start_not_found"),
                    (Some(_), None) => Resolved::MissingEntity("end_not_found"),
                }
            }
            _ => {
                return Err("give start and end, or start_entity and end_entity".to_string());
            }
        },
        QueryInput::Intersect { nodes, entities } => match (nodes, entities) {
            (Some(nodes), None) => Resolved::Query(QueryRequest::Intersect { nodes }),
            (None, Some(entities)) => {
                // Bound the list before resolving it: one lookup per entity.
                if entities.len() < MIN_INTERSECT_NODES || entities.len() > MAX_INTERSECT_NODES {
                    return Err(format!(
                        "intersect takes {MIN_INTERSECT_NODES} to {MAX_INTERSECT_NODES} entities"
                    ));
                }
                let nodes: Option<Vec<u64>> = entities
                    .iter()
                    .map(|e| session.lookup_entity(EntityId(*e)).map(|n| n.0))
                    .collect();
                match nodes {
                    Some(nodes) => Resolved::Query(QueryRequest::Intersect { nodes }),
                    None => Resolved::MissingEntity(ENTITY_NOT_FOUND),
                }
            }
            _ => return Err("give exactly one of nodes and entities".to_string()),
        },
        QueryInput::Related {
            node_id,
            entity_id,
            depth,
        } => match named_node(session, node_id, entity_id)? {
            Some(node_id) => Resolved::Query(QueryRequest::Related { node_id, depth }),
            None => Resolved::MissingEntity(ENTITY_NOT_FOUND),
        },
        QueryInput::Properties { node_id, entity_id } => {
            match named_node(session, node_id, entity_id)? {
                Some(node_id) => Resolved::Query(QueryRequest::Properties { node_id }),
                None => Resolved::MissingEntity(ENTITY_NOT_FOUND),
            }
        }
    };
    Ok(resolved)
}

/// The entity a node in a result stands for.
///
/// Every node is created for an entity, so a node in a result without one is
/// a storage inconsistency: it fails the query rather than drop the field.
fn entity_of(session: &Session, node: u64) -> Result<u64, KremisError> {
    session
        .entity_of(NodeId(node))?
        .map(|e| e.0)
        .ok_or(KremisError::NodeNotFound(NodeId(node)))
}

/// Add the entity of every node in the response, next to its node ID.
fn attach_entities(
    session: &Session,
    mut response: QueryResponse,
) -> Result<QueryResponse, KremisError> {
    response.path_entities = response
        .path
        .iter()
        .map(|n| entity_of(session, *n))
        .collect::<Result<_, _>>()?;
    for edge in &mut response.edges {
        edge.from_entity = Some(entity_of(session, edge.from)?);
        edge.to_entity = Some(entity_of(session, edge.to)?);
    }
    Ok(response)
}

/// Validate that depth is within bounds to prevent DoS.
fn validate_depth(depth: usize) -> Result<(), KremisError> {
    if depth > MAX_TRAVERSAL_DEPTH {
        return Err(KremisError::InvalidSignal);
    }
    Ok(())
}

/// Apply top-K filtering to an artifact: keep only the K highest-weight edges.
///
/// Ordering is deterministic: weight descending, then `from` ascending, then `to` ascending.
/// The path is rebuilt to include only nodes that appear in the top-K edges, plus the
/// original start node (first element of the original path) if it was present.
fn apply_top_k(mut artifact: Artifact, top_k: Option<usize>) -> Artifact {
    let k = match top_k {
        None | Some(0) => return artifact,
        Some(k) => k,
    };
    let mut edges = match artifact.subgraph.take() {
        None => return artifact,
        Some(e) => e,
    };
    edges.sort_by(|a, b| {
        b.2.value()
            .cmp(&a.2.value())
            .then_with(|| a.0.cmp(&b.0))
            .then_with(|| a.1.cmp(&b.1))
    });
    edges.truncate(k);
    let in_edges: BTreeSet<NodeId> = edges.iter().flat_map(|(f, t, _)| [*f, *t]).collect();
    let start = artifact.path.first().copied();
    let path: Vec<NodeId> = artifact
        .path
        .into_iter()
        .filter(|n| in_edges.contains(n) || Some(*n) == start)
        .collect();
    Artifact {
        path,
        subgraph: Some(edges),
    }
}

/// Classify grounding based on query type and whether data was found.
fn classify_grounding(request: &QueryRequest, found: bool) -> &'static str {
    if !found {
        return "unknown";
    }
    match request {
        QueryRequest::Lookup { .. } | QueryRequest::Properties { .. } => "fact",
        _ => "inference",
    }
}

/// Execute a query using Session methods (works with both InMemory and Persistent backends).
fn execute_query_session(
    session: &Session,
    request: &QueryRequest,
) -> Result<QueryResponse, KremisError> {
    let mut response = execute_query_inner(session, request)?;
    response.grounding = classify_grounding(request, response.found).to_string();
    Ok(response)
}

fn execute_query_inner(
    session: &Session,
    request: &QueryRequest,
) -> Result<QueryResponse, KremisError> {
    match request {
        QueryRequest::Lookup { entity_id } => match session.lookup_entity(EntityId(*entity_id)) {
            Some(node_id) => Ok(QueryResponse::with_path(vec![node_id])),
            None => Ok(QueryResponse::not_found().with_diagnostic("entity_not_found")),
        },

        QueryRequest::Traverse { node_id, depth } => {
            // Validate depth to prevent DoS
            validate_depth(*depth)?;
            match session.traverse(NodeId(*node_id), *depth)? {
                Some(artifact) => Ok(QueryResponse::with_artifact(&artifact)),
                None => Ok(QueryResponse::not_found().with_diagnostic("node_not_found")),
            }
        }

        QueryRequest::TraverseFiltered {
            node_id,
            depth,
            min_weight,
            top_k,
        } => {
            // Validate depth to prevent DoS
            validate_depth(*depth)?;
            match session.traverse_filtered(
                NodeId(*node_id),
                *depth,
                EdgeWeight::new(*min_weight),
            )? {
                Some(artifact) => {
                    let artifact = apply_top_k(artifact, *top_k);
                    Ok(QueryResponse::with_artifact(&artifact))
                }
                None => Ok(QueryResponse::not_found().with_diagnostic("node_not_found")),
            }
        }

        QueryRequest::StrongestPath { start, end } => {
            match session.strongest_path(NodeId(*start), NodeId(*end))? {
                Some(path) => Ok(QueryResponse::with_path(path)),
                None => {
                    let reason = if session.traverse(NodeId(*start), 0)?.is_none() {
                        "start_not_found"
                    } else if session.traverse(NodeId(*end), 0)?.is_none() {
                        "end_not_found"
                    } else {
                        "no_path"
                    };
                    Ok(QueryResponse::not_found().with_diagnostic(reason))
                }
            }
        }

        QueryRequest::Intersect { nodes } => {
            // Validate node count bounds
            if nodes.len() < MIN_INTERSECT_NODES || nodes.len() > MAX_INTERSECT_NODES {
                return Err(KremisError::InvalidSignal);
            }
            let node_ids: Vec<NodeId> = nodes.iter().map(|n| NodeId(*n)).collect();
            let result = session.intersect(&node_ids)?;
            let is_empty = result.is_empty();
            let mut response = QueryResponse::with_path(result);
            if is_empty {
                response = response.with_diagnostic("no_common_neighbors");
            }
            Ok(response)
        }

        QueryRequest::Related { node_id, depth } => {
            // Validate depth to prevent DoS
            validate_depth(*depth)?;
            // For Related queries, use compose which handles both backends
            match session.compose(NodeId(*node_id), *depth)? {
                Some(artifact) => Ok(QueryResponse::with_artifact(&artifact)),
                None => Ok(QueryResponse::not_found().with_diagnostic("node_not_found")),
            }
        }

        QueryRequest::Properties { node_id } => match session.get_properties(NodeId(*node_id)) {
            Ok(props) => {
                let properties: Vec<PropertyJson> = props
                    .into_iter()
                    .map(|(attr, val)| PropertyJson {
                        attribute: attr.as_str().to_string(),
                        value: val.as_str().to_string(),
                    })
                    .collect();
                Ok(QueryResponse::with_properties(properties))
            }
            Err(KremisError::NodeNotFound(_)) => {
                Ok(QueryResponse::not_found().with_diagnostic("node_not_found"))
            }
            Err(e) => Err(e),
        },
    }
}

// =============================================================================
// HASH HANDLER
// =============================================================================

/// Compute BLAKE3 cryptographic hash of graph canonical export.
pub async fn hash_handler(State(state): State<AppState>) -> impl IntoResponse {
    let session = state.session.read().await;
    let graph = match session.export_graph_snapshot() {
        Ok(g) => g,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(
                    serde_json::json!({"success": false, "error": format!("Snapshot failed: {}", e)}),
                ),
            );
        }
    };
    let hash = match canonical_crypto_hash(&graph) {
        Ok(h) => h,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"success": false, "error": format!("Hash failed: {}", e)})),
            );
        }
    };
    let checksum = canonical_checksum(&graph);
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "success": true,
            "hash": hash,
            "algorithm": "blake3",
            "checksum": checksum
        })),
    )
}

// =============================================================================
// METRICS HANDLER
// =============================================================================

/// Prometheus-compatible metrics endpoint.
pub async fn metrics_handler(State(state): State<AppState>) -> impl IntoResponse {
    let session = state.session.read().await;
    let metrics = GraphMetrics::from_session(&session);
    let assessor = StageAssessor::new();
    let progress = assessor.progress_to_next_session(&session);
    let stage_num = match progress.current {
        Stage::S0 => 0u8,
        Stage::S1 => 1u8,
        Stage::S2 => 2u8,
        Stage::S3 => 3u8,
    };
    let body = format!(
        "# HELP kremis_node_count Total number of nodes in the graph\n\
         # TYPE kremis_node_count gauge\n\
         kremis_node_count {}\n\
         # HELP kremis_edge_count Total number of edges in the graph\n\
         # TYPE kremis_edge_count gauge\n\
         kremis_edge_count {}\n\
         # HELP kremis_stable_edges Edges with weight >= stable threshold\n\
         # TYPE kremis_stable_edges gauge\n\
         kremis_stable_edges {}\n\
         # HELP kremis_density_millionths Graph density (edges*1M/nodes)\n\
         # TYPE kremis_density_millionths gauge\n\
         kremis_density_millionths {}\n\
         # HELP kremis_stage Current developmental stage (0=S0 1=S1 2=S2 3=S3)\n\
         # TYPE kremis_stage gauge\n\
         kremis_stage {}\n\
         # HELP kremis_stage_progress_percent Progress toward next stage\n\
         # TYPE kremis_stage_progress_percent gauge\n\
         kremis_stage_progress_percent {}\n",
        metrics.node_count,
        metrics.edge_count,
        metrics.stable_edge_count,
        metrics.density_millionths,
        stage_num,
        progress.percent,
    );
    (
        StatusCode::OK,
        [(
            axum::http::header::CONTENT_TYPE,
            "text/plain; version=0.0.4",
        )],
        body,
    )
}

// =============================================================================
// EXPORT HANDLER
// =============================================================================

/// Export graph in canonical format.
///
/// # M3 Fix
///
/// This handler now supports both in-memory and persistent backends
/// by using `export_graph_snapshot()` which builds a graph snapshot
/// from any backend type.
pub async fn export_handler(State(state): State<AppState>) -> impl IntoResponse {
    let session = state.session.read().await;

    // M3 FIX: Use export_graph_snapshot() which works with both backends
    let graph = match session.export_graph_snapshot() {
        Ok(g) => g,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ExportResponse::error(format!(
                    "Failed to build graph snapshot: {}",
                    e
                ))),
            );
        }
    };

    match export_canonical(&graph) {
        Ok(data) => {
            let checksum = canonical_checksum(&graph);
            (
                StatusCode::OK,
                Json(ExportResponse::success(data, checksum)),
            )
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ExportResponse::error(format!("Export failed: {}", e))),
        ),
    }
}

// =============================================================================
// CERTIFY HANDLER
// =============================================================================

/// Deterministic canonical descriptor for a query, embedded in the certificate.
fn query_descriptor(request: &QueryRequest) -> String {
    match request {
        QueryRequest::Lookup { entity_id } => format!("lookup:{entity_id}"),
        QueryRequest::Traverse { node_id, depth } => format!("traverse:{node_id}:{depth}"),
        QueryRequest::TraverseFiltered {
            node_id,
            depth,
            min_weight,
            top_k,
        } => format!(
            "traverse_filtered:{node_id}:{depth}:{min_weight}:{}",
            top_k.unwrap_or(0)
        ),
        QueryRequest::StrongestPath { start, end } => format!("strongest_path:{start}:{end}"),
        QueryRequest::Intersect { nodes } => {
            let joined = nodes
                .iter()
                .map(u64::to_string)
                .collect::<Vec<_>>()
                .join(",");
            format!("intersect:{joined}")
        }
        QueryRequest::Related { node_id, depth } => format!("related:{node_id}:{depth}"),
        QueryRequest::Properties { node_id } => format!("properties:{node_id}"),
    }
}

/// Execute a query and return a Verifiable Query Certificate.
///
/// Reuses the same query path as `/query`, then serializes the result into a
/// deterministic, independently re-verifiable certificate. An empty result
/// with `grounding = unknown` yields a proof of absence.
///
/// `Properties` queries are rejected: the `KVQC` format carries only canonical
/// node/edge evidence, with no field for property values, so a `Properties`
/// certificate could only assert a verdict it cannot let a verifier re-derive.
///
/// A query by entity is certified as the equivalent query by node, so the two
/// give byte-identical certificates. A query that names an entity the graph
/// does not contain has no node to describe and gets no certificate (404): the
/// certificate of a `lookup` of that entity is the proof of its absence.
pub async fn certify_handler(
    State(state): State<AppState>,
    Json(input): Json<QueryInput>,
) -> impl IntoResponse {
    // The certificate format has no property-evidence field, so a Properties
    // result cannot be honestly certified. Reject it rather than emit a hollow
    // "fact" with empty evidence. See docs/concepts/certificate-spec.mdx.
    if matches!(input, QueryInput::Properties { .. }) {
        return (
            StatusCode::BAD_REQUEST,
            Json(CertifyResponse::error(
                "Properties queries are not certifiable: the certificate format carries no property evidence",
            )),
        );
    }

    let session = state.session.read().await;

    let request = match resolve_query(&session, input) {
        Ok(Resolved::Query(request)) => request,
        Ok(Resolved::MissingEntity(reason)) => {
            return (
                StatusCode::NOT_FOUND,
                Json(CertifyResponse::error(format!(
                    "The query names an entity the graph does not contain ({reason}): certify a lookup of that entity to prove its absence"
                ))),
            );
        }
        Err(msg) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(CertifyResponse::error(format!("Invalid query: {msg}"))),
            );
        }
    };

    let response = match execute_query_session(&session, &request) {
        Ok(r) => r,
        Err(e) => {
            let status = match &e {
                KremisError::InvalidSignal => StatusCode::BAD_REQUEST,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            };
            return (
                status,
                Json(CertifyResponse::error(format!("Query failed: {}", e))),
            );
        }
    };

    let graph = match session.export_graph_snapshot() {
        Ok(g) => g,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(CertifyResponse::error(format!("Snapshot failed: {}", e))),
            );
        }
    };

    let sh = match state_hash(&graph) {
        Ok(h) => h,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(CertifyResponse::error(format!("Hash failed: {}", e))),
            );
        }
    };

    let path: Vec<NodeId> = response.path.iter().map(|n| NodeId(*n)).collect();
    let subgraph: Vec<(NodeId, NodeId, EdgeWeight)> = response
        .edges
        .iter()
        .map(|e| (NodeId(e.from), NodeId(e.to), EdgeWeight::new(e.weight)))
        .collect();
    let artifact = if subgraph.is_empty() {
        Artifact::with_path(path)
    } else {
        Artifact::with_subgraph(path, subgraph)
    };

    let cert = QueryCertificate::new(
        sh,
        query_descriptor(&request),
        response.grounding.clone(),
        &graph,
        &artifact,
    );

    let bytes = match cert.to_canonical_bytes() {
        Ok(b) => b,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(CertifyResponse::error(format!("Encode failed: {}", e))),
            );
        }
    };

    let certificate = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &bytes);
    let state_hex: String = sh.iter().map(|b| format!("{b:02x}")).collect();

    (
        StatusCode::OK,
        Json(CertifyResponse {
            success: true,
            found: response.found,
            proof_of_absence: cert.is_proof_of_absence(),
            grounding: response.grounding,
            state_hash: Some(state_hex),
            certificate: Some(certificate),
            error: None,
        }),
    )
}
