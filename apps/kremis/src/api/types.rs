//! # API Request/Response Types
//!
//! This module defines the JSON structures for the HTTP API.

use kremis_core::{
    Artifact, Attribute, EntityId, KremisError, NodeId, Signal, Value,
    primitives::{MAX_ATTRIBUTE_LENGTH, MAX_VALUE_LENGTH},
};
use serde::{Deserialize, Serialize};

// =============================================================================
// HEALTH RESPONSE
// =============================================================================

/// Health check response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthResponse {
    pub status: String,
    pub version: String,
}

impl Default for HealthResponse {
    fn default() -> Self {
        Self {
            status: "ok".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
        }
    }
}

// =============================================================================
// STATUS RESPONSE
// =============================================================================

/// Graph status response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatusResponse {
    pub node_count: usize,
    pub edge_count: usize,
    pub stable_edges: usize,
    pub density_millionths: u64,
}

// =============================================================================
// STAGE RESPONSE
// =============================================================================

/// Developmental stage response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StageResponse {
    pub stage: String,
    pub name: String,
    pub progress_percent: u8,
    pub stable_edges_needed: usize,
    pub stable_edges_current: usize,
}

// =============================================================================
// INGEST REQUEST/RESPONSE
// =============================================================================

/// Signal ingest request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IngestRequest {
    pub entity_id: u64,
    pub attribute: String,
    pub value: String,
}

impl IngestRequest {
    /// Convert to a Signal, validating fields.
    ///
    /// # Validation (H2/H3 fix)
    ///
    /// This method validates:
    /// - `attribute` is non-empty, within `MAX_ATTRIBUTE_LENGTH` (256 bytes),
    ///   and free of control characters
    /// - `value` is non-empty, within `MAX_VALUE_LENGTH` (65536 bytes), and
    ///   free of control characters except `\n`, `\r`, `\t`
    ///
    /// This prevents DoS attacks via oversized payloads and log/terminal
    /// escape injection at the API boundary, before data reaches the Core
    /// ingestor.
    pub fn to_signal(&self) -> Result<Signal, KremisError> {
        // H2 FIX: Validate attribute length
        if self.attribute.is_empty() {
            return Err(KremisError::InvalidSignal);
        }
        if self.attribute.len() > MAX_ATTRIBUTE_LENGTH {
            return Err(KremisError::SerializationError(format!(
                "Attribute length {} exceeds maximum {} bytes",
                self.attribute.len(),
                MAX_ATTRIBUTE_LENGTH
            )));
        }
        if self.attribute.chars().any(char::is_control) {
            return Err(KremisError::SerializationError(
                "Attribute must not contain control characters".to_string(),
            ));
        }

        // H3 FIX: Validate value length
        if self.value.is_empty() {
            return Err(KremisError::InvalidSignal);
        }
        if self.value.len() > MAX_VALUE_LENGTH {
            return Err(KremisError::SerializationError(format!(
                "Value length {} exceeds maximum {} bytes",
                self.value.len(),
                MAX_VALUE_LENGTH
            )));
        }
        if self
            .value
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
        {
            return Err(KremisError::SerializationError(
                "Value must not contain control characters (except \\n, \\r, \\t)".to_string(),
            ));
        }

        Ok(Signal::new(
            EntityId(self.entity_id),
            Attribute::new(&self.attribute),
            Value::new(&self.value),
        ))
    }
}

/// Signal ingest response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IngestResponse {
    pub success: bool,
    pub node_id: Option<u64>,
    pub error: Option<String>,
}

impl IngestResponse {
    pub fn success(node_id: NodeId) -> Self {
        Self {
            success: true,
            node_id: Some(node_id.0),
            error: None,
        }
    }

    pub fn error(msg: impl Into<String>) -> Self {
        Self {
            success: false,
            node_id: None,
            error: Some(msg.into()),
        }
    }
}

// =============================================================================
// BATCH INGEST REQUEST/RESPONSE
// =============================================================================

/// Batch signal ingest request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchIngestRequest {
    pub signals: Vec<IngestRequest>,
}

/// Batch signal ingest response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchIngestResponse {
    pub success: bool,
    pub ingested: usize,
    pub node_ids: Vec<u64>,
    pub error: Option<String>,
}

impl BatchIngestResponse {
    pub fn success(node_ids: Vec<NodeId>) -> Self {
        let count = node_ids.len();
        Self {
            success: true,
            ingested: count,
            node_ids: node_ids.iter().map(|n| n.0).collect(),
            error: None,
        }
    }

    pub fn error(msg: String) -> Self {
        Self {
            success: false,
            ingested: 0,
            node_ids: vec![],
            error: Some(msg),
        }
    }
}

// =============================================================================
// RETRACT REQUEST/RESPONSE
// =============================================================================

/// Signal retraction request — decrements the weight of an existing edge.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RetractRequest {
    pub from_entity: u64,
    pub to_entity: u64,
}

/// Signal retraction response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RetractResponse {
    pub success: bool,
    pub new_weight: Option<i64>,
    pub error: Option<String>,
}

impl RetractResponse {
    pub fn success(new_weight: i64) -> Self {
        Self {
            success: true,
            new_weight: Some(new_weight),
            error: None,
        }
    }

    pub fn error(msg: impl Into<String>) -> Self {
        Self {
            success: false,
            new_weight: None,
            error: Some(msg.into()),
        }
    }
}

// =============================================================================
// QUERY REQUEST/RESPONSE
// =============================================================================

/// Query request as it arrives on the wire (`POST /query`, `POST /certify`).
///
/// Every query that names nodes can name entities instead: `node_id` or
/// `entity_id`; `start` and `end` or `start_entity` and `end_entity`; `nodes`
/// or `entities`. A request names one of the two, never both.
///
/// The handler resolves entities to nodes before it runs anything, so what
/// runs — and what a certificate describes — is always a [`QueryRequest`] in
/// node space: a request by entity and the equivalent request by node give
/// the same result and byte-identical certificates.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum QueryInput {
    Lookup {
        entity_id: u64,
    },
    Traverse {
        #[serde(default)]
        node_id: Option<u64>,
        #[serde(default)]
        entity_id: Option<u64>,
        depth: usize,
    },
    TraverseFiltered {
        #[serde(default)]
        node_id: Option<u64>,
        #[serde(default)]
        entity_id: Option<u64>,
        depth: usize,
        min_weight: i64,
        #[serde(default)]
        top_k: Option<usize>,
    },
    StrongestPath {
        #[serde(default)]
        start: Option<u64>,
        #[serde(default)]
        end: Option<u64>,
        #[serde(default)]
        start_entity: Option<u64>,
        #[serde(default)]
        end_entity: Option<u64>,
    },
    Intersect {
        #[serde(default)]
        nodes: Option<Vec<u64>>,
        #[serde(default)]
        entities: Option<Vec<u64>>,
    },
    Related {
        #[serde(default)]
        node_id: Option<u64>,
        #[serde(default)]
        entity_id: Option<u64>,
        depth: usize,
    },
    Properties {
        #[serde(default)]
        node_id: Option<u64>,
        #[serde(default)]
        entity_id: Option<u64>,
    },
}

/// Query in node space (tagged union): the form that runs and that a
/// certificate describes. On the wire it arrives as a [`QueryInput`].
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum QueryRequest {
    Lookup {
        entity_id: u64,
    },
    Traverse {
        node_id: u64,
        depth: usize,
    },
    TraverseFiltered {
        node_id: u64,
        depth: usize,
        min_weight: i64,
        #[serde(default)]
        top_k: Option<usize>,
    },
    StrongestPath {
        start: u64,
        end: u64,
    },
    Intersect {
        nodes: Vec<u64>,
    },
    Related {
        node_id: u64,
        depth: usize,
    },
    Properties {
        node_id: u64,
    },
}

/// Property JSON representation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PropertyJson {
    pub attribute: String,
    pub value: String,
}

fn default_grounding() -> String {
    "unknown".to_string()
}

/// Query response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueryResponse {
    pub success: bool,
    pub found: bool,
    pub path: Vec<u64>,
    /// The entity of each node in `path`, in the same order.
    #[serde(default)]
    pub path_entities: Vec<u64>,
    pub edges: Vec<EdgeJson>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[serde(default)]
    pub properties: Vec<PropertyJson>,
    #[serde(default = "default_grounding")]
    pub grounding: String,
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(default)]
    pub diagnostic: Option<String>,
}

impl QueryResponse {
    pub fn not_found() -> Self {
        Self {
            success: true,
            found: false,
            path: vec![],
            path_entities: vec![],
            edges: vec![],
            properties: vec![],
            grounding: "unknown".to_string(),
            error: None,
            diagnostic: None,
        }
    }

    pub fn with_path(path: Vec<NodeId>) -> Self {
        Self {
            success: true,
            found: !path.is_empty(),
            path: path.iter().map(|n| n.0).collect(),
            path_entities: vec![],
            edges: vec![],
            properties: vec![],
            grounding: "unknown".to_string(),
            error: None,
            diagnostic: None,
        }
    }

    pub fn with_artifact(artifact: &Artifact) -> Self {
        let edges = artifact
            .subgraph
            .as_ref()
            .map(|sg| {
                sg.iter()
                    .map(|(from, to, weight)| EdgeJson {
                        from: from.0,
                        to: to.0,
                        weight: weight.value(),
                        from_entity: None,
                        to_entity: None,
                    })
                    .collect()
            })
            .unwrap_or_default();

        Self {
            success: true,
            found: !artifact.path.is_empty(),
            path: artifact.path.iter().map(|n| n.0).collect(),
            path_entities: vec![],
            edges,
            properties: vec![],
            grounding: "unknown".to_string(),
            error: None,
            diagnostic: None,
        }
    }

    pub fn with_properties(properties: Vec<PropertyJson>) -> Self {
        Self {
            success: true,
            found: true,
            path: vec![],
            path_entities: vec![],
            edges: vec![],
            grounding: "unknown".to_string(),
            properties,
            error: None,
            diagnostic: None,
        }
    }

    pub fn error(msg: impl Into<String>) -> Self {
        Self {
            success: false,
            found: false,
            path: vec![],
            path_entities: vec![],
            edges: vec![],
            properties: vec![],
            grounding: "unknown".to_string(),
            error: Some(msg.into()),
            diagnostic: None,
        }
    }

    pub fn with_diagnostic(mut self, reason: &'static str) -> Self {
        self.diagnostic = Some(reason.to_string());
        self
    }
}

/// Edge JSON representation.
///
/// `from` and `to` are node IDs. The `/query` handler fills `from_entity` and
/// `to_entity` with the entities of those nodes before it responds.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EdgeJson {
    pub from: u64,
    pub to: u64,
    pub weight: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_entity: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_entity: Option<u64>,
}

// =============================================================================
// CERTIFY RESPONSE
// =============================================================================

/// Verifiable Query Certificate response.
///
/// `certificate` is the base64-encoded canonical (`KVQC`) bytes; a third party
/// re-derives the result from these offline. `proof_of_absence` is true when a
/// certified `unknown` result demonstrates the graph does not contain the
/// queried data at `state_hash`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CertifyResponse {
    pub success: bool,
    pub found: bool,
    pub grounding: String,
    pub proof_of_absence: bool,
    pub state_hash: Option<String>,
    pub certificate: Option<String>,
    pub error: Option<String>,
}

impl CertifyResponse {
    pub fn error(msg: impl Into<String>) -> Self {
        Self {
            success: false,
            found: false,
            grounding: "unknown".to_string(),
            proof_of_absence: false,
            state_hash: None,
            certificate: None,
            error: Some(msg.into()),
        }
    }
}

// =============================================================================
// EXPORT RESPONSE
// =============================================================================

/// Export response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportResponse {
    pub success: bool,
    pub data: Option<String>, // Base64 encoded
    pub checksum: Option<u64>,
    pub error: Option<String>,
}

impl ExportResponse {
    pub fn success(data: Vec<u8>, checksum: u64) -> Self {
        Self {
            success: true,
            data: Some(base64::Engine::encode(
                &base64::engine::general_purpose::STANDARD,
                &data,
            )),
            checksum: Some(checksum),
            error: None,
        }
    }

    pub fn error(msg: impl Into<String>) -> Self {
        Self {
            success: false,
            data: None,
            checksum: None,
            error: Some(msg.into()),
        }
    }
}
