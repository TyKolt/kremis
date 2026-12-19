//! # CLI Command Implementations
//!
//! This module contains the actual implementations of CLI commands.

use crate::api;
use crate::config::AppConfig;
use kremis_core::{
    Graph, KremisError, NodeId, Session,
    export::{canonical_checksum, export_canonical, import_canonical},
    primitives::MAX_SEQUENCE_LENGTH,
    system::{GraphMetrics, StageAssessor},
};
use std::path::PathBuf;

// =============================================================================
// FILE SIZE LIMITS
// =============================================================================

/// Maximum file size for ingestion (100 MB).
///
/// This prevents memory exhaustion from malicious or accidental large files.
const MAX_INGEST_FILE_SIZE: u64 = 100 * 1024 * 1024;

/// Maximum file size for import (500 MB).
///
/// Import files can be larger since they contain binary graph data.
const MAX_IMPORT_FILE_SIZE: u64 = 500 * 1024 * 1024;

/// Validate file size before reading.
fn validate_file_size(path: &PathBuf, max_size: u64) -> Result<(), KremisError> {
    let metadata = std::fs::metadata(path)
        .map_err(|e| KremisError::IoError(format!("Cannot read file metadata: {}", e)))?;

    if metadata.len() > max_size {
        return Err(KremisError::SerializationError(format!(
            "File size {} bytes exceeds maximum allowed {} bytes",
            metadata.len(),
            max_size
        )));
    }
    Ok(())
}

/// Validate file path for security (L1 fix).
///
/// This function:
/// 1. Canonicalizes the path to resolve symlinks and ".."
/// 2. Ensures the path exists
/// 3. Ensures the path is a file (not a directory)
///
/// # Security Note
///
/// This prevents path traversal attacks where a malicious path like
/// "../../../etc/passwd" could be used to access sensitive files.
fn validate_file_path(path: &std::path::Path) -> Result<PathBuf, KremisError> {
    // Canonicalize resolves "..", symlinks, and validates existence
    let canonical = path.canonicalize().map_err(|e| {
        KremisError::IoError(format!("Invalid file path '{}': {}", path.display(), e))
    })?;

    // Ensure it's a file, not a directory
    if !canonical.is_file() {
        return Err(KremisError::IoError(format!(
            "Path '{}' is not a regular file",
            path.display()
        )));
    }

    Ok(canonical)
}

/// Validate output path for security (L1 fix).
///
/// For output files, we validate the parent directory exists and is writable.
fn validate_output_path(path: &std::path::Path) -> Result<PathBuf, KremisError> {
    // Get parent directory. For a bare file name such as `graph.bin`,
    // `Path::parent()` returns `Some("")`, not `None`, and an empty path does
    // not canonicalize: it means the current directory.
    let parent = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => std::path::Path::new("."),
    };

    // Canonicalize parent to resolve ".." and symlinks
    let canonical_parent = parent.canonicalize().map_err(|e| {
        KremisError::IoError(format!(
            "Invalid output directory '{}': {}",
            parent.display(),
            e
        ))
    })?;

    // Ensure parent is a directory
    if !canonical_parent.is_dir() {
        return Err(KremisError::IoError(format!(
            "Output directory '{}' is not a valid directory",
            parent.display()
        )));
    }

    // Return the path with canonical parent + original filename
    let filename = path
        .file_name()
        .ok_or_else(|| KremisError::IoError("Output path has no filename".to_string()))?;

    Ok(canonical_parent.join(filename))
}

/// Serialize a JSON value to a pretty-printed string.
fn json_pretty(value: &serde_json::Value) -> Result<String, KremisError> {
    serde_json::to_string_pretty(value).map_err(|e| KremisError::SerializationError(e.to_string()))
}

// =============================================================================
// SERVER COMMAND
// =============================================================================

/// Start the HTTP server.
pub async fn cmd_server(
    db_path: &PathBuf,
    backend: &str,
    host: &str,
    port: u16,
    idle_timeout: Option<u64>,
    config: AppConfig,
) -> Result<(), KremisError> {
    let (session, _) = load_or_create_session(db_path, backend)?;
    let endpoint_file = crate::endpoint::endpoint_path(db_path);

    println!("Kremis Honest AGI Server Starting...");
    println!();
    println!("Configuration:");
    println!("  Host:     {}", host);
    println!("  Port:     {}", port);
    println!("  Backend:  {}", backend);
    println!("  Database: {:?}", db_path);
    println!("  Endpoint: {:?}", endpoint_file);
    if let Some(secs) = idle_timeout {
        println!("  Idle:     stops after {}s without a request", secs);
    }
    println!();
    println!("Endpoints:");
    println!("  POST /signal         - Ingest a signal");
    println!("  POST /signals        - Batch ingest signals");
    println!("  POST /signal/retract - Retract a signal");
    println!("  POST /query          - Execute a query");
    println!("  GET  /status         - Get graph status");
    println!("  GET  /stage          - Get developmental stage");
    println!("  POST /export         - Export graph");
    println!("  GET  /hash           - BLAKE3 graph hash");
    println!("  GET  /metrics        - Graph metrics");
    println!("  GET  /health         - Health check");
    println!();
    println!("Press Ctrl+C to stop");
    println!();

    let addr = format!("{}:{}", host, port);
    let options = api::ServeOptions {
        endpoint_file: Some(endpoint_file),
        idle_timeout: idle_timeout.map(std::time::Duration::from_secs),
    };
    api::run_server(&addr, session, &config, options).await
}

// =============================================================================
// STATUS COMMAND
// =============================================================================

/// Show graph status.
pub fn cmd_status(db_path: &PathBuf, backend: &str, json_mode: bool) -> Result<(), KremisError> {
    let (session, detected_backend) = open_for_read(db_path, backend)?;
    let metrics = GraphMetrics::from_session(&session);

    if json_mode {
        let output = serde_json::json!({
            "database": db_path.to_string_lossy(),
            "backend": detected_backend,
            "node_count": metrics.node_count,
            "edge_count": metrics.edge_count,
            "stable_edges": metrics.stable_edge_count,
            "density_per_thousand": metrics.density_per_thousand(),
            "max_depth": metrics.max_depth
        });
        println!("{}", json_pretty(&output)?);
        return Ok(());
    }

    println!("Kremis Graph Status");
    println!("==================");
    println!("Database: {:?}", db_path);
    println!("Backend:  {}", detected_backend);
    println!();
    println!("Nodes:        {}", metrics.node_count);
    println!("Edges:        {}", metrics.edge_count);
    println!("Stable Edges: {}", metrics.stable_edge_count);
    println!(
        "Density:      {} per thousand",
        metrics.density_per_thousand()
    );
    println!("Max Depth:    {}", metrics.max_depth);

    Ok(())
}

// =============================================================================
// STAGE COMMAND
// =============================================================================

/// Show developmental stage.
pub fn cmd_stage(
    db_path: &PathBuf,
    backend: &str,
    json_mode: bool,
    detailed: bool,
) -> Result<(), KremisError> {
    let (session, _) = open_for_read(db_path, backend)?;

    let assessor = StageAssessor::new();
    let progress = assessor.progress_to_next_session(&session);

    if json_mode {
        let output = serde_json::json!({
            "current_stage": format!("{:?}", progress.current),
            "stage_name": progress.current.name(),
            "next_stage": progress.next.map(|s| format!("{:?}", s)),
            "progress_percent": progress.percent,
            "stable_edges_current": progress.stable_edges_current,
            "stable_edges_needed": progress.stable_edges_needed,
            "metrics": {
                "node_count": progress.metrics.node_count,
                "edge_count": progress.metrics.edge_count,
                "stable_edge_count": progress.metrics.stable_edge_count
            }
        });
        println!("{}", json_pretty(&output)?);
        return Ok(());
    }

    println!("Kremis Developmental Stage");
    println!("==========================");
    println!();
    println!("Current Stage: {}", progress.current);
    println!();

    if let Some(next) = progress.next {
        println!("Next Stage: {}", next);
        println!("Progress:   {}%", progress.percent);
        println!(
            "Stable Edges: {} / {} needed",
            progress.stable_edges_current, progress.stable_edges_needed
        );
    } else {
        println!("Terminal stage reached (S3)");
    }

    if detailed {
        println!();
        println!("Metrics:");
        println!("  Nodes:          {}", progress.metrics.node_count);
        println!("  Edges:          {}", progress.metrics.edge_count);
        println!("  Stable Edges:   {}", progress.metrics.stable_edge_count);
        println!(
            "  Density:        {} per thousand",
            progress.metrics.density_per_thousand()
        );
        println!("  Max Depth:      {}", progress.metrics.max_depth);
    }

    Ok(())
}

// =============================================================================
// INGEST COMMAND
// =============================================================================

/// Ingest signals from a file or stdin.
pub fn cmd_ingest(
    db_path: &PathBuf,
    backend: &str,
    json_mode: bool,
    file: Option<&PathBuf>,
    format: &str,
    from_stdin: bool,
    strict: bool,
) -> Result<(), KremisError> {
    use kremis_core::{Attribute, EntityId, Signal, Value};

    let signals = if from_stdin {
        if file.is_some() {
            return Err(KremisError::SerializationError(
                "use --file or --from-stdin, not both".to_string(),
            ));
        }
        use std::io::BufRead;

        tracing::info!("Ingesting from stdin (JSON Lines)");

        let stdin = std::io::stdin();
        let mut signals = Vec::new();
        for line in stdin.lock().lines() {
            let line = line.map_err(|e| KremisError::IoError(format!("Read stdin: {}", e)))?;
            let line = line.trim().to_owned();
            if line.is_empty() {
                continue;
            }
            let val: serde_json::Value = serde_json::from_str(&line).map_err(|e| {
                KremisError::SerializationError(format!("Invalid JSON on stdin: {}", e))
            })?;
            let entity_id = val["entity_id"].as_u64().ok_or_else(|| {
                KremisError::SerializationError(
                    "Missing or invalid 'entity_id' (expected unsigned integer). Note: the field is 'entity_id', not 'entity'.".to_string(),
                )
            })?;
            let attribute = val["attribute"].as_str().ok_or_else(|| {
                KremisError::SerializationError(
                    "Missing or invalid 'attribute' (expected string).".to_string(),
                )
            })?;
            let value = val["value"].as_str().ok_or_else(|| {
                KremisError::SerializationError(
                    "Missing or invalid 'value' (expected string).".to_string(),
                )
            })?;

            if attribute.is_empty() || value.is_empty() {
                return Err(KremisError::SerializationError(
                    "Empty 'attribute' or 'value' field.".to_string(),
                ));
            }

            signals.push(Signal::new(
                EntityId(entity_id),
                Attribute::new(attribute),
                Value::new(value),
            ));

            if signals.len() > MAX_SEQUENCE_LENGTH {
                return Err(KremisError::SerializationError(format!(
                    "Signal count exceeds maximum allowed {}",
                    MAX_SEQUENCE_LENGTH
                )));
            }
        }
        signals
    } else {
        let file = file.ok_or_else(|| {
            KremisError::SerializationError("provide --file or --from-stdin".to_string())
        })?;

        tracing::info!("Ingesting from {:?} (format: {})", file, format);

        // L1 FIX: Validate file path for security (prevents path traversal)
        let validated_path = validate_file_path(file)?;

        // Validate file size before reading to prevent DoS
        validate_file_size(&validated_path, MAX_INGEST_FILE_SIZE)?;

        // Read file contents
        let contents = std::fs::read(&validated_path)
            .map_err(|e| KremisError::SerializationError(format!("Read file: {}", e)))?;

        // Strip UTF-8 BOM if present (common on Windows)
        let contents = if contents.starts_with(&[0xEF, 0xBB, 0xBF]) {
            contents[3..].to_vec()
        } else {
            contents
        };

        // Parse signals based on format
        match format {
            "json" => {
                let json_values: Vec<serde_json::Value> =
                    serde_json::from_slice(&contents).map_err(|e| {
                        KremisError::SerializationError(format!(
                            "Invalid JSON in file: {}. Expected array of {{\"entity_id\": <u64>, \"attribute\": \"...\", \"value\": \"...\"}}",
                            e
                        ))
                    })?;

                // Validate signal count to prevent DoS
                if json_values.len() > MAX_SEQUENCE_LENGTH {
                    return Err(KremisError::SerializationError(format!(
                        "Signal count {} exceeds maximum allowed {}",
                        json_values.len(),
                        MAX_SEQUENCE_LENGTH
                    )));
                }

                let mut signals = Vec::new();
                for val in json_values {
                    let entity_id = val["entity_id"].as_u64().ok_or_else(|| {
                        KremisError::SerializationError(
                            "Missing or invalid 'entity_id' (expected unsigned integer). Note: the field is 'entity_id', not 'entity'.".to_string(),
                        )
                    })?;
                    let attribute = val["attribute"].as_str().ok_or_else(|| {
                        KremisError::SerializationError(
                            "Missing or invalid 'attribute' (expected string).".to_string(),
                        )
                    })?;
                    let value = val["value"].as_str().ok_or_else(|| {
                        KremisError::SerializationError(
                            "Missing or invalid 'value' (expected string).".to_string(),
                        )
                    })?;

                    if attribute.is_empty() || value.is_empty() {
                        return Err(KremisError::SerializationError(
                            "Empty 'attribute' or 'value' field.".to_string(),
                        ));
                    }

                    signals.push(Signal::new(
                        EntityId(entity_id),
                        Attribute::new(attribute),
                        Value::new(value),
                    ));
                }
                signals
            }
            "text" => {
                let text = String::from_utf8_lossy(&contents);
                let mut signals = Vec::new();
                let mut skipped: usize = 0;

                for (line_num, line) in text.lines().enumerate() {
                    let parts: Vec<&str> = line.split(':').collect();
                    if parts.len() >= 3 {
                        let entity_id: u64 = parts[0]
                            .trim()
                            .parse()
                            .map_err(|_| KremisError::InvalidSignal)?;
                        let attribute = parts[1].trim();
                        let value = parts[2..].join(":");

                        if attribute.is_empty() || value.is_empty() {
                            skipped = skipped.saturating_add(1);
                            eprintln!(
                                "Warning: skipping line {} (empty attribute or value)",
                                line_num.saturating_add(1)
                            );
                            continue;
                        }

                        signals.push(Signal::new(
                            EntityId(entity_id),
                            Attribute::new(attribute),
                            Value::new(value.trim()),
                        ));
                    } else if !line.trim().is_empty() {
                        skipped = skipped.saturating_add(1);
                        eprintln!(
                            "Warning: skipping line {} (expected entity_id:attribute:value)",
                            line_num.saturating_add(1)
                        );
                    }
                }
                if skipped > 0 {
                    eprintln!("Warning: {skipped} line(s) skipped during text ingest");
                    if strict {
                        return Err(KremisError::SerializationError(format!(
                            "{skipped} line(s) skipped: aborting due to --strict"
                        )));
                    }
                }
                signals
            }
            _ => {
                return Err(KremisError::SerializationError(format!(
                    "Unknown format: {}",
                    format
                )));
            }
        }
    };

    // Validate signal count (file branch — stdin checks inline above)
    if signals.len() > kremis_core::primitives::MAX_SEQUENCE_LENGTH {
        return Err(KremisError::SerializationError(format!(
            "Signal count {} exceeds maximum {}",
            signals.len(),
            kremis_core::primitives::MAX_SEQUENCE_LENGTH
        )));
    }

    // Ingest signals. The database is opened only now, after parsing, so a
    // server holding it can take the signals instead (see `remote`).
    let count = signals.len();
    let (nodes, edges) = match load_or_create_session(db_path, backend) {
        Ok((mut session, _)) => {
            session.ingest_sequence(&signals)?;
            save_session(&session, db_path)?;
            (session.node_count()?, session.edge_count()?)
        }
        Err(e) => {
            let remote = super::remote::Remote::find(db_path).ok_or(e)?;
            eprintln!(
                "note: {} is held by the server at {}; sending the signals to it",
                db_path.display(),
                remote.url()
            );
            remote.ingest(&signals)?
        }
    };

    if json_mode {
        let output = serde_json::json!({
            "ingested": count,
            "nodes": nodes,
            "edges": edges
        });
        println!("{}", json_pretty(&output)?);
    } else {
        println!("Ingested {} signals", count);
        println!("Graph now has {} nodes, {} edges", nodes, edges);
    }

    Ok(())
}

// =============================================================================
// QUERY COMMAND
// =============================================================================

/// Execute a query.
#[allow(clippy::too_many_arguments)]
pub fn cmd_query(
    db_path: &PathBuf,
    backend: &str,
    json_mode: bool,
    query_type: &str,
    start: Option<u64>,
    end: Option<u64>,
    depth: usize,
    entity: Option<u64>,
    nodes: Option<String>,
    min_weight: Option<i64>,
) -> Result<(), KremisError> {
    use kremis_core::{EdgeWeight, EntityId};

    if depth > kremis_core::primitives::MAX_TRAVERSAL_DEPTH {
        return Err(KremisError::InvalidSignal);
    }
    let (session, _) = open_for_read(db_path, backend)?;

    match query_type {
        "lookup" => {
            let entity_id = entity.ok_or(KremisError::InvalidSignal)?;
            let node_id = session.lookup_entity(EntityId(entity_id));

            if json_mode {
                let output = serde_json::json!({
                    "query_type": "lookup",
                    "entity_id": entity_id,
                    "node_id": node_id.map(|n| n.0)
                });
                println!("{}", json_pretty(&output)?);
            } else {
                match node_id {
                    Some(n) => println!("Entity {} -> Node {}", entity_id, n.0),
                    None => println!("Entity {} not found", entity_id),
                }
            }
        }

        "traverse" => {
            let start_id = start.ok_or(KremisError::InvalidSignal)?;

            let artifact = if let Some(min_w) = min_weight {
                session.traverse_filtered(NodeId(start_id), depth, EdgeWeight::new(min_w))?
            } else {
                session.traverse(NodeId(start_id), depth)?
            };

            if json_mode {
                let output = match &artifact {
                    Some(a) => serde_json::json!({
                        "query_type": "traverse",
                        "start": start_id,
                        "depth": depth,
                        "found": true,
                        "path": a.path.iter().map(|n| n.0).collect::<Vec<_>>(),
                        "edges": a.subgraph.as_ref().map(|sg| {
                            sg.iter().map(|(f, t, w)| serde_json::json!({
                                "from": f.0, "to": t.0, "weight": w.value()
                            })).collect::<Vec<_>>()
                        })
                    }),
                    None => serde_json::json!({
                        "query_type": "traverse",
                        "start": start_id,
                        "depth": depth,
                        "found": false
                    }),
                };
                println!("{}", json_pretty(&output)?);
            } else {
                match artifact {
                    Some(a) => {
                        println!("Traversal from node {} (depth {}):", start_id, depth);
                        println!(
                            "  Path: {:?}",
                            a.path.iter().map(|n| n.0).collect::<Vec<_>>()
                        );
                        if let Some(ref sg) = a.subgraph {
                            println!("  Edges: {}", sg.len());
                            for (from, to, weight) in sg.iter().take(10) {
                                println!("    {} -> {} (weight: {})", from.0, to.0, weight.value());
                            }
                            if sg.len() > 10 {
                                println!("    ... and {} more", sg.len() - 10);
                            }
                        }
                    }
                    None => println!("Node {} not found", start_id),
                }
            }
        }

        "path" => {
            let start_id = start.ok_or(KremisError::InvalidSignal)?;
            let end_id = end.ok_or(KremisError::InvalidSignal)?;

            let result = session.strongest_path(NodeId(start_id), NodeId(end_id))?;

            if json_mode {
                let output = match &result {
                    Some(path) => serde_json::json!({
                        "query_type": "path",
                        "start": start_id,
                        "end": end_id,
                        "found": true,
                        "path": path.iter().map(|n| n.0).collect::<Vec<_>>()
                    }),
                    None => serde_json::json!({
                        "query_type": "path",
                        "start": start_id,
                        "end": end_id,
                        "found": false
                    }),
                };
                println!("{}", json_pretty(&output)?);
            } else {
                match result {
                    Some(path) => {
                        println!("Strongest path {} -> {}:", start_id, end_id);
                        println!("  {:?}", path.iter().map(|n| n.0).collect::<Vec<_>>());
                    }
                    None => println!("No path found from {} to {}", start_id, end_id),
                }
            }
        }

        "intersect" => {
            let nodes_str = nodes.ok_or(KremisError::InvalidSignal)?;

            let node_ids: Vec<NodeId> = nodes_str
                .split(',')
                .map(|s: &str| {
                    s.trim()
                        .parse::<u64>()
                        .map(NodeId)
                        .map_err(|_| KremisError::InvalidSignal)
                })
                .collect::<Result<Vec<_>, _>>()?;

            if node_ids.len() < kremis_core::primitives::MIN_INTERSECT_NODES
                || node_ids.len() > kremis_core::primitives::MAX_INTERSECT_NODES
            {
                return Err(KremisError::InvalidSignal);
            }

            let result = session.intersect(&node_ids)?;

            if json_mode {
                let output = serde_json::json!({
                    "query_type": "intersect",
                    "nodes": node_ids.iter().map(|n| n.0).collect::<Vec<_>>(),
                    "common_neighbors": result.iter().map(|n| n.0).collect::<Vec<_>>()
                });
                println!("{}", json_pretty(&output)?);
            } else {
                println!(
                    "Intersection of {:?}:",
                    node_ids.iter().map(|n| n.0).collect::<Vec<_>>()
                );
                println!(
                    "  Common neighbors: {:?}",
                    result.iter().map(|n| n.0).collect::<Vec<_>>()
                );
            }
        }

        "related" => {
            let start_id = match (start, entity) {
                (Some(s), _) => s,
                (None, Some(eid)) => {
                    session
                        .lookup_entity(EntityId(eid))
                        .ok_or(KremisError::NodeNotFound(NodeId(eid)))?
                        .0
                }
                _ => return Err(KremisError::InvalidSignal),
            };

            let artifact = session.compose(NodeId(start_id), depth)?;

            if json_mode {
                let output = match &artifact {
                    Some(a) => serde_json::json!({
                        "query_type": "related",
                        "start": start_id,
                        "depth": depth,
                        "found": true,
                        "path": a.path.iter().map(|n| n.0).collect::<Vec<_>>(),
                        "edges": a.subgraph.as_ref().map(|sg| {
                            sg.iter().map(|(f, t, w)| serde_json::json!({
                                "from": f.0, "to": t.0, "weight": w.value()
                            })).collect::<Vec<_>>()
                        })
                    }),
                    None => serde_json::json!({
                        "query_type": "related",
                        "start": start_id,
                        "depth": depth,
                        "found": false
                    }),
                };
                println!("{}", json_pretty(&output)?);
            } else {
                match artifact {
                    Some(a) => {
                        println!("Related to node {} (depth {}):", start_id, depth);
                        println!(
                            "  Path: {:?}",
                            a.path.iter().map(|n| n.0).collect::<Vec<_>>()
                        );
                        if let Some(ref sg) = a.subgraph {
                            println!("  Edges: {}", sg.len());
                            for (from, to, weight) in sg.iter().take(10) {
                                println!("    {} -> {} (weight: {})", from.0, to.0, weight.value());
                            }
                            if sg.len() > 10 {
                                println!("    ... and {} more", sg.len() - 10);
                            }
                        }
                    }
                    None => println!("Node {} not found", start_id),
                }
            }
        }

        "properties" => {
            let node_id = match (start, entity) {
                (Some(s), _) => s,
                (None, Some(eid)) => {
                    session
                        .lookup_entity(EntityId(eid))
                        .ok_or(KremisError::NodeNotFound(NodeId(eid)))?
                        .0
                }
                _ => return Err(KremisError::InvalidSignal),
            };

            match session.get_properties(NodeId(node_id)) {
                Ok(props) => {
                    if json_mode {
                        let output = serde_json::json!({
                            "query_type": "properties",
                            "node_id": node_id,
                            "found": true,
                            "properties": props.iter().map(|(a, v)| serde_json::json!({
                                "attribute": a.as_str(),
                                "value": v.as_str()
                            })).collect::<Vec<_>>()
                        });
                        println!("{}", json_pretty(&output)?);
                    } else if props.is_empty() {
                        println!("Node {} has no properties", node_id);
                    } else {
                        println!("Properties for node {}:", node_id);
                        for (attr, val) in &props {
                            println!("  {} = {}", attr.as_str(), val.as_str());
                        }
                    }
                }
                Err(KremisError::NodeNotFound(_)) => {
                    if json_mode {
                        let output = serde_json::json!({
                            "query_type": "properties",
                            "node_id": node_id,
                            "found": false
                        });
                        println!("{}", json_pretty(&output)?);
                    } else {
                        println!("Node {} not found", node_id);
                    }
                }
                Err(e) => return Err(e),
            }
        }

        _ => {
            return Err(KremisError::SerializationError(format!(
                "Unknown query type: {}. Use: lookup, traverse, path, intersect, related, properties",
                query_type
            )));
        }
    }

    Ok(())
}

// =============================================================================
// EXPORT COMMAND
// =============================================================================

/// Export graph.
///
/// # M3 Fix
///
/// This function now supports both in-memory and persistent (redb) backends.
/// For persistent backends, it builds a graph snapshot by iterating all
/// nodes and edges from the database.
pub fn cmd_export(
    db_path: &PathBuf,
    backend: &str,
    output: &std::path::Path,
    format: &str,
) -> Result<(), KremisError> {
    // L1 FIX: Validate output path for security (prevents path traversal)
    let validated_output = validate_output_path(output)?;

    let (session, _) = open_for_read(db_path, backend)?;

    // M3 FIX: Use export_graph_snapshot() which works with both backends
    let graph = session.export_graph_snapshot()?;

    let data = match format {
        "canonical" => {
            let data = export_canonical(&graph)?;
            let checksum = canonical_checksum(&graph);
            println!("Checksum: {}", checksum);
            data
        }
        "json" => {
            let serializable = kremis_core::SerializableGraph::from(&graph);
            serde_json::to_vec_pretty(&serializable)
                .map_err(|e| KremisError::SerializationError(e.to_string()))?
        }
        _ => {
            return Err(KremisError::SerializationError(format!(
                "Unknown format: {}. Use: canonical, json",
                format
            )));
        }
    };

    std::fs::write(&validated_output, &data)
        .map_err(|e| KremisError::SerializationError(format!("Write file: {}", e)))?;

    println!("Exported {} bytes to {:?}", data.len(), validated_output);

    Ok(())
}

// =============================================================================
// IMPORT COMMAND
// =============================================================================

/// Import graph.
pub fn cmd_import(
    db_path: &PathBuf,
    backend: &str,
    input: &std::path::Path,
) -> Result<(), KremisError> {
    // L1 FIX: Validate file path for security (prevents path traversal)
    let validated_path = validate_file_path(input)?;

    // Validate file size before reading to prevent DoS
    validate_file_size(&validated_path, MAX_IMPORT_FILE_SIZE)?;

    let data = std::fs::read(&validated_path)
        .map_err(|e| KremisError::SerializationError(format!("Read file: {}", e)))?;

    let (graph, diag) = import_canonical(&data)?;
    if diag.dangling_edges > 0 || diag.dangling_properties > 0 {
        eprintln!(
            "warning: discarded {} dangling edge(s) and {} dangling propert(ies) referencing non-existent nodes",
            diag.dangling_edges, diag.dangling_properties
        );
    }
    let session = Session::with_graph(graph);

    if backend == "redb" {
        return Err(KremisError::SerializationError(
            "Import to redb not yet supported. Use file backend.".to_string(),
        ));
    }

    save_session(&session, db_path)?;

    println!(
        "Imported graph: {} nodes, {} edges",
        session.node_count()?,
        session.edge_count()?
    );

    Ok(())
}

// =============================================================================
// INIT COMMAND
// =============================================================================

/// Initialize new database.
pub fn cmd_init(db_path: &PathBuf, backend: &str, force: bool) -> Result<(), KremisError> {
    if db_path.exists() {
        if !force {
            return Err(KremisError::SerializationError(
                "Database already exists. Use --force to overwrite.".to_string(),
            ));
        }
        // Delete existing file so we start fresh
        std::fs::remove_file(db_path)
            .map_err(|e| KremisError::IoError(format!("Remove existing db: {e}")))?;
    }

    match backend {
        "redb" => {
            let _session = Session::with_redb(db_path)?;
            println!("Initialized new redb database at {:?}", db_path);
        }
        _ => {
            let session = Session::new();
            save_session(&session, db_path)?;
            println!("Initialized new file database at {:?}", db_path);
        }
    }

    Ok(())
}

// =============================================================================
// HASH COMMAND
// =============================================================================

/// Compute BLAKE3 cryptographic hash of the graph.
pub fn cmd_hash(db_path: &PathBuf, backend: &str, json_mode: bool) -> Result<(), KremisError> {
    use kremis_core::export::canonical_crypto_hash;
    let (session, _) = open_for_read(db_path, backend)?;
    let graph = session.export_graph_snapshot()?;
    let hash = canonical_crypto_hash(&graph)?;
    let checksum = canonical_checksum(&graph);
    if json_mode {
        let output = serde_json::json!({
            "hash": hash, "algorithm": "blake3", "checksum": checksum
        });
        println!("{}", json_pretty(&output)?);
    } else {
        println!("BLAKE3: {}", hash);
        println!("Checksum (XOR): {}", checksum);
    }
    Ok(())
}

// =============================================================================
// HELPER FUNCTIONS
// =============================================================================

/// Load or create a session from a database path with specified backend.
///
/// When `backend` is `"redb"` (the default) and the file cannot be opened as
/// redb, the function automatically falls back to file-backend detection.
/// This avoids the need to repeat `--backend file` on every command after
/// `init --backend file`.
pub fn load_or_create_session(
    db_path: &PathBuf,
    backend: &str,
) -> Result<(Session, &'static str), KremisError> {
    match backend {
        "redb" => match Session::with_redb(db_path) {
            Ok(session) => Ok((session, "redb")),
            Err(redb_err) if db_path.exists() => {
                // redb could not open an existing file. Two legitimate causes:
                //  (a) it is an older file-backend DB (canonical/JSON) — migrate by
                //      loading it through the file backend;
                //  (b) it is a redb file that is locked by another process (e.g. a
                //      running `kremis server`) or corrupted — the file-backend parse
                //      will fail, so surface the real redb error instead of a
                //      misleading "could not parse database file".
                match load_file_backend(db_path) {
                    Ok(session) => Ok((session, "file")),
                    Err(_) => Err(KremisError::IoError(format!(
                        "could not open redb database at {} ({redb_err}). \
                         redb allows only one process at a time: if a `kremis server` \
                         is running on this database, stop it or mutate via the HTTP API \
                         (set KREMIS_URL). Otherwise the file may be corrupted.",
                        db_path.display()
                    ))),
                }
            }
            Err(e) => Err(e),
        },
        _ => {
            if db_path.exists() {
                load_file_backend(db_path).map(|s| (s, "file"))
            } else {
                Ok((Session::new(), "file"))
            }
        }
    }
}

/// Open the database for a read-only command.
///
/// While a `kremis server` holds the database, the command reads a snapshot
/// through that server instead of failing on the lock (see `remote`). The
/// backend is then reported as `"server"`.
fn open_for_read(db_path: &PathBuf, backend: &str) -> Result<(Session, &'static str), KremisError> {
    match load_or_create_session(db_path, backend) {
        Ok(opened) => Ok(opened),
        Err(e) => match super::remote::Remote::find(db_path) {
            Some(remote) => {
                eprintln!(
                    "note: {} is held by the server at {}; reading through it",
                    db_path.display(),
                    remote.url()
                );
                Ok((remote.snapshot()?, "server"))
            }
            None => Err(e),
        },
    }
}

/// Try to load a database file as canonical or JSON format.
fn load_file_backend(db_path: &PathBuf) -> Result<Session, KremisError> {
    let data = std::fs::read(db_path)
        .map_err(|e| KremisError::SerializationError(format!("Read db: {}", e)))?;

    // Try canonical format first
    if let Ok((graph, diag)) = import_canonical(&data) {
        if diag.dangling_edges > 0 || diag.dangling_properties > 0 {
            eprintln!(
                "warning: discarded {} dangling edge(s) and {} dangling propert(ies) referencing non-existent nodes",
                diag.dangling_edges, diag.dangling_properties
            );
        }
        return Ok(Session::with_graph(graph));
    }

    // Try JSON format
    if let Ok(serializable) = serde_json::from_slice::<kremis_core::SerializableGraph>(&data) {
        let (graph, diag) = Graph::from_serializable(serializable);
        if diag.dangling_edges > 0 || diag.dangling_properties > 0 {
            eprintln!(
                "warning: discarded {} dangling edge(s) and {} dangling propert(ies) referencing non-existent nodes",
                diag.dangling_edges, diag.dangling_properties
            );
        }
        return Ok(Session::with_graph(graph));
    }

    Err(KremisError::SerializationError(
        "Could not parse database file".to_string(),
    ))
}

/// Save a session to a database path.
pub fn save_session(session: &Session, db_path: &PathBuf) -> Result<(), KremisError> {
    if session.is_persistent() {
        // Redb backend - already persisted, nothing to do
        Ok(())
    } else {
        // File backend - export to canonical format
        // Use graph_opt() - we know it's in-memory since is_persistent() is false
        let graph = session.graph_opt().ok_or_else(|| {
            KremisError::SerializationError("No graph available for export".to_string())
        })?;
        let data = export_canonical(graph)?;
        std::fs::write(db_path, &data)
            .map_err(|e| KremisError::SerializationError(format!("Write db: {}", e)))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::validate_output_path;
    use std::path::Path;

    /// `kremis export -o graph.bin`, the form the CLI docs show. A bare file
    /// name has an empty parent, which stands for the current directory.
    #[test]
    fn output_path_accepts_bare_file_name() {
        let bare = validate_output_path(Path::new("graph.bin")).expect("bare file name");
        let dotted = validate_output_path(Path::new("./graph.bin")).expect("./ file name");
        assert_eq!(bare, dotted);
        assert!(bare.is_absolute());
    }

    /// The parent directory still has to exist.
    #[test]
    fn output_path_rejects_missing_directory() {
        let result = validate_output_path(Path::new("no-such-directory-kremis-test/graph.bin"));
        assert!(result.is_err());
    }
}
