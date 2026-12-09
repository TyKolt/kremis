//! # Graph Engine
//!
//! The deterministic graph storage for Kremis CORE.
//!
//! This module implements the `GraphStore` trait.
//! All data structures use `BTreeMap` for deterministic ordering.

use crate::{Artifact, Attribute, EdgeWeight, EntityId, KremisError, Node, NodeId, Value};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

// =============================================================================
// GRAPHSTORE TRAIT
// =============================================================================

/// The GraphStore trait defines the core graph operations.
///
/// All queries must be computationally bounded.
///
/// All fallible operations return `Result<T, KremisError>` to support both
/// in-memory and persistent storage backends uniformly.
pub trait GraphStore {
    /// Insert a node for the given entity. Returns the NodeId.
    /// If the entity already exists, returns the existing NodeId.
    fn insert_node(&mut self, entity: EntityId) -> Result<NodeId, KremisError>;

    /// Insert or update an edge with the given weight.
    /// If the edge exists, the weight is updated (not added).
    ///
    /// ## Missing-node semantics
    ///
    /// If either `from` or `to` does not exist in the graph, the call is a
    /// **silent no-op** (returns `Ok(())`). This is an explicit design choice:
    /// callers are responsible for inserting nodes before edges; a dangling-node
    /// edge is treated as a caller error that can be safely ignored.
    fn insert_edge(
        &mut self,
        from: NodeId,
        to: NodeId,
        weight: EdgeWeight,
    ) -> Result<(), KremisError>;

    /// Increment the weight of an edge by 1 using saturating arithmetic.
    /// Creates the edge with weight 1 if it doesn't exist.
    ///
    /// ## Missing-node semantics
    ///
    /// Consistent with [`insert_edge`](GraphStore::insert_edge): if either
    /// `from` or `to` does not exist in the graph, the call is a **silent
    /// no-op** (returns `Ok(())`). No phantom edge is created.
    fn increment_edge(&mut self, from: NodeId, to: NodeId) -> Result<(), KremisError>;

    /// Decrement the weight of an existing edge by 1, floored at 0.
    ///
    /// Returns `KremisError::EdgeNotFound` if the edge does not exist.
    /// Weight is clamped at 0 — negative weights break `strongest_path`.
    fn decrement_edge(&mut self, from: NodeId, to: NodeId) -> Result<(), KremisError>;

    /// Lookup a node by its NodeId. Returns owned Node for storage compatibility.
    fn lookup(&self, id: NodeId) -> Result<Option<Node>, KremisError>;

    /// Get a node by its EntityId. This is infallible (uses in-memory cache).
    fn get_node_by_entity(&self, entity: EntityId) -> Option<NodeId>;

    /// Get the weight of an edge.
    fn get_edge(&self, from: NodeId, to: NodeId) -> Result<Option<EdgeWeight>, KremisError>;

    /// Get all neighbors of a node (outgoing edges).
    fn neighbors(&self, node: NodeId) -> Result<Vec<(NodeId, EdgeWeight)>, KremisError>;

    /// Check if a node exists in the graph.
    fn contains_node(&self, id: NodeId) -> Result<bool, KremisError>;

    /// Traverse the graph from a starting node up to a depth limit.
    fn traverse(&self, start: NodeId, depth: usize) -> Result<Option<Artifact>, KremisError> {
        traverse_in(&Store(self), start, depth)
    }

    /// Traverse with minimum weight filter.
    fn traverse_filtered(
        &self,
        start: NodeId,
        depth: usize,
        min_weight: EdgeWeight,
    ) -> Result<Option<Artifact>, KremisError> {
        traverse_filtered_in(&Store(self), start, depth, min_weight)
    }

    /// Find nodes connected to ALL input nodes (intersection).
    fn intersect(&self, nodes: &[NodeId]) -> Result<Vec<NodeId>, KremisError> {
        intersect_in(&Store(self), nodes)
    }

    /// Find the simple path with maximum total weight between two nodes.
    /// Uses DFS with backtracking (correct for all graph topologies).
    ///
    /// The search is bounded by [`MAX_TRAVERSAL_DEPTH`] and [`MAX_VISIT_COUNT`].
    /// When either bound is reached the search stops and returns the strongest
    /// path found within those bounds, which on dense graphs may not be the
    /// strongest path overall.
    ///
    /// The bounds limit which path is returned, never whether one is. When the
    /// bounded search finds none, an exact breadth-first reachability pass
    /// decides whether a path exists and returns the fewest-hop one. `Ok(None)`
    /// therefore means that no path connects the two nodes, or that one of
    /// them is not in the graph — never that the search ran out of budget.
    ///
    /// [`MAX_TRAVERSAL_DEPTH`]: crate::primitives::MAX_TRAVERSAL_DEPTH
    /// [`MAX_VISIT_COUNT`]: crate::primitives::MAX_VISIT_COUNT
    fn strongest_path(
        &self,
        start: NodeId,
        end: NodeId,
    ) -> Result<Option<Vec<NodeId>>, KremisError> {
        strongest_path_in(&Store(self), start, end)
    }

    /// Get the total number of nodes.
    fn node_count(&self) -> Result<usize, KremisError>;

    /// Get the total number of edges.
    fn edge_count(&self) -> Result<usize, KremisError>;

    /// Store a property (attribute, value) for a node.
    ///
    /// This persists the full signal data beyond just the entity.
    ///
    /// ## Property semantics
    ///
    /// Properties follow **set semantics** at the `(attribute, value)` level:
    /// - Storing the same `(attribute, value)` pair multiple times is idempotent.
    /// - Different values for the same attribute are accumulated as separate entries
    ///   (e.g. `("knows", "Bob")` and `("knows", "Charlie")` both persist).
    ///
    /// This ensures that repeated ingestion of the same signal does not grow the
    /// property list unboundedly.
    fn store_property(
        &mut self,
        node: NodeId,
        attribute: Attribute,
        value: Value,
    ) -> Result<(), KremisError>;

    /// Get all properties for a node.
    ///
    /// Returns a list of (Attribute, Value) pairs associated with this node.
    fn get_properties(&self, node: NodeId) -> Result<Vec<(Attribute, Value)>, KremisError>;
}

// =============================================================================
// DEFAULT QUERY ALGORITHMS
// =============================================================================

/// The read access the default query algorithms need.
///
/// Kept apart from `GraphStore` so a backend can run a whole query against
/// one snapshot: on redb, every `GraphStore::neighbors` call opens its own
/// read transaction, and opening it costs more than the range scan it wraps.
pub(crate) trait Adjacency {
    fn neighbors(&self, node: NodeId) -> Result<Vec<(NodeId, EdgeWeight)>, KremisError>;
    fn contains_node(&self, id: NodeId) -> Result<bool, KremisError>;
}

/// Adapts any `GraphStore` to `Adjacency`, for the trait's default methods.
struct Store<'a, G: ?Sized>(&'a G);

impl<G: GraphStore + ?Sized> Adjacency for Store<'_, G> {
    fn neighbors(&self, node: NodeId) -> Result<Vec<(NodeId, EdgeWeight)>, KremisError> {
        self.0.neighbors(node)
    }

    fn contains_node(&self, id: NodeId) -> Result<bool, KremisError> {
        self.0.contains_node(id)
    }
}

/// Default `GraphStore::traverse`: BFS up to a depth limit.
pub(crate) fn traverse_in<A: Adjacency + ?Sized>(
    store: &A,
    start: NodeId,
    depth: usize,
) -> Result<Option<Artifact>, KremisError> {
    let depth = depth.min(crate::primitives::MAX_TRAVERSAL_DEPTH);
    if !store.contains_node(start)? {
        return Ok(None);
    }

    let mut visited = BTreeSet::new();
    let mut queue = VecDeque::new();
    let mut path = Vec::new();
    let mut subgraph_edges = Vec::new();

    queue.push_back((start, 0usize));
    visited.insert(start);

    while let Some((current, current_depth)) = queue.pop_front() {
        path.push(current);

        if current_depth >= depth {
            continue;
        }

        for (neighbor, weight) in store.neighbors(current)? {
            subgraph_edges.push((current, neighbor, weight));

            if !visited.contains(&neighbor) {
                visited.insert(neighbor);
                queue.push_back((neighbor, current_depth.saturating_add(1)));
            }
        }
    }

    Ok(Some(Artifact::with_subgraph(path, subgraph_edges)))
}

/// Default `GraphStore::traverse_filtered`: BFS over edges with
/// `weight >= min_weight`.
pub(crate) fn traverse_filtered_in<A: Adjacency + ?Sized>(
    store: &A,
    start: NodeId,
    depth: usize,
    min_weight: EdgeWeight,
) -> Result<Option<Artifact>, KremisError> {
    let depth = depth.min(crate::primitives::MAX_TRAVERSAL_DEPTH);
    if !store.contains_node(start)? {
        return Ok(None);
    }

    let mut visited = BTreeSet::new();
    let mut queue = VecDeque::new();
    let mut path = Vec::new();
    let mut subgraph_edges = Vec::new();

    queue.push_back((start, 0usize));
    visited.insert(start);

    while let Some((current, current_depth)) = queue.pop_front() {
        path.push(current);

        if current_depth >= depth {
            continue;
        }

        for (neighbor, weight) in store.neighbors(current)? {
            if weight.value() >= min_weight.value() {
                subgraph_edges.push((current, neighbor, weight));

                if !visited.contains(&neighbor) {
                    visited.insert(neighbor);
                    queue.push_back((neighbor, current_depth.saturating_add(1)));
                }
            }
        }
    }

    Ok(Some(Artifact::with_subgraph(path, subgraph_edges)))
}

/// Default `GraphStore::intersect`: nodes adjacent to every input node.
pub(crate) fn intersect_in<A: Adjacency + ?Sized>(
    store: &A,
    nodes: &[NodeId],
) -> Result<Vec<NodeId>, KremisError> {
    if nodes.is_empty() {
        return Ok(Vec::new());
    }

    let first_neighbors: BTreeSet<_> = store
        .neighbors(nodes[0])?
        .into_iter()
        .map(|(n, _)| n)
        .collect();

    if first_neighbors.is_empty() {
        return Ok(Vec::new());
    }

    let mut result = first_neighbors;
    for &node in &nodes[1..] {
        let neighbors: BTreeSet<_> = store.neighbors(node)?.into_iter().map(|(n, _)| n).collect();
        result = result.intersection(&neighbors).copied().collect();
    }

    Ok(result.into_iter().collect())
}

/// Default `GraphStore::strongest_path`: see the trait method for the bounds.
pub(crate) fn strongest_path_in<A: Adjacency + ?Sized>(
    store: &A,
    start: NodeId,
    end: NodeId,
) -> Result<Option<Vec<NodeId>>, KremisError> {
    if !store.contains_node(start)? || !store.contains_node(end)? {
        return Ok(None);
    }

    if start == end {
        return Ok(Some(vec![start]));
    }

    let mut best_path: Option<Vec<NodeId>> = None;
    let mut best_weight: i64 = i64::MIN;
    let mut visited = BTreeSet::new();
    let mut current_path = vec![start];
    let mut visit_budget = crate::primitives::MAX_VISIT_COUNT;
    visited.insert(start);

    dfs_strongest_path_default(
        store,
        start,
        end,
        0,
        &mut visited,
        &mut current_path,
        0,
        &mut best_path,
        &mut best_weight,
        &mut visit_budget,
    )?;

    match best_path {
        Some(path) => Ok(Some(path)),
        None => reachable_path_in(store, start, end),
    }
}

/// Exact reachability: the fewest-hop directed path from `start` to `end`, or
/// `None` when no path connects them.
///
/// `strongest_path` falls back to this when its bounded search comes back
/// empty. That search answers "which path is strongest"; it cannot answer "is
/// there a path", because a bound may have stopped it before it reached `end`.
/// Reporting that as absence would certify a path that exists as missing.
///
/// Breadth-first with a visited set: every node is expanded at most once, so
/// the work is bounded by the size of the graph rather than by the number of
/// simple paths. It carries no depth or visit bound on purpose — a bound here
/// would turn "the search stopped" back into "there is no path".
///
/// Callers guarantee that both nodes exist and that `start != end`.
pub(crate) fn reachable_path_in<A: Adjacency + ?Sized>(
    store: &A,
    start: NodeId,
    end: NodeId,
) -> Result<Option<Vec<NodeId>>, KremisError> {
    let mut parent: BTreeMap<NodeId, NodeId> = BTreeMap::new();
    let mut queue = VecDeque::new();
    queue.push_back(start);

    while let Some(current) = queue.pop_front() {
        for (neighbor, _weight) in store.neighbors(current)? {
            // `start` never gets a parent, so the walk back below ends there.
            if neighbor == start || parent.contains_key(&neighbor) {
                continue;
            }
            parent.insert(neighbor, current);

            if neighbor == end {
                let mut path = vec![end];
                let mut node = end;
                while let Some(&previous) = parent.get(&node) {
                    path.push(previous);
                    node = previous;
                }
                path.reverse();
                return Ok(Some(path));
            }

            queue.push_back(neighbor);
        }
    }

    Ok(None)
}

/// DFS helper for the default `strongest_path` implementation.
///
/// Explores simple paths from `current` to `end`, tracking the one with
/// maximum total weight. Works with any `Adjacency` implementor.
///
/// Exploration stops at `MAX_TRAVERSAL_DEPTH` or when `visit_budget` reaches
/// zero, so on dense graphs the paths explored are a subset of all simple paths.
#[allow(clippy::too_many_arguments)]
fn dfs_strongest_path_default<A: Adjacency + ?Sized>(
    store: &A,
    current: NodeId,
    end: NodeId,
    depth: usize,
    visited: &mut BTreeSet<NodeId>,
    current_path: &mut Vec<NodeId>,
    current_weight: i64,
    best_path: &mut Option<Vec<NodeId>>,
    best_weight: &mut i64,
    visit_budget: &mut usize,
) -> Result<(), KremisError> {
    use crate::primitives::MAX_TRAVERSAL_DEPTH;

    if depth >= MAX_TRAVERSAL_DEPTH || *visit_budget == 0 {
        return Ok(());
    }

    for (neighbor, weight) in store.neighbors(current)? {
        *visit_budget = visit_budget.saturating_sub(1);
        if *visit_budget == 0 {
            return Ok(());
        }

        let w = weight.value().max(0);
        let new_weight = current_weight.saturating_add(w);

        if neighbor == end {
            if new_weight > *best_weight {
                let mut path = current_path.clone();
                path.push(end);
                *best_path = Some(path);
                *best_weight = new_weight;
            }
            continue;
        }

        if visited.contains(&neighbor) {
            continue;
        }

        visited.insert(neighbor);
        current_path.push(neighbor);
        dfs_strongest_path_default(
            store,
            neighbor,
            end,
            depth.saturating_add(1),
            visited,
            current_path,
            new_weight,
            best_path,
            best_weight,
            visit_budget,
        )?;
        current_path.pop();
        visited.remove(&neighbor);
    }

    Ok(())
}

// =============================================================================
// GRAPH IMPLEMENTATION
// =============================================================================

/// The main Graph structure.
///
/// Uses `BTreeMap` exclusively for deterministic ordering.
/// No `HashMap` allowed.
#[derive(Debug, Clone, Default)]
pub struct Graph {
    /// Node storage: NodeId -> Node
    nodes: BTreeMap<NodeId, Node>,

    /// Adjacency list: from_node -> (to_node -> weight)
    edges: BTreeMap<NodeId, BTreeMap<NodeId, EdgeWeight>>,

    /// Reverse lookup: EntityId -> NodeId
    entity_index: BTreeMap<EntityId, NodeId>,

    /// Node properties: NodeId -> Attribute -> [Values]
    /// Stores the full signal data (attribute, value) for each node.
    properties: BTreeMap<NodeId, BTreeMap<Attribute, Vec<Value>>>,

    /// Next available NodeId
    next_node_id: u64,
}

impl Graph {
    /// Create a new empty graph.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Reconstruct a graph from a canonical representation, preserving original NodeIds.
    #[must_use]
    pub fn from_canonical(canonical: &crate::export::CanonicalGraph) -> Self {
        let (graph, _diag) = Self::from_canonical_validated(canonical);
        graph
    }

    /// Load from canonical format, returning diagnostics about discarded data.
    pub fn from_canonical_validated(
        canonical: &crate::export::CanonicalGraph,
    ) -> (Self, LoadDiagnostics) {
        let mut graph = Self {
            next_node_id: canonical.next_node_id,
            ..Self::default()
        };
        let mut diag = LoadDiagnostics::default();

        for cn in &canonical.nodes {
            let node_id = NodeId(cn.id);
            let entity = EntityId(cn.entity);
            let node = Node::new(node_id, entity);
            graph.nodes.insert(node_id, node);
            graph.entity_index.insert(entity, node_id);
        }

        // Guard: next_node_id must be strictly above all imported node IDs.
        // A crafted canonical with next_node_id below the maximum imported ID
        // would cause future insert_node calls to collide with existing nodes
        // and corrupt the graph state.
        if let Some(max_id) = graph.nodes.keys().map(|n| n.0).max()
            && graph.next_node_id <= max_id
        {
            graph.next_node_id = max_id.saturating_add(1);
        }

        for ce in &canonical.edges {
            let from = NodeId(ce.from);
            let to = NodeId(ce.to);
            if graph.nodes.contains_key(&from) && graph.nodes.contains_key(&to) {
                graph
                    .edges
                    .entry(from)
                    .or_default()
                    .insert(to, EdgeWeight::new(ce.weight));
            } else {
                diag.dangling_edges += 1;
            }
        }

        for cp in &canonical.properties {
            let node_id = NodeId(cp.node_id);
            if graph.nodes.contains_key(&node_id) {
                let _ = graph.store_property(
                    node_id,
                    Attribute::new(&cp.attribute),
                    Value::new(&cp.value),
                );
            } else {
                diag.dangling_properties += 1;
            }
        }

        (graph, diag)
    }

    /// Get all nodes in deterministic order.
    pub fn nodes(&self) -> impl Iterator<Item = &Node> {
        self.nodes.values()
    }

    /// Get all edges in deterministic order.
    pub fn edges(&self) -> impl Iterator<Item = (NodeId, NodeId, EdgeWeight)> + '_ {
        self.edges.iter().flat_map(|(from, targets)| {
            targets
                .iter()
                .map(move |(to, weight)| (*from, *to, *weight))
        })
    }

    /// Get the [`EntityId`] a node stands for — the reverse of the entity index.
    ///
    /// This is the inverse direction of [`GraphStore::get_node_by_entity`]:
    /// given an internal `NodeId` (as carried by an [`Artifact`] path, a
    /// certificate trace, or a canonical export), recover the external entity
    /// it was ingested under. Returns `None` if the node does not exist.
    #[must_use]
    pub fn entity_of(&self, id: NodeId) -> Option<EntityId> {
        self.nodes.get(&id).map(|node| node.entity)
    }

    /// Get every `(entity, node)` pair, ordered by [`EntityId`].
    ///
    /// The order comes from the `BTreeMap` entity index, so it is deterministic
    /// across runs and platforms (Law 1).
    pub fn entities(&self) -> impl Iterator<Item = (EntityId, NodeId)> + '_ {
        self.entity_index
            .iter()
            .map(|(entity, node)| (*entity, *node))
    }

    /// Get the next node ID that would be assigned.
    #[must_use]
    pub fn next_node_id(&self) -> u64 {
        self.next_node_id
    }

    /// Check if the graph contains a node (internal, non-Result version).
    #[must_use]
    pub fn contains_node_internal(&self, id: NodeId) -> bool {
        self.nodes.contains_key(&id)
    }

    /// Check if the graph contains an edge.
    #[must_use]
    pub fn contains_edge(&self, from: NodeId, to: NodeId) -> bool {
        self.edges
            .get(&from)
            .is_some_and(|targets| targets.contains_key(&to))
    }

    /// Get neighbors (internal, iterator version for efficiency in algorithms).
    pub fn neighbors_internal(
        &self,
        node: NodeId,
    ) -> impl Iterator<Item = (NodeId, EdgeWeight)> + '_ {
        self.edges
            .get(&node)
            .into_iter()
            .flat_map(|targets| targets.iter().map(|(k, v)| (*k, *v)))
    }

    /// Get edge weight (internal, non-Result version).
    #[must_use]
    pub fn get_edge_internal(&self, from: NodeId, to: NodeId) -> Option<EdgeWeight> {
        self.edges.get(&from)?.get(&to).copied()
    }

    /// Import a node with its original NodeId (for export/import operations).
    ///
    /// # M3 Fix
    ///
    /// This method is used when rebuilding a graph from persistent storage
    /// for export purposes. It preserves the original NodeId instead of
    /// assigning a new one.
    pub fn import_node(&mut self, node: Node) {
        // Update next_node_id if necessary
        if node.id.0 >= self.next_node_id {
            self.next_node_id = node.id.0.saturating_add(1);
        }
        self.entity_index.insert(node.entity, node.id);
        self.nodes.insert(node.id, node);
    }
}

impl GraphStore for Graph {
    fn insert_node(&mut self, entity: EntityId) -> Result<NodeId, KremisError> {
        // Return existing node if entity already mapped
        if let Some(&node_id) = self.entity_index.get(&entity) {
            return Ok(node_id);
        }

        // Create new node
        let node_id = NodeId(self.next_node_id);
        self.next_node_id = self.next_node_id.saturating_add(1);

        let node = Node::new(node_id, entity);
        self.nodes.insert(node_id, node);
        self.entity_index.insert(entity, node_id);

        Ok(node_id)
    }

    fn insert_edge(
        &mut self,
        from: NodeId,
        to: NodeId,
        weight: EdgeWeight,
    ) -> Result<(), KremisError> {
        if !self.nodes.contains_key(&from) || !self.nodes.contains_key(&to) {
            return Ok(());
        }
        self.edges.entry(from).or_default().insert(to, weight);
        Ok(())
    }

    fn increment_edge(&mut self, from: NodeId, to: NodeId) -> Result<(), KremisError> {
        // Silent no-op when either node is missing — consistent with insert_edge semantics.
        if !self.nodes.contains_key(&from) || !self.nodes.contains_key(&to) {
            return Ok(());
        }
        let targets = self.edges.entry(from).or_default();
        let current = targets.get(&to).copied().unwrap_or(EdgeWeight::new(0));
        targets.insert(to, current.increment());
        Ok(())
    }

    fn decrement_edge(&mut self, from: NodeId, to: NodeId) -> Result<(), KremisError> {
        let current = self
            .get_edge(from, to)?
            .ok_or(KremisError::EdgeNotFound(from, to))?;
        let new_weight = current.decrement();
        self.edges.entry(from).or_default().insert(to, new_weight);
        Ok(())
    }

    fn lookup(&self, id: NodeId) -> Result<Option<Node>, KremisError> {
        Ok(self.nodes.get(&id).cloned())
    }

    fn get_node_by_entity(&self, entity: EntityId) -> Option<NodeId> {
        self.entity_index.get(&entity).copied()
    }

    fn get_edge(&self, from: NodeId, to: NodeId) -> Result<Option<EdgeWeight>, KremisError> {
        Ok(self
            .edges
            .get(&from)
            .and_then(|targets| targets.get(&to).copied()))
    }

    fn neighbors(&self, node: NodeId) -> Result<Vec<(NodeId, EdgeWeight)>, KremisError> {
        Ok(self
            .edges
            .get(&node)
            .into_iter()
            .flat_map(|targets| targets.iter().map(|(k, v)| (*k, *v)))
            .collect())
    }

    fn contains_node(&self, id: NodeId) -> Result<bool, KremisError> {
        Ok(self.nodes.contains_key(&id))
    }

    fn traverse(&self, start: NodeId, depth: usize) -> Result<Option<Artifact>, KremisError> {
        let depth = depth.min(crate::primitives::MAX_TRAVERSAL_DEPTH);
        if !self.contains_node_internal(start) {
            return Ok(None);
        }

        let mut visited = BTreeSet::new();
        let mut queue = VecDeque::new();
        let mut path = Vec::new();
        let mut subgraph_edges = Vec::new();

        queue.push_back((start, 0usize));
        visited.insert(start);

        while let Some((current, current_depth)) = queue.pop_front() {
            path.push(current);

            if current_depth >= depth {
                continue;
            }

            for (neighbor, weight) in self.neighbors_internal(current) {
                subgraph_edges.push((current, neighbor, weight));

                if !visited.contains(&neighbor) {
                    visited.insert(neighbor);
                    queue.push_back((neighbor, current_depth.saturating_add(1)));
                }
            }
        }

        Ok(Some(Artifact::with_subgraph(path, subgraph_edges)))
    }

    fn traverse_filtered(
        &self,
        start: NodeId,
        depth: usize,
        min_weight: EdgeWeight,
    ) -> Result<Option<Artifact>, KremisError> {
        let depth = depth.min(crate::primitives::MAX_TRAVERSAL_DEPTH);
        if !self.contains_node_internal(start) {
            return Ok(None);
        }

        let mut visited = BTreeSet::new();
        let mut queue = VecDeque::new();
        let mut path = Vec::new();
        let mut subgraph_edges = Vec::new();

        queue.push_back((start, 0usize));
        visited.insert(start);

        while let Some((current, current_depth)) = queue.pop_front() {
            path.push(current);

            if current_depth >= depth {
                continue;
            }

            for (neighbor, weight) in self.neighbors_internal(current) {
                // Filter by minimum weight
                if weight.value() >= min_weight.value() {
                    subgraph_edges.push((current, neighbor, weight));

                    if !visited.contains(&neighbor) {
                        visited.insert(neighbor);
                        queue.push_back((neighbor, current_depth.saturating_add(1)));
                    }
                }
            }
        }

        Ok(Some(Artifact::with_subgraph(path, subgraph_edges)))
    }

    fn intersect(&self, nodes: &[NodeId]) -> Result<Vec<NodeId>, KremisError> {
        if nodes.is_empty() {
            return Ok(Vec::new());
        }

        // Get neighbors of first node
        let first_neighbors: BTreeSet<_> =
            self.neighbors_internal(nodes[0]).map(|(n, _)| n).collect();

        if first_neighbors.is_empty() {
            return Ok(Vec::new());
        }

        // Intersect with neighbors of remaining nodes
        let mut result = first_neighbors;
        for &node in &nodes[1..] {
            let neighbors: BTreeSet<_> = self.neighbors_internal(node).map(|(n, _)| n).collect();
            result = result.intersection(&neighbors).copied().collect();
        }

        Ok(result.into_iter().collect())
    }

    fn strongest_path(
        &self,
        start: NodeId,
        end: NodeId,
    ) -> Result<Option<Vec<NodeId>>, KremisError> {
        if !self.contains_node_internal(start) || !self.contains_node_internal(end) {
            return Ok(None);
        }

        if start == end {
            return Ok(Some(vec![start]));
        }

        // DFS with backtracking: explore all simple paths, keep the one with
        // maximum total weight.  Correct for all graph topologies (including
        // cycles).  Bounded by MAX_TRAVERSAL_DEPTH and MAX_VISIT_COUNT to
        // prevent DoS.
        let mut best_path: Option<Vec<NodeId>> = None;
        let mut best_weight: i64 = i64::MIN;
        let mut visited = BTreeSet::new();
        let mut current_path = vec![start];
        let mut visit_budget = crate::primitives::MAX_VISIT_COUNT;
        visited.insert(start);

        self.dfs_strongest_path(
            start,
            end,
            0,
            &mut visited,
            &mut current_path,
            0,
            &mut best_path,
            &mut best_weight,
            &mut visit_budget,
        );

        // An empty result from the bounded search is not yet an absence: see
        // `reachable_path_in`.
        match best_path {
            Some(path) => Ok(Some(path)),
            None => reachable_path_in(&Store(self), start, end),
        }
    }

    fn node_count(&self) -> Result<usize, KremisError> {
        Ok(self.nodes.len())
    }

    fn edge_count(&self) -> Result<usize, KremisError> {
        Ok(self.edges.values().map(BTreeMap::len).sum())
    }

    fn store_property(
        &mut self,
        node: NodeId,
        attribute: Attribute,
        value: Value,
    ) -> Result<(), KremisError> {
        use crate::primitives::MAX_PROPERTIES_PER_NODE;

        if !self.nodes.contains_key(&node) {
            return Err(KremisError::NodeNotFound(node));
        }

        // Set semantics: an already-stored pair is idempotent and never grows
        // the node, so it is allowed even when the node is at its cap.
        let already_present = self
            .properties
            .get(&node)
            .and_then(|attrs| attrs.get(&attribute))
            .is_some_and(|values| values.contains(&value));
        if already_present {
            return Ok(());
        }

        // Bound the number of distinct properties per node (DoS guard). Counted
        // before any mutation so a rejection leaves the node untouched.
        let current = self
            .properties
            .get(&node)
            .map_or(0, |attrs| attrs.values().map(Vec::len).sum());
        if current >= MAX_PROPERTIES_PER_NODE {
            return Err(KremisError::PropertyLimitExceeded(
                node,
                MAX_PROPERTIES_PER_NODE,
            ));
        }

        self.properties
            .entry(node)
            .or_default()
            .entry(attribute)
            .or_default()
            .push(value);
        Ok(())
    }

    fn get_properties(&self, node: NodeId) -> Result<Vec<(Attribute, Value)>, KremisError> {
        if !self.nodes.contains_key(&node) {
            return Err(KremisError::NodeNotFound(node));
        }
        let mut result = Vec::new();
        if let Some(attrs) = self.properties.get(&node) {
            for (attr, values) in attrs {
                for value in values {
                    result.push((attr.clone(), value.clone()));
                }
            }
        }
        Ok(result)
    }
}

// =============================================================================
// ADDITIONAL TRAVERSAL METHODS
// =============================================================================

impl Graph {
    /// Depth-first traversal from a starting node.
    ///
    /// DFS is an alternative to BFS
    /// with deterministic ordering via BTreeMap.
    pub fn traverse_dfs(&self, start: NodeId, depth: usize) -> Option<Artifact> {
        use crate::primitives::MAX_TRAVERSAL_DEPTH;

        if !self.contains_node_internal(start) {
            return None;
        }

        // Enforce computational bound
        let bounded_depth = depth.min(MAX_TRAVERSAL_DEPTH);

        let mut visited = BTreeSet::new();
        let mut path = Vec::new();
        let mut subgraph_edges = Vec::new();

        self.dfs_recursive(
            start,
            0,
            bounded_depth,
            &mut visited,
            &mut path,
            &mut subgraph_edges,
        );

        Some(Artifact::with_subgraph(path, subgraph_edges))
    }

    /// Recursive DFS helper.
    fn dfs_recursive(
        &self,
        current: NodeId,
        current_depth: usize,
        max_depth: usize,
        visited: &mut BTreeSet<NodeId>,
        path: &mut Vec<NodeId>,
        subgraph_edges: &mut Vec<(NodeId, NodeId, EdgeWeight)>,
    ) {
        if visited.contains(&current) || current_depth > max_depth {
            return;
        }

        visited.insert(current);
        path.push(current);

        if current_depth < max_depth {
            for (neighbor, weight) in self.neighbors_internal(current) {
                subgraph_edges.push((current, neighbor, weight));

                if !visited.contains(&neighbor) {
                    self.dfs_recursive(
                        neighbor,
                        current_depth.saturating_add(1),
                        max_depth,
                        visited,
                        path,
                        subgraph_edges,
                    );
                }
            }
        }
    }

    /// DFS helper for strongest_path: explores simple paths from `current` to
    /// `end`, tracking the one with maximum total weight. Exploration stops at
    /// `MAX_TRAVERSAL_DEPTH` or when `visit_budget` reaches zero.
    #[allow(clippy::too_many_arguments)]
    fn dfs_strongest_path(
        &self,
        current: NodeId,
        end: NodeId,
        depth: usize,
        visited: &mut BTreeSet<NodeId>,
        current_path: &mut Vec<NodeId>,
        current_weight: i64,
        best_path: &mut Option<Vec<NodeId>>,
        best_weight: &mut i64,
        visit_budget: &mut usize,
    ) {
        use crate::primitives::MAX_TRAVERSAL_DEPTH;

        if depth >= MAX_TRAVERSAL_DEPTH || *visit_budget == 0 {
            return;
        }

        for (neighbor, weight) in self.neighbors_internal(current) {
            *visit_budget = visit_budget.saturating_sub(1);
            if *visit_budget == 0 {
                return;
            }

            let w = weight.value().max(0);
            let new_weight = current_weight.saturating_add(w);

            if neighbor == end {
                if new_weight > *best_weight {
                    let mut path = current_path.clone();
                    path.push(end);
                    *best_path = Some(path);
                    *best_weight = new_weight;
                }
                continue;
            }

            if visited.contains(&neighbor) {
                continue;
            }

            visited.insert(neighbor);
            current_path.push(neighbor);
            self.dfs_strongest_path(
                neighbor,
                end,
                depth.saturating_add(1),
                visited,
                current_path,
                new_weight,
                best_path,
                best_weight,
                visit_budget,
            );
            current_path.pop();
            visited.remove(&neighbor);
        }
    }
}

// =============================================================================
// SERIALIZATION SUPPORT
// =============================================================================

use serde::{Deserialize, Serialize};

/// Diagnostics returned when loading a graph from a serialized representation.
/// Counts items silently discarded because they reference non-existent nodes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LoadDiagnostics {
    /// Edges dropped because one of their endpoints was not in the payload.
    pub dangling_edges: usize,
    /// Properties dropped because the node they belong to was not in the payload.
    pub dangling_properties: usize,
}

/// Serializable representation of the graph for persistence.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SerializableGraph {
    /// Every node in the graph, in deterministic order.
    pub nodes: Vec<Node>,
    /// Edges as `(source, target, weight)` triples.
    pub edges: Vec<(NodeId, NodeId, EdgeWeight)>,
    /// The identifier the next inserted node will receive.
    pub next_node_id: u64,
    /// Properties as `(node id, key, value)` triples. Absent in older payloads,
    /// which deserialise to an empty vector rather than failing.
    #[serde(default)]
    pub properties: Vec<(u64, String, String)>,
}

impl From<&Graph> for SerializableGraph {
    fn from(graph: &Graph) -> Self {
        let mut properties = Vec::new();
        for node in graph.nodes.values() {
            if let Ok(props) = graph.get_properties(node.id) {
                for (attr, val) in props {
                    properties.push((
                        node.id.0,
                        attr.as_str().to_string(),
                        val.as_str().to_string(),
                    ));
                }
            }
        }
        Self {
            nodes: graph.nodes.values().cloned().collect(),
            edges: graph.edges().collect(),
            next_node_id: graph.next_node_id,
            properties,
        }
    }
}

impl Graph {
    /// Load from a serializable representation, returning diagnostics about
    /// any edges or properties discarded because they reference missing nodes.
    pub fn from_serializable(sg: SerializableGraph) -> (Self, LoadDiagnostics) {
        let mut graph = Graph::new();
        let mut diag = LoadDiagnostics::default();
        graph.next_node_id = sg.next_node_id;

        for node in sg.nodes {
            graph.nodes.insert(node.id, node.clone());
            graph.entity_index.insert(node.entity, node.id);
        }

        // Guard: next_node_id must be strictly above all imported node IDs.
        // Same guard as from_canonical — prevents node ID collision after
        // loading a tampered persistence file.
        if let Some(max_id) = graph.nodes.keys().map(|n| n.0).max()
            && graph.next_node_id <= max_id
        {
            graph.next_node_id = max_id.saturating_add(1);
        }

        for (from, to, weight) in sg.edges {
            if !graph.nodes.contains_key(&from) || !graph.nodes.contains_key(&to) {
                diag.dangling_edges += 1;
            } else {
                let _ = graph.insert_edge(from, to, weight);
            }
        }

        for (node_id, attr, val) in sg.properties {
            if !graph.nodes.contains_key(&NodeId(node_id)) {
                diag.dangling_properties += 1;
            } else {
                let _ =
                    graph.store_property(NodeId(node_id), Attribute::new(&attr), Value::new(&val));
            }
        }

        (graph, diag)
    }
}

impl From<SerializableGraph> for Graph {
    fn from(sg: SerializableGraph) -> Self {
        let (graph, _diag) = Self::from_serializable(sg);
        graph
    }
}

// =============================================================================
// TESTS
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_and_lookup_node() {
        let mut graph = Graph::new();
        let entity = EntityId(42);

        let node_id = graph.insert_node(entity).expect("insert");
        let node = graph.lookup(node_id).expect("lookup");

        assert!(node.is_some());
        assert_eq!(node.map(|n| n.entity), Some(entity));
    }

    #[test]
    fn entity_of_inverts_the_entity_index() {
        let mut graph = Graph::new();
        let node = graph.insert_node(EntityId(42)).expect("insert");

        assert_eq!(graph.get_node_by_entity(EntityId(42)), Some(node));
        assert_eq!(graph.entity_of(node), Some(EntityId(42)));
        assert_eq!(graph.entity_of(NodeId(999)), None);
    }

    #[test]
    fn entities_are_ordered_by_entity_id() {
        let mut graph = Graph::new();
        graph.insert_node(EntityId(7)).expect("insert");
        graph.insert_node(EntityId(3)).expect("insert");

        let pairs: Vec<_> = graph.entities().collect();

        assert_eq!(
            pairs.iter().map(|(e, _)| *e).collect::<Vec<_>>(),
            vec![EntityId(3), EntityId(7)]
        );
        for (entity, node) in pairs {
            assert_eq!(graph.entity_of(node), Some(entity));
        }
    }

    #[test]
    fn entity_of_survives_a_canonical_roundtrip() {
        // The import path is where a consumer loses the entity mapping: it did
        // not perform the ingest, so it never saw the NodeIds being assigned.
        let mut original = Graph::new();
        let node = original.insert_node(EntityId(1234)).expect("insert");

        let canonical = crate::export::CanonicalGraph::from_graph(&original);
        let imported = Graph::from_canonical(&canonical);

        assert_eq!(imported.entity_of(node), Some(EntityId(1234)));
    }

    #[test]
    fn insert_duplicate_entity_returns_same_node() {
        let mut graph = Graph::new();
        let entity = EntityId(42);

        let first = graph.insert_node(entity).expect("insert");
        let second = graph.insert_node(entity).expect("insert");

        assert_eq!(first, second);
        assert_eq!(graph.node_count().expect("count"), 1);
    }

    #[test]
    fn increment_edge_creates_and_increments() {
        let mut graph = Graph::new();
        let a = graph.insert_node(EntityId(1)).expect("insert");
        let b = graph.insert_node(EntityId(2)).expect("insert");

        // First increment creates edge with weight 1
        graph.increment_edge(a, b).expect("increment");
        assert_eq!(graph.get_edge(a, b).expect("get"), Some(EdgeWeight::new(1)));

        // Second increment increases to 2
        graph.increment_edge(a, b).expect("increment");
        assert_eq!(graph.get_edge(a, b).expect("get"), Some(EdgeWeight::new(2)));
    }

    #[test]
    fn decrement_edge_reduces_weight_by_one() {
        let mut graph = Graph::new();
        let a = graph.insert_node(EntityId(1)).expect("insert");
        let b = graph.insert_node(EntityId(2)).expect("insert");

        graph.insert_edge(a, b, EdgeWeight::new(5)).expect("insert");
        graph.decrement_edge(a, b).expect("decrement");
        assert_eq!(graph.get_edge(a, b).expect("get"), Some(EdgeWeight::new(4)));
    }

    #[test]
    fn decrement_edge_floors_at_zero() {
        let mut graph = Graph::new();
        let a = graph.insert_node(EntityId(1)).expect("insert");
        let b = graph.insert_node(EntityId(2)).expect("insert");

        graph.insert_edge(a, b, EdgeWeight::new(1)).expect("insert");
        graph.decrement_edge(a, b).expect("decrement to 0");
        assert_eq!(graph.get_edge(a, b).expect("get"), Some(EdgeWeight::new(0)));

        // Further decrements stay at 0
        graph.decrement_edge(a, b).expect("decrement at 0");
        assert_eq!(graph.get_edge(a, b).expect("get"), Some(EdgeWeight::new(0)));
    }

    #[test]
    fn decrement_edge_nonexistent_returns_error() {
        let mut graph = Graph::new();
        let a = graph.insert_node(EntityId(1)).expect("insert");
        let b = graph.insert_node(EntityId(2)).expect("insert");

        let result = graph.decrement_edge(a, b);
        assert!(matches!(result, Err(KremisError::EdgeNotFound(_, _))));
    }

    #[test]
    fn decrement_edge_then_increment_roundtrip() {
        let mut graph = Graph::new();
        let a = graph.insert_node(EntityId(1)).expect("insert");
        let b = graph.insert_node(EntityId(2)).expect("insert");

        graph.insert_edge(a, b, EdgeWeight::new(3)).expect("insert");
        graph.decrement_edge(a, b).expect("decrement");
        graph.increment_edge(a, b).expect("increment");
        assert_eq!(graph.get_edge(a, b).expect("get"), Some(EdgeWeight::new(3)));
    }

    #[test]
    fn neighbors_in_deterministic_order() {
        let mut graph = Graph::new();
        let a = graph.insert_node(EntityId(1)).expect("insert");
        let b = graph.insert_node(EntityId(2)).expect("insert");
        let c = graph.insert_node(EntityId(3)).expect("insert");

        // Insert edges in non-sorted order
        graph.insert_edge(a, c, EdgeWeight::new(1)).expect("insert");
        graph.insert_edge(a, b, EdgeWeight::new(2)).expect("insert");

        let neighbors: Vec<_> = graph
            .neighbors(a)
            .expect("neighbors")
            .into_iter()
            .map(|(n, _)| n)
            .collect();

        // Should be sorted by NodeId
        assert_eq!(neighbors, vec![b, c]);
    }

    #[test]
    fn traverse_respects_depth() {
        let mut graph = Graph::new();
        let a = graph.insert_node(EntityId(1)).expect("insert");
        let b = graph.insert_node(EntityId(2)).expect("insert");
        let c = graph.insert_node(EntityId(3)).expect("insert");

        graph.insert_edge(a, b, EdgeWeight::new(1)).expect("insert");
        graph.insert_edge(b, c, EdgeWeight::new(1)).expect("insert");

        // Depth 1: should reach a and b
        let artifact = graph.traverse(a, 1).expect("traverse");
        assert!(artifact.is_some());

        let path = artifact.as_ref().map(|a| &a.path);
        assert!(path.is_some());
        assert!(path.map(|p| p.contains(&a)).unwrap_or(false));
        assert!(path.map(|p| p.contains(&b)).unwrap_or(false));
    }

    #[test]
    fn traverse_missing_node_returns_none() {
        let graph = Graph::new();
        let result = graph.traverse(NodeId(999), 5).expect("traverse");
        assert!(result.is_none());
    }

    #[test]
    fn strongest_path_finds_route() {
        let mut graph = Graph::new();
        let a = graph.insert_node(EntityId(1)).expect("insert");
        let b = graph.insert_node(EntityId(2)).expect("insert");
        let c = graph.insert_node(EntityId(3)).expect("insert");

        graph
            .insert_edge(a, b, EdgeWeight::new(10))
            .expect("insert");
        graph
            .insert_edge(b, c, EdgeWeight::new(10))
            .expect("insert");

        let path = graph.strongest_path(a, c).expect("path");
        assert_eq!(path, Some(vec![a, b, c]));
    }

    #[test]
    fn strongest_path_prefers_stronger_multihop() {
        // Direct weak edge (3->4, w=1) must lose to stronger multi-hop (3->5->4, w=50+50).
        let mut graph = Graph::new();
        let n3 = graph.insert_node(EntityId(3)).expect("insert");
        let n4 = graph.insert_node(EntityId(4)).expect("insert");
        let n5 = graph.insert_node(EntityId(5)).expect("insert");

        graph.insert_edge(n3, n4, EdgeWeight::new(1)).expect("edge");
        graph
            .insert_edge(n3, n5, EdgeWeight::new(50))
            .expect("edge");
        graph
            .insert_edge(n5, n4, EdgeWeight::new(50))
            .expect("edge");

        let path = graph.strongest_path(n3, n4).expect("path");
        assert_eq!(path, Some(vec![n3, n5, n4]));
    }

    #[test]
    fn strongest_path_prefers_indirect_stronger_route() {
        // Codex reproduction: 2->3=2, 2->4=1, 3->5=1, 4->5=10.
        // Direct-ish path [2,3,5] has weight 3; indirect [2,4,5] has weight 11.
        let mut graph = Graph::new();
        let n2 = graph.insert_node(EntityId(2)).expect("insert");
        let n3 = graph.insert_node(EntityId(3)).expect("insert");
        let n4 = graph.insert_node(EntityId(4)).expect("insert");
        let n5 = graph.insert_node(EntityId(5)).expect("insert");

        graph.insert_edge(n2, n3, EdgeWeight::new(2)).expect("edge");
        graph.insert_edge(n2, n4, EdgeWeight::new(1)).expect("edge");
        graph.insert_edge(n3, n5, EdgeWeight::new(1)).expect("edge");
        graph
            .insert_edge(n4, n5, EdgeWeight::new(10))
            .expect("edge");

        let path = graph.strongest_path(n2, n5).expect("path");
        assert_eq!(path, Some(vec![n2, n4, n5]));
    }

    #[test]
    fn strongest_path_dense_graph_completes() {
        // K_20 complete graph: without a visit budget this would explore ~20! paths.
        // With the budget it returns a best-effort path almost instantly.
        let mut graph = Graph::new();
        let mut nodes = Vec::new();
        for i in 0..20 {
            nodes.push(graph.insert_node(EntityId(i)).expect("insert"));
        }
        for (i, &a) in nodes.iter().enumerate() {
            for &b in &nodes[i + 1..] {
                graph.insert_edge(a, b, EdgeWeight::new(1)).expect("edge");
            }
        }
        let start = *nodes.first().expect("non-empty");
        let end = *nodes.last().expect("non-empty");
        let path = graph.strongest_path(start, end).expect("should not error");
        let p = path.expect("should find a path");
        assert_eq!(*p.first().expect("non-empty"), start);
        assert_eq!(*p.last().expect("non-empty"), end);
    }

    #[test]
    fn strongest_path_reaches_past_the_depth_bound() {
        // One chain, one edge longer than the depth bound. The bounded search
        // cannot reach its end; the path exists and must not be reported absent.
        let mut graph = Graph::new();
        let len = crate::primitives::MAX_TRAVERSAL_DEPTH + 2;
        let mut nodes = Vec::new();
        for i in 0..len as u64 {
            nodes.push(graph.insert_node(EntityId(i)).expect("insert"));
        }
        for pair in nodes.windows(2) {
            graph
                .insert_edge(pair[0], pair[1], EdgeWeight::new(1))
                .expect("edge");
        }
        let first = *nodes.first().expect("non-empty");
        let last = *nodes.last().expect("non-empty");

        assert_eq!(
            graph.strongest_path(first, last).expect("path"),
            Some(nodes.clone())
        );
        // Edges are one-way: the reverse has no path at any length.
        assert_eq!(graph.strongest_path(last, first).expect("path"), None);
    }

    #[test]
    fn strongest_path_reaches_past_the_visit_budget() {
        // A directed clique sits on the lower node ids, so the bounded search
        // enters it first and spends the whole visit budget there, before it
        // ever tries the two-edge route start -> mid -> end.
        let mut graph = Graph::new();
        let mut clique = Vec::new();
        for i in 0..12 {
            clique.push(graph.insert_node(EntityId(i)).expect("insert"));
        }
        for &a in &clique {
            for &b in &clique {
                if a != b {
                    graph.insert_edge(a, b, EdgeWeight::new(1)).expect("edge");
                }
            }
        }
        let start = graph.insert_node(EntityId(100)).expect("insert");
        let mid = graph.insert_node(EntityId(101)).expect("insert");
        let end = graph.insert_node(EntityId(102)).expect("insert");
        let island = graph.insert_node(EntityId(103)).expect("insert");
        let entry = *clique.first().expect("non-empty");
        graph
            .insert_edge(start, entry, EdgeWeight::new(1))
            .expect("edge");
        graph
            .insert_edge(start, mid, EdgeWeight::new(1))
            .expect("edge");
        graph
            .insert_edge(mid, end, EdgeWeight::new(1))
            .expect("edge");

        assert_eq!(
            graph.strongest_path(start, end).expect("path"),
            Some(vec![start, mid, end])
        );
        // Nothing points at `island`: absent, and still reported absent when
        // the budget runs out first.
        assert_eq!(graph.strongest_path(start, island).expect("path"), None);
    }

    #[test]
    fn intersect_finds_common_neighbors() {
        let mut graph = Graph::new();
        let a = graph.insert_node(EntityId(1)).expect("insert");
        let b = graph.insert_node(EntityId(2)).expect("insert");
        let common = graph.insert_node(EntityId(100)).expect("insert");

        graph
            .insert_edge(a, common, EdgeWeight::new(1))
            .expect("insert");
        graph
            .insert_edge(b, common, EdgeWeight::new(1))
            .expect("insert");

        let result = graph.intersect(&[a, b]).expect("intersect");
        assert_eq!(result, vec![common]);
    }

    #[test]
    fn serialization_roundtrip() {
        let mut graph = Graph::new();
        let a = graph.insert_node(EntityId(1)).expect("insert");
        let b = graph.insert_node(EntityId(2)).expect("insert");
        graph.insert_edge(a, b, EdgeWeight::new(5)).expect("insert");

        let serializable = SerializableGraph::from(&graph);
        let restored = Graph::from(serializable);

        assert_eq!(
            graph.node_count().expect("count"),
            restored.node_count().expect("count")
        );
        assert_eq!(
            graph.edge_count().expect("count"),
            restored.edge_count().expect("count")
        );
        assert_eq!(
            restored.get_edge(a, b).expect("get"),
            Some(EdgeWeight::new(5))
        );
    }

    #[test]
    fn store_and_get_properties() {
        let mut graph = Graph::new();
        let node = graph.insert_node(EntityId(1)).expect("insert");

        graph
            .store_property(node, Attribute::new("name"), Value::new("Alice"))
            .expect("store");
        graph
            .store_property(node, Attribute::new("age"), Value::new("30"))
            .expect("store");

        let props = graph.get_properties(node).expect("get");
        assert_eq!(props.len(), 2);
        assert!(props.contains(&(Attribute::new("name"), Value::new("Alice"))));
        assert!(props.contains(&(Attribute::new("age"), Value::new("30"))));
    }

    #[test]
    fn store_multiple_values_same_attribute() {
        let mut graph = Graph::new();
        let node = graph.insert_node(EntityId(1)).expect("insert");

        graph
            .store_property(node, Attribute::new("knows"), Value::new("Bob"))
            .expect("store");
        graph
            .store_property(node, Attribute::new("knows"), Value::new("Charlie"))
            .expect("store");

        let props = graph.get_properties(node).expect("get");
        assert_eq!(props.len(), 2);
        assert!(props.contains(&(Attribute::new("knows"), Value::new("Bob"))));
        assert!(props.contains(&(Attribute::new("knows"), Value::new("Charlie"))));
    }

    #[test]
    fn store_property_nonexistent_node_fails() {
        let mut graph = Graph::new();
        let result = graph.store_property(NodeId(999), Attribute::new("name"), Value::new("Test"));
        assert!(result.is_err());
    }

    #[test]
    fn store_property_enforces_per_node_limit() {
        use crate::primitives::MAX_PROPERTIES_PER_NODE;

        let mut graph = Graph::new();
        let node = graph.insert_node(EntityId(1)).expect("insert");

        // Fill the node exactly to its property cap.
        for i in 0..MAX_PROPERTIES_PER_NODE {
            graph
                .store_property(node, Attribute::new("p"), Value::new(i.to_string()))
                .expect("store within limit");
        }

        // One more distinct pair must be rejected.
        let over = graph.store_property(node, Attribute::new("p"), Value::new("overflow"));
        assert!(matches!(
            over,
            Err(KremisError::PropertyLimitExceeded(n, lim))
                if n == node && lim == MAX_PROPERTIES_PER_NODE
        ));

        // Idempotent re-insert of an existing pair stays allowed at the cap.
        graph
            .store_property(node, Attribute::new("p"), Value::new("0"))
            .expect("idempotent re-insert at cap");

        assert_eq!(
            graph.get_properties(node).expect("get").len(),
            MAX_PROPERTIES_PER_NODE
        );
    }

    #[test]
    fn get_properties_nonexistent_node_fails() {
        let graph = Graph::new();
        let result = graph.get_properties(NodeId(999));
        assert!(result.is_err());
    }

    #[test]
    fn get_properties_empty_returns_empty_vec() {
        let mut graph = Graph::new();
        let node = graph.insert_node(EntityId(1)).expect("insert");

        let props = graph.get_properties(node).expect("get");
        assert!(props.is_empty());
    }

    #[test]
    fn insert_edge_ignores_dangling_nodes() {
        let mut graph = Graph::new();
        let node1 = graph.insert_node(EntityId(1)).expect("insert");
        let dangling = NodeId(999);

        // Edge from existing to non-existing: silently ignored
        graph
            .insert_edge(node1, dangling, EdgeWeight::new(5))
            .expect("insert edge");
        assert_eq!(graph.edge_count().expect("count"), 0);

        // Edge from non-existing to existing: silently ignored
        graph
            .insert_edge(dangling, node1, EdgeWeight::new(5))
            .expect("insert edge");
        assert_eq!(graph.edge_count().expect("count"), 0);
    }

    #[test]
    fn increment_edge_ignores_dangling_nodes() {
        let mut graph = Graph::new();
        let node1 = graph.insert_node(EntityId(1)).expect("insert");
        let dangling = NodeId(999);

        // Increment from existing to non-existing: silently ignored, no phantom edge
        graph
            .increment_edge(node1, dangling)
            .expect("increment edge");
        assert_eq!(graph.edge_count().expect("count"), 0);

        // Increment from non-existing to existing: silently ignored, no phantom edge
        graph
            .increment_edge(dangling, node1)
            .expect("increment edge");
        assert_eq!(graph.edge_count().expect("count"), 0);

        // Increment between two non-existing nodes: silently ignored
        graph
            .increment_edge(NodeId(998), dangling)
            .expect("increment edge");
        assert_eq!(graph.edge_count().expect("count"), 0);
    }

    #[test]
    fn serializable_graph_roundtrip_with_properties() {
        let mut graph = Graph::new();
        let a = graph.insert_node(EntityId(1)).expect("insert");
        let b = graph.insert_node(EntityId(2)).expect("insert");
        graph.insert_edge(a, b, EdgeWeight::new(5)).expect("insert");

        graph
            .store_property(a, Attribute::new("name"), Value::new("Alice"))
            .expect("store");
        graph
            .store_property(a, Attribute::new("role"), Value::new("admin"))
            .expect("store");
        graph
            .store_property(b, Attribute::new("name"), Value::new("Bob"))
            .expect("store");

        let serializable = SerializableGraph::from(&graph);
        assert_eq!(serializable.properties.len(), 3);

        let restored = Graph::from(serializable);

        assert_eq!(
            graph.node_count().expect("count"),
            restored.node_count().expect("count")
        );
        assert_eq!(
            graph.edge_count().expect("count"),
            restored.edge_count().expect("count")
        );

        let props_a = restored.get_properties(a).expect("get");
        assert_eq!(props_a.len(), 2);
        assert!(props_a.contains(&(Attribute::new("name"), Value::new("Alice"))));
        assert!(props_a.contains(&(Attribute::new("role"), Value::new("admin"))));

        let props_b = restored.get_properties(b).expect("get");
        assert_eq!(props_b.len(), 1);
        assert!(props_b.contains(&(Attribute::new("name"), Value::new("Bob"))));
    }

    #[test]
    fn from_canonical_clamps_tampered_next_node_id() {
        // A crafted canonical sets next_node_id=0 even though nodes with IDs 0,1,2 exist.
        // from_canonical must clamp it so that subsequent insert_node calls do not collide.
        let canonical = crate::export::CanonicalGraph {
            nodes: vec![
                crate::export::CanonicalNode { id: 0, entity: 100 },
                crate::export::CanonicalNode { id: 1, entity: 101 },
                crate::export::CanonicalNode { id: 2, entity: 102 },
            ],
            edges: vec![],
            next_node_id: 0, // tampered: below all existing node IDs
            properties: vec![],
        };

        let mut graph = Graph::from_canonical(&canonical);

        // next_node_id must have been clamped above the max imported ID (2)
        assert!(
            graph.next_node_id() > 2,
            "next_node_id {} should be > 2",
            graph.next_node_id()
        );

        // A new insert must not collide with any existing node ID
        let new_node = graph.insert_node(EntityId(999)).expect("insert");
        assert!(
            new_node.0 > 2,
            "new node ID {} collides with imported nodes",
            new_node.0
        );
    }

    #[test]
    fn serializable_graph_clamps_tampered_next_node_id() {
        // Same guard as from_canonical but for the file-backend persistence path.
        let sg = SerializableGraph {
            nodes: vec![
                Node::new(NodeId(0), EntityId(100)),
                Node::new(NodeId(1), EntityId(101)),
                Node::new(NodeId(2), EntityId(102)),
            ],
            edges: vec![],
            next_node_id: 0, // tampered: below all existing node IDs
            properties: vec![],
        };

        let mut graph = Graph::from(sg);

        assert!(
            graph.next_node_id() > 2,
            "next_node_id {} should be > 2",
            graph.next_node_id()
        );

        let new_node = graph.insert_node(EntityId(999)).expect("insert");
        assert!(
            new_node.0 > 2,
            "new node ID {} collides with imported nodes",
            new_node.0
        );
    }

    #[test]
    fn from_serializable_reports_dangling_edges() {
        let sg = SerializableGraph {
            nodes: vec![
                Node::new(NodeId(0), EntityId(100)),
                Node::new(NodeId(1), EntityId(101)),
            ],
            edges: vec![
                (NodeId(0), NodeId(1), EdgeWeight::new(5)),   // valid
                (NodeId(0), NodeId(999), EdgeWeight::new(3)), // dangling: node 999 missing
            ],
            next_node_id: 2,
            properties: vec![],
        };

        let (graph, diag) = Graph::from_serializable(sg);
        assert_eq!(graph.edge_count().expect("count"), 1);
        assert_eq!(diag.dangling_edges, 1);
        assert_eq!(diag.dangling_properties, 0);
    }

    #[test]
    fn from_serializable_reports_dangling_properties() {
        let sg = SerializableGraph {
            nodes: vec![Node::new(NodeId(0), EntityId(100))],
            edges: vec![],
            next_node_id: 1,
            properties: vec![
                (0, "name".to_string(), "Alice".to_string()),   // valid
                (999, "role".to_string(), "admin".to_string()), // dangling
            ],
        };

        let (graph, diag) = Graph::from_serializable(sg);
        let props = graph.get_properties(NodeId(0)).expect("get");
        assert_eq!(props.len(), 1);
        assert_eq!(diag.dangling_edges, 0);
        assert_eq!(diag.dangling_properties, 1);
    }

    #[test]
    fn from_canonical_validated_reports_dangling() {
        let canonical = crate::export::CanonicalGraph {
            nodes: vec![
                crate::export::CanonicalNode { id: 0, entity: 100 },
                crate::export::CanonicalNode { id: 1, entity: 101 },
            ],
            edges: vec![
                crate::export::CanonicalEdge {
                    from: 0,
                    to: 1,
                    weight: 5,
                },
                crate::export::CanonicalEdge {
                    from: 0,
                    to: 999,
                    weight: 3,
                },
            ],
            next_node_id: 2,
            properties: vec![crate::export::CanonicalProperty {
                node_id: 888,
                attribute: "x".to_string(),
                value: "y".to_string(),
            }],
        };

        let (graph, diag) = Graph::from_canonical_validated(&canonical);
        assert_eq!(graph.edge_count().expect("count"), 1);
        assert_eq!(diag.dangling_edges, 1);
        assert_eq!(diag.dangling_properties, 1);
    }
}
