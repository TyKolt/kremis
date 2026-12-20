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

/// The queries `kremis_certify` certifies: those the query tools run.
#[derive(Debug, Clone, Copy, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CertifiedQuery {
    /// The query `kremis_lookup` runs.
    Lookup,
    /// The query `kremis_traverse` runs.
    Traverse,
    /// The query `kremis_path` runs.
    Path,
    /// The query `kremis_intersect` runs.
    Intersect,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct CertifyParams {
    /// The query to certify.
    #[schemars(
        description = "The query to certify, run exactly as the tool of the same name runs it: lookup (entity_id), traverse (entity_id, optional depth and top_k), path (start_entity, end_entity), intersect (entities)"
    )]
    pub query: CertifiedQuery,
    /// lookup, traverse: the entity ID.
    #[schemars(description = "lookup, traverse: the entity ID")]
    pub entity_id: Option<u64>,
    /// traverse: depth (default: 2, max: 100).
    #[schemars(description = "traverse: traversal depth (default: 2, max: 100)")]
    pub depth: Option<u64>,
    /// traverse: return only the K highest-weight edges.
    #[schemars(description = "traverse: return only the K highest-weight edges (optional)")]
    pub top_k: Option<u64>,
    /// path: the entity ID the path starts from.
    #[schemars(description = "path: the entity ID the path starts from")]
    pub start_entity: Option<u64>,
    /// path: the entity ID the path ends at.
    #[schemars(description = "path: the entity ID the path ends at")]
    pub end_entity: Option<u64>,
    /// intersect: the entity IDs.
    #[schemars(description = "intersect: the entity IDs to find common connections between")]
    pub entities: Option<Vec<u64>>,
}

impl CertifyParams {
    /// The HTTP query to certify, built as its query tool builds it, and what
    /// a proof of absence of its answer states.
    fn request(&self) -> Result<(serde_json::Value, String), String> {
        match self.query {
            CertifiedQuery::Lookup => {
                let entity = self.entity_id.ok_or("query lookup needs entity_id")?;
                Ok((
                    lookup_query(entity),
                    format!("entity {entity} is not in the graph"),
                ))
            }
            CertifiedQuery::Traverse => {
                let entity = self.entity_id.ok_or("query traverse needs entity_id")?;
                Ok((
                    traverse_query(entity, self.depth, self.top_k),
                    format!("the traversal from entity {entity} found nothing"),
                ))
            }
            CertifiedQuery::Path => match (self.start_entity, self.end_entity) {
                (Some(start), Some(end)) => Ok((
                    path_query(start, end),
                    format!("no path from entity {start} to entity {end}"),
                )),
                _ => Err("query path needs start_entity and end_entity".into()),
            },
            CertifiedQuery::Intersect => {
                let entities = self
                    .entities
                    .as_deref()
                    .ok_or("query intersect needs entities")?;
                Ok((
                    intersect_query(entities),
                    format!("no common connection of entities {entities:?}"),
                ))
            }
        }
    }
}

// =============================================================================
// QUERIES
// =============================================================================
//
// One builder per query, shared by the query tool and by `kremis_certify`:
// a certificate is for the very query the tool ran.

fn lookup_query(entity_id: u64) -> serde_json::Value {
    serde_json::json!({
        "type": "lookup",
        "entity_id": entity_id,
    })
}

fn traverse_query(entity_id: u64, depth: Option<u64>, top_k: Option<u64>) -> serde_json::Value {
    serde_json::json!({
        "type": "traverse_filtered",
        "entity_id": entity_id,
        "depth": depth.unwrap_or(2),
        "min_weight": 0,
        "top_k": top_k,
    })
}

fn path_query(start_entity: u64, end_entity: u64) -> serde_json::Value {
    serde_json::json!({
        "type": "strongest_path",
        "start_entity": start_entity,
        "end_entity": end_entity,
    })
}

fn intersect_query(entities: &[u64]) -> serde_json::Value {
    serde_json::json!({
        "type": "intersect",
        "entities": entities,
    })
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
        let query = lookup_query(params.0.entity_id);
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
        let TraverseParams {
            entity_id,
            depth,
            top_k,
        } = params.0;
        let query = traverse_query(entity_id, depth, top_k);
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
        let query = path_query(params.0.start_entity, params.0.end_entity);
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
        let query = intersect_query(&params.0.entities);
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
        description = "Produce a Verifiable Query Certificate for a lookup, traverse, path or intersect query, run exactly as the tool of the same name runs it. Returns the certificate itself (base64): anyone holding the graph state with the reported hash recomputes the same bytes. A query that finds nothing yields a proof of absence, such as no path between two entities"
    )]
    async fn kremis_certify(
        &self,
        params: Parameters<CertifyParams>,
    ) -> Result<CallToolResult, McpError> {
        let (query, absence) = params
            .0
            .request()
            .map_err(|e| McpError::invalid_params(e, None))?;
        match self.client.certify(query).await {
            Ok(resp) => Ok(CallToolResult::success(vec![Content::text(
                format_certify_response(&resp, &absence),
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
/// `absence` states what a proof of absence proves for the query certified.
fn format_certify_response(resp: &serde_json::Value, absence: &str) -> String {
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
    let verdict = if proof_of_absence {
        format!("Proof of absence: {absence}")
    } else {
        format!("Grounding: {grounding}")
    };

    // The certificate is the proof: an agent that gets only its length has
    // nothing to hand to anyone.
    match resp.get("certificate").and_then(|v| v.as_str()) {
        Some(certificate) => format!(
            "{verdict}\nState hash: {state_hash}\nCertificate (KVQC, base64): {certificate}\nRe-verifiable offline: the graph state with this hash recomputes the same bytes."
        ),
        None => format!("{verdict}\nState hash: {state_hash}\nThe server returned no certificate."),
    }
}

// =============================================================================
// TESTS
// =============================================================================

#[cfg(test)]
mod tests {
    use super::{
        CertifyParams, format_batch_ingest_response, format_certify_response,
        format_query_response, format_retract_response, intersect_query, lookup_query, path_query,
        traverse_query,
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
    fn certify_proof_of_absence_states_what_is_absent() {
        let resp = json!({
            "success": true, "found": false, "grounding": "unknown",
            "proof_of_absence": true, "state_hash": "abcd", "certificate": "S1ZRQw=="
        });
        let text = format_certify_response(&resp, "no path from entity 1 to entity 5");
        assert!(
            text.starts_with("Proof of absence: no path from entity 1 to entity 5\n"),
            "{text}"
        );
        assert!(text.contains("State hash: abcd"), "{text}");
    }

    #[test]
    fn certify_returns_the_certificate_itself() {
        // The proof is the bytes: its length alone left the agent nothing
        // to hand to anyone.
        let resp = json!({
            "success": true, "found": true, "grounding": "fact",
            "proof_of_absence": false, "state_hash": "ef01", "certificate": "S1ZRQw=="
        });
        let text = format_certify_response(&resp, "entity 1 is not in the graph");
        assert!(text.starts_with("Grounding: fact\n"), "{text}");
        assert!(
            text.contains("Certificate (KVQC, base64): S1ZRQw==\n"),
            "{text}"
        );
    }

    #[test]
    fn certify_without_a_certificate_says_so() {
        let resp = json!({
            "success": true, "found": true, "grounding": "fact",
            "proof_of_absence": false, "state_hash": "ef01"
        });
        let text = format_certify_response(&resp, "entity 1 is not in the graph");
        assert!(
            text.ends_with("The server returned no certificate."),
            "{text}"
        );
    }

    #[test]
    fn certify_error() {
        let resp = json!({ "success": false, "error": "Query failed: bad" });
        assert!(format_certify_response(&resp, "-").starts_with("Certify error:"));
    }

    // --- CertifyParams::request ---

    fn certify(params: serde_json::Value) -> Result<(serde_json::Value, String), String> {
        serde_json::from_value::<CertifyParams>(params)
            .map_err(|e| e.to_string())?
            .request()
    }

    #[test]
    fn certify_runs_the_query_its_tool_runs() {
        // The same builders as kremis_lookup, kremis_traverse, kremis_path
        // and kremis_intersect: a certificate is for the query the tool ran.
        let cases = [
            (json!({"query": "lookup", "entity_id": 7}), lookup_query(7)),
            (
                json!({"query": "traverse", "entity_id": 7, "depth": 3, "top_k": 2}),
                traverse_query(7, Some(3), Some(2)),
            ),
            (
                json!({"query": "traverse", "entity_id": 7}),
                traverse_query(7, None, None),
            ),
            (
                json!({"query": "path", "start_entity": 1, "end_entity": 5}),
                path_query(1, 5),
            ),
            (
                json!({"query": "intersect", "entities": [1, 2]}),
                intersect_query(&[1, 2]),
            ),
        ];
        for (params, expected) in cases {
            let (query, _) = certify(params.clone()).unwrap();
            assert_eq!(query, expected, "{params}");
        }
        assert_eq!(
            path_query(1, 5),
            json!({"type": "strongest_path", "start_entity": 1, "end_entity": 5})
        );
    }

    #[test]
    fn certify_states_the_absence_of_each_query() {
        let absence = |params| certify(params).unwrap().1;
        assert_eq!(
            absence(json!({"query": "lookup", "entity_id": 7})),
            "entity 7 is not in the graph"
        );
        assert_eq!(
            absence(json!({"query": "path", "start_entity": 1, "end_entity": 5})),
            "no path from entity 1 to entity 5"
        );
        assert_eq!(
            absence(json!({"query": "intersect", "entities": [1, 2]})),
            "no common connection of entities [1, 2]"
        );
    }

    #[test]
    fn certify_refuses_a_query_without_its_entities() {
        for (params, needs) in [
            (json!({"query": "lookup"}), "entity_id"),
            (json!({"query": "traverse", "depth": 2}), "entity_id"),
            (json!({"query": "path", "start_entity": 1}), "end_entity"),
            (json!({"query": "intersect"}), "entities"),
        ] {
            let err = certify(params.clone()).unwrap_err();
            assert!(err.contains(needs), "{params}: {err}");
        }
        // Properties are not certifiable: the format has no property evidence.
        assert!(certify(json!({"query": "properties", "entity_id": 1})).is_err());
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
        // The node ID is one no other part of the message can spell: the
        // message names the bridge's version, and 0.27.0 contains a 7.
        let resp = json!({
            "success": true, "found": true, "path": [987654321], "edges": [], "grounding": "fact"
        });
        let text = format_query_response(&resp);
        assert!(text.contains("without entity IDs"), "{text}");
        assert!(!text.contains("987654321"), "a node ID leaked: {text}");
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
