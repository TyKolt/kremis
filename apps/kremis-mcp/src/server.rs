//! # Kremis MCP Server
//!
//! Implements `ServerHandler` with the MCP tools, each of which proxies to a
//! Kremis HTTP API endpoint.

use crate::client::KremisClient;
use rmcp::{
    ErrorData as McpError, ServerHandler,
    handler::server::{tool::ToolRouter, wrapper::Parameters},
    model::{CallToolResult, ContentBlock as Content, ServerCapabilities, ServerConfig},
    schemars, tool, tool_handler, tool_router,
};
use serde::Deserialize;

// =============================================================================
// MCP SERVER
// =============================================================================

/// MCP server that bridges to a Kremis HTTP API.
#[derive(Clone)]
pub struct KremisMcp {
    client: KremisClient,
    #[allow(dead_code)]
    tool_router: ToolRouter<Self>,
}

// =============================================================================
// TOOL PARAMETER STRUCTS
// =============================================================================

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct IngestParams {
    /// The entity ID (numeric identifier).
    #[schemars(description = "The entity ID (numeric identifier)")]
    pub entity_id: u64,
    /// The attribute name (e.g. "name", "type").
    #[schemars(description = "The attribute name (e.g. 'name', 'type')")]
    pub attribute: String,
    /// The value for this attribute.
    #[schemars(description = "The value for this attribute")]
    pub value: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct IngestSequenceParams {
    /// The signals, in order.
    #[schemars(
        description = "The signals, in order. Each signal's entity gets an edge to the next signal's entity"
    )]
    pub signals: Vec<IngestParams>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct LookupParams {
    /// The entity ID to look up.
    #[schemars(description = "The entity ID to look up")]
    pub entity_id: u64,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct TraverseParams {
    /// The entity ID to start from.
    #[schemars(description = "The entity ID to start from")]
    pub entity_id: u64,
    /// Traversal depth (default: 2, max: 100).
    #[schemars(description = "Traversal depth (default: 2, max: 100)")]
    pub depth: Option<u64>,
    /// Return only the K highest-weight edges (optional).
    #[schemars(description = "Return only the K highest-weight edges (optional)")]
    pub top_k: Option<u64>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct PathParams {
    /// The entity ID the path starts from.
    #[schemars(description = "The entity ID the path starts from")]
    pub start_entity: u64,
    /// The entity ID the path ends at.
    #[schemars(description = "The entity ID the path ends at")]
    pub end_entity: u64,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct IntersectParams {
    /// The entity IDs to find common connections between.
    #[schemars(description = "The entity IDs to find common connections between")]
    pub entities: Vec<u64>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct PropertiesParams {
    /// The entity ID to get properties for.
    #[schemars(description = "The entity ID to get properties for")]
    pub entity_id: u64,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct CertifyParams {
    /// The entity ID to certify (proves a fact, or proves absence).
    #[schemars(description = "The entity ID to certify (proves a fact, or proves absence)")]
    pub entity_id: u64,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RetractParams {
    /// Source entity ID (the edge origin).
    #[schemars(description = "Source entity ID (the edge origin)")]
    pub from_entity: u64,
    /// Target entity ID (the edge destination).
    #[schemars(description = "Target entity ID (the edge destination)")]
    pub to_entity: u64,
}

// =============================================================================
// TOOL IMPLEMENTATIONS
// =============================================================================

#[tool_router]
impl KremisMcp {
    pub fn new(client: KremisClient) -> Self {
        Self {
            client,
            tool_router: Self::tool_router(),
        }
    }

    #[tool(
        description = "Record one attribute value of an entity. Creates no edge between entities: to relate entities, use kremis_ingest_sequence"
    )]
    async fn kremis_ingest(
        &self,
        params: Parameters<IngestParams>,
    ) -> Result<CallToolResult, McpError> {
        let IngestParams {
            entity_id,
            attribute,
            value,
        } = params.0;
        let result = self.client.ingest(entity_id, &attribute, &value).await;
        match result {
            Ok(resp) => {
                let text = if resp.get("node_id").and_then(|v| v.as_u64()).is_some() {
                    format!("Ingested successfully. Entity ID: {entity_id}")
                } else if let Some(err) = resp.get("error").and_then(|v| v.as_str()) {
                    format!("Ingest failed: {err}")
                } else {
                    format!("Ingest response: {resp}")
                };
                Ok(CallToolResult::success(vec![Content::text(text)]))
            }
            Err(e) => Err(mcp_err(e)),
        }
    }

    #[tool(
        description = "Ingest signals in order and add an edge from each signal's entity to the next signal's entity: this is how entities are related. [A, B] records the edge A -> B; sending it again raises the edge weight. Two adjacent signals for the same entity add an edge from it to itself"
    )]
    async fn kremis_ingest_sequence(
        &self,
        params: Parameters<IngestSequenceParams>,
    ) -> Result<CallToolResult, McpError> {
        let signals: Vec<(u64, &str, &str)> = params
            .0
            .signals
            .iter()
            .map(|s| (s.entity_id, s.attribute.as_str(), s.value.as_str()))
            .collect();
        let entities: Vec<u64> = signals.iter().map(|(entity, _, _)| *entity).collect();
        match self.client.ingest_sequence(&signals).await {
            Ok(resp) => Ok(CallToolResult::success(vec![Content::text(
                format_batch_ingest_response(&resp, &entities),
            )])),
            Err(e) => Err(mcp_err(e)),
        }
    }

    #[tool(description = "Look up an entity in the graph by its entity ID")]
    async fn kremis_lookup(
        &self,
        params: Parameters<LookupParams>,
    ) -> Result<CallToolResult, McpError> {
        let query = serde_json::json!({
            "type": "lookup",
            "entity_id": params.0.entity_id,
        });
        match self.client.query(query).await {
            Ok(resp) => Ok(CallToolResult::success(vec![Content::text(
                format_query_response(&resp),
            )])),
            Err(e) => Err(mcp_err(e)),
        }
    }

    #[tool(description = "Traverse the graph from an entity to discover connected entities")]
    async fn kremis_traverse(
        &self,
        params: Parameters<TraverseParams>,
    ) -> Result<CallToolResult, McpError> {
        let depth = params.0.depth.unwrap_or(2);
        let query = serde_json::json!({
            "type": "traverse_filtered",
            "entity_id": params.0.entity_id,
            "depth": depth,
            "min_weight": 0,
            "top_k": params.0.top_k,
        });
        match self.client.query(query).await {
            Ok(resp) => Ok(CallToolResult::success(vec![Content::text(
                format_query_response(&resp),
            )])),
            Err(e) => Err(mcp_err(e)),
        }
    }

    #[tool(description = "Find the strongest weighted path between two entities")]
    async fn kremis_path(
        &self,
        params: Parameters<PathParams>,
    ) -> Result<CallToolResult, McpError> {
        let query = serde_json::json!({
            "type": "strongest_path",
            "start_entity": params.0.start_entity,
            "end_entity": params.0.end_entity,
        });
        match self.client.query(query).await {
            Ok(resp) => Ok(CallToolResult::success(vec![Content::text(
                format_query_response(&resp),
            )])),
            Err(e) => Err(mcp_err(e)),
        }
    }

    #[tool(description = "Find common connections between multiple entities")]
    async fn kremis_intersect(
        &self,
        params: Parameters<IntersectParams>,
    ) -> Result<CallToolResult, McpError> {
        let query = serde_json::json!({
            "type": "intersect",
            "entities": params.0.entities,
        });
        match self.client.query(query).await {
            Ok(resp) => Ok(CallToolResult::success(vec![Content::text(
                format_query_response(&resp),
            )])),
            Err(e) => Err(mcp_err(e)),
        }
    }

    #[tool(description = "Get current graph statistics (node count, edge count, density)")]
    async fn kremis_status(&self) -> Result<CallToolResult, McpError> {
        match self.client.status().await {
            Ok(resp) => {
                let node_count = resp.get("node_count").and_then(|v| v.as_u64()).unwrap_or(0);
                let edge_count = resp.get("edge_count").and_then(|v| v.as_u64()).unwrap_or(0);
                let stable = resp
                    .get("stable_edges")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0);
                let density = resp
                    .get("density_millionths")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0);
                let text = format!(
                    "Graph Status:\n  Nodes: {node_count}\n  Edges: {edge_count}\n  Stable edges: {stable}\n  Density: {density} millionths"
                );
                Ok(CallToolResult::success(vec![Content::text(text)]))
            }
            Err(e) => Err(mcp_err(e)),
        }
    }

    #[tool(description = "Get all properties (attributes and values) of an entity")]
    async fn kremis_properties(
        &self,
        params: Parameters<PropertiesParams>,
    ) -> Result<CallToolResult, McpError> {
        let query = serde_json::json!({
            "type": "properties",
            "entity_id": params.0.entity_id,
        });
        match self.client.query(query).await {
            Ok(resp) => Ok(CallToolResult::success(vec![Content::text(
                format_query_response(&resp),
            )])),
            Err(e) => Err(mcp_err(e)),
        }
    }

    #[tool(
        description = "Decrement the weight of an edge between two entities (edge invalidation / signal retraction)"
    )]
    async fn kremis_retract(
        &self,
        params: Parameters<RetractParams>,
    ) -> Result<CallToolResult, McpError> {
        let RetractParams {
            from_entity,
            to_entity,
        } = params.0;
        match self.client.retract(from_entity, to_entity).await {
            Ok(resp) => Ok(CallToolResult::success(vec![Content::text(
                format_retract_response(&resp),
            )])),
            Err(e) => Err(mcp_err(e)),
        }
    }

    #[tool(description = "Get the canonical BLAKE3 hash of the current graph state")]
    async fn kremis_hash(&self) -> Result<CallToolResult, McpError> {
        match self.client.hash().await {
            Ok(resp) => {
                let text = if let Some(hash) = resp.get("hash").and_then(|v| v.as_str()) {
                    format!("Graph hash (BLAKE3): {hash}")
                } else {
                    format!("Hash response: {resp}")
                };
                Ok(CallToolResult::success(vec![Content::text(text)]))
            }
            Err(e) => Err(mcp_err(e)),
        }
    }

    #[tool(
        description = "Produce a Verifiable Query Certificate for an entity lookup: a reproducible proof of a fact, or a proof of absence when the entity is not in the graph"
    )]
    async fn kremis_certify(
        &self,
        params: Parameters<CertifyParams>,
    ) -> Result<CallToolResult, McpError> {
        let query = serde_json::json!({
            "type": "lookup",
            "entity_id": params.0.entity_id,
        });
        match self.client.certify(query).await {
            Ok(resp) => Ok(CallToolResult::success(vec![Content::text(
                format_certify_response(&resp),
            )])),
            Err(e) => Err(mcp_err(e)),
        }
    }
}

// =============================================================================
// SERVER HANDLER
// =============================================================================

#[tool_handler]
impl ServerHandler for KremisMcp {
    fn get_info(&self) -> ServerConfig {
        let mut info = ServerConfig::default();
        info.instructions = Some(
            "Kremis knowledge graph server. kremis_ingest records an attribute \
             of an entity; kremis_ingest_sequence also adds an edge from each \
             entity to the next, which is how relations are recorded. Use the \
             other tools to traverse the graph, find paths and common \
             connections, inspect properties, retract edges, verify graph \
             integrity via BLAKE3 hash, and produce Verifiable Query \
             Certificates (reproducible proofs, including proof of absence). \
             Every tool takes and reports entity IDs."
                .into(),
        );
        info.capabilities = ServerCapabilities::builder().enable_tools().build();
        info
    }
}

/// Map any displayable error into an MCP internal error.
fn mcp_err(e: impl std::fmt::Display) -> McpError {
    McpError::internal_error(format!("{e}"), None)
}

// =============================================================================
// RESPONSE FORMATTING
// =============================================================================

/// Format a batch ingest response JSON into human-readable text.
///
/// The HTTP `POST /signals` endpoint returns `{ success, ingested, node_ids, error }`.
/// The bridge reports the entities it sent, in order: node IDs never reach the
/// agent, and a success with one node ID per signal is the proof each landed.
fn format_batch_ingest_response(resp: &serde_json::Value, entities: &[u64]) -> String {
    let success = resp.get("success").and_then(serde_json::Value::as_bool);
    let ingested = resp.get("ingested").and_then(serde_json::Value::as_u64);
    let node_ids: Option<Vec<u64>> = resp
        .get("node_ids")
        .and_then(serde_json::Value::as_array)
        .and_then(|ids| ids.iter().map(serde_json::Value::as_u64).collect());
    match (success, ingested, node_ids) {
        (Some(true), Some(count), Some(ids)) if ids.len() == entities.len() => {
            let ids: Vec<String> = entities.iter().map(u64::to_string).collect();
            format!(
                "Ingested {count} signals. Entity IDs, in order: [{}]",
                ids.join(", ")
            )
        }
        _ => match resp.get("error").and_then(serde_json::Value::as_str) {
            Some(err) => format!("Ingest failed: {err}"),
            None => format!("Ingest response: {resp}"),
        },
    }
}

/// The HTTP `POST /signal/retract` endpoint returns `{ success, new_weight, error }`.
fn format_retract_response(resp: &serde_json::Value) -> String {
    if resp
        .get("success")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        let new_weight = resp.get("new_weight").and_then(|v| v.as_i64()).unwrap_or(0);
        format!("Edge decremented. New weight: {new_weight}")
    } else if let Some(err) = resp.get("error").and_then(|v| v.as_str()) {
        format!("Retract failed: {err}")
    } else {
        format!("Retract response: {resp}")
    }
}

/// The entity IDs a query response gives for its nodes.
struct ResponseEntities {
    /// `path_entities`: the entity of each node in `path`, in order.
    path: Vec<u64>,
    /// `from_entity` and `to_entity` of each edge, in order.
    edges: Vec<(u64, u64)>,
}

/// Read the entity IDs of a query response. `None` when the server sent any
/// node without its entity — a server older than this bridge.
fn response_entities(resp: &serde_json::Value) -> Option<ResponseEntities> {
    let path_len = resp
        .get("path")
        .and_then(|v| v.as_array())
        .map_or(0, Vec::len);
    let path: Vec<u64> = match resp.get("path_entities").and_then(|v| v.as_array()) {
        Some(ids) => ids
            .iter()
            .map(serde_json::Value::as_u64)
            .collect::<Option<_>>()?,
        None => Vec::new(),
    };
    if path.len() != path_len {
        return None;
    }
    let edges = match resp.get("edges").and_then(|v| v.as_array()) {
        Some(edges) => edges
            .iter()
            .map(|e| {
                let from = e.get("from_entity").and_then(|v| v.as_u64())?;
                let to = e.get("to_entity").and_then(|v| v.as_u64())?;
                Some((from, to))
            })
            .collect::<Option<_>>()?,
        None => Vec::new(),
    };
    Some(ResponseEntities { path, edges })
}

/// Format a query response JSON into human-readable text, in entity IDs.
fn format_query_response(resp: &serde_json::Value) -> String {
    let success = resp
        .get("success")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    if !success && let Some(err) = resp.get("error").and_then(|v| v.as_str()) {
        return format!("Query error: {err}");
    }
    let found = resp.get("found").and_then(|v| v.as_bool()).unwrap_or(false);
    if !found {
        let grounding = resp
            .get("grounding")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown");
        let base = format!("Not found.\nGrounding: {grounding}");
        return if let Some(diag) = resp.get("diagnostic").and_then(|v| v.as_str()) {
            format!("{base}\nReason: {diag}")
        } else {
            base
        };
    }

    // Node IDs never reach the agent: without the entities, report that
    // instead of a result in the wrong ID space.
    let Some(entities) = response_entities(resp) else {
        return format!(
            "The Kremis server answered without entity IDs, so the result cannot be reported. Run kremis {} or later.",
            env!("CARGO_PKG_VERSION")
        );
    };

    let mut parts = Vec::new();

    // Path
    if !entities.path.is_empty() {
        let ids: Vec<String> = entities.path.iter().map(u64::to_string).collect();
        parts.push(format!("Path: [{}]", ids.join(" -> ")));
    }

    // Edges
    if let Some(edges) = resp.get("edges").and_then(|v| v.as_array())
        && !edges.is_empty()
    {
        parts.push(format!("Edges ({}):", edges.len()));
        for (edge, (from, to)) in edges.iter().zip(&entities.edges) {
            let weight = edge.get("weight").and_then(|v| v.as_i64()).unwrap_or(0);
            parts.push(format!("  {from} --({weight})--> {to}"));
        }
    }

    // Properties
    if let Some(props) = resp.get("properties").and_then(|v| v.as_array())
        && !props.is_empty()
    {
        parts.push(format!("Properties ({}):", props.len()));
        for prop in props {
            let attr = prop
                .get("attribute")
                .and_then(|v| v.as_str())
                .unwrap_or("?");
            let val = prop.get("value").and_then(|v| v.as_str()).unwrap_or("?");
            parts.push(format!("  {attr}: {val}"));
        }
    }

    if let Some(grounding) = resp.get("grounding").and_then(|v| v.as_str()) {
        parts.push(format!("Grounding: {grounding}"));
    }

    if parts.is_empty() {
        "Found (no details).".to_string()
    } else {
        parts.join("\n")
    }
}

/// Format a certify response JSON into human-readable text.
///
/// The HTTP `POST /certify` endpoint returns
/// `{ success, found, grounding, proof_of_absence, state_hash, certificate, error }`.
fn format_certify_response(resp: &serde_json::Value) -> String {
    let success = resp
        .get("success")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if !success && let Some(err) = resp.get("error").and_then(|v| v.as_str()) {
        return format!("Certify error: {err}");
    }

    let grounding = resp
        .get("grounding")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown");
    let proof_of_absence = resp
        .get("proof_of_absence")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let state_hash = resp
        .get("state_hash")
        .and_then(|v| v.as_str())
        .unwrap_or("?");
    let cert_len = resp
        .get("certificate")
        .and_then(|v| v.as_str())
        .map_or(0, str::len);

    let verdict = if proof_of_absence {
        "Proof of absence (entity not in graph)".to_string()
    } else {
        format!("Grounding: {grounding}")
    };

    format!(
        "{verdict}\nState hash: {state_hash}\nCertificate: {cert_len} base64 chars (re-verifiable offline)"
    )
}

// =============================================================================
// TESTS
// =============================================================================

#[cfg(test)]
mod tests {
    use super::{
        format_batch_ingest_response, format_certify_response, format_query_response,
        format_retract_response,
    };
    use serde_json::json;

    // --- format_batch_ingest_response ---

    #[test]
    fn batch_ingest_success_lists_entity_ids_in_order() {
        // Entities 1, 1, 2 became nodes 0, 0, 1: the agent sees the entities.
        let resp = json!({"success": true, "ingested": 3, "node_ids": [0, 0, 1], "error": null});
        assert_eq!(
            format_batch_ingest_response(&resp, &[1, 1, 2]),
            "Ingested 3 signals. Entity IDs, in order: [1, 1, 2]"
        );
    }

    #[test]
    fn batch_ingest_empty_sequence() {
        let resp = json!({"success": true, "ingested": 0, "node_ids": [], "error": null});
        assert_eq!(
            format_batch_ingest_response(&resp, &[]),
            "Ingested 0 signals. Entity IDs, in order: []"
        );
    }

    #[test]
    fn batch_ingest_error_shows_message() {
        let resp =
            json!({"success": false, "ingested": 0, "node_ids": [], "error": "Invalid signal: x"});
        assert_eq!(
            format_batch_ingest_response(&resp, &[1]),
            "Ingest failed: Invalid signal: x"
        );
    }

    #[test]
    fn batch_ingest_unknown_response_fallback() {
        // A success without node IDs is not reported as a success.
        let resp = json!({"success": true, "ingested": 2});
        assert!(format_batch_ingest_response(&resp, &[1, 2]).starts_with("Ingest response: "));
    }

    #[test]
    fn batch_ingest_short_of_one_node_per_signal_is_not_a_success() {
        let resp = json!({"success": true, "ingested": 1, "node_ids": [0], "error": null});
        assert!(format_batch_ingest_response(&resp, &[1, 2]).starts_with("Ingest response: "));
    }

    // --- format_retract_response ---

    #[test]
    fn retract_success_shows_new_weight() {
        let resp = json!({ "success": true, "new_weight": 3, "error": null });
        assert_eq!(
            format_retract_response(&resp),
            "Edge decremented. New weight: 3"
        );
    }

    #[test]
    fn retract_success_zero_weight() {
        let resp = json!({ "success": true, "new_weight": 0, "error": null });
        assert_eq!(
            format_retract_response(&resp),
            "Edge decremented. New weight: 0"
        );
    }

    #[test]
    fn retract_error_shows_message() {
        let resp = json!({ "success": false, "new_weight": null, "error": "edge not found" });
        assert_eq!(
            format_retract_response(&resp),
            "Retract failed: edge not found"
        );
    }

    #[test]
    fn retract_unknown_response_fallback() {
        let resp = json!({ "unexpected": "field" });
        let text = format_retract_response(&resp);
        assert!(text.starts_with("Retract response:"));
    }

    // --- format_query_response ---

    #[test]
    fn query_not_found_shows_grounding() {
        let resp = json!({ "found": false, "grounding": "inferred" });
        let text = format_query_response(&resp);
        assert!(text.contains("Not found"));
        assert!(text.contains("inferred"));
    }

    #[test]
    fn query_not_found_with_diagnostic() {
        let resp =
            json!({ "found": false, "grounding": "unknown", "diagnostic": "no such entity" });
        let text = format_query_response(&resp);
        assert!(text.contains("no such entity"));
    }

    // --- format_certify_response ---

    #[test]
    fn certify_proof_of_absence() {
        let resp = json!({
            "success": true, "found": false, "grounding": "unknown",
            "proof_of_absence": true, "state_hash": "abcd", "certificate": "S1ZRQw=="
        });
        let text = format_certify_response(&resp);
        assert!(text.contains("Proof of absence"));
        assert!(text.contains("abcd"));
    }

    #[test]
    fn certify_fact() {
        let resp = json!({
            "success": true, "found": true, "grounding": "fact",
            "proof_of_absence": false, "state_hash": "ef01", "certificate": "S1ZRQw=="
        });
        let text = format_certify_response(&resp);
        assert!(text.contains("Grounding: fact"));
    }

    #[test]
    fn certify_error() {
        let resp = json!({ "success": false, "error": "Query failed: bad" });
        assert!(format_certify_response(&resp).starts_with("Certify error:"));
    }

    #[test]
    fn query_found_with_edges_reports_entities() {
        // Nodes 0 -> 1 stand for entities 1 -> 2: only the entities show.
        let resp = json!({
            "found": true,
            "path": [0, 1],
            "path_entities": [1, 2],
            "edges": [{ "from": 0, "to": 1, "weight": 5, "from_entity": 1, "to_entity": 2 }],
            "grounding": "inference"
        });
        let text = format_query_response(&resp);
        assert!(text.contains("Path: [1 -> 2]"), "{text}");
        assert!(text.contains("  1 --(5)--> 2"), "{text}");
        assert!(!text.contains("0"), "a node ID leaked: {text}");
        assert!(text.contains("inference"));
    }

    #[test]
    fn query_without_path_entities_reports_no_node_ids() {
        // A server that predates entity IDs: say so, never show its node IDs.
        let resp = json!({
            "success": true, "found": true, "path": [7], "edges": [], "grounding": "fact"
        });
        let text = format_query_response(&resp);
        assert!(text.contains("without entity IDs"), "{text}");
        assert!(!text.contains("7"), "a node ID leaked: {text}");
    }

    #[test]
    fn query_without_edge_entities_reports_no_node_ids() {
        let resp = json!({
            "success": true, "found": true, "path": [], "path_entities": [],
            "edges": [{ "from": 3, "to": 4, "weight": 2 }], "grounding": "inference"
        });
        assert!(format_query_response(&resp).contains("without entity IDs"));
    }

    #[test]
    fn properties_response_needs_no_entities() {
        let resp = json!({
            "success": true, "found": true, "path": [], "edges": [],
            "properties": [{ "attribute": "name", "value": "Alice" }], "grounding": "fact"
        });
        let text = format_query_response(&resp);
        assert!(text.contains("name: Alice"), "{text}");
    }
}
