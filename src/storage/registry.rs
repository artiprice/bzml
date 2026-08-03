//! # Multi-Connection Registry
//!
//! Holds several live Backblaze B2 connections at once, each addressable by a stable connection ID,
//! with one marked *active*. This is what lets the UI connect to several different buckets and work
//! across them concurrently — every HTTP handler and the background batcher read the same registry,
//! so switching the active connection (or operating on a specific one by ID) takes effect
//! immediately and without a restart.
//!
//! ## Design
//! - Backed by a `RwLock<HashMap<ConnectionId, ConnectionEntry>>` plus an `ArcSwap<Option<ConnectionId>>`
//!   pointer for the active connection. Reads (the hot path — every asset op resolves the active
//!   client) are lock-free for the pointer and short-lived read-locks for the map lookup.
//! - Client handles are cheap `Arc`-backed clones, so returning a client by value is inexpensive.
//! - Connection IDs are deterministic (`conn_<sanitized-bucket>`), so reconnecting the same bucket
//!   updates the existing entry rather than creating a duplicate.

#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use arc_swap::ArcSwap;

use crate::storage::B2StorageClient;

/// Stable identifier for a connection (derived from the bucket name).
pub type ConnectionId = String;

/// A single registered connection: the live client plus display metadata.
#[derive(Clone)]
pub struct ConnectionEntry {
    /// Stable id (`conn_<bucket>`).
    pub id: ConnectionId,
    /// Bucket name.
    pub bucket_name: String,
    /// S3 endpoint host (for display / reconnection hints).
    pub endpoint_url: String,
    /// Region (for display).
    pub region: String,
    /// The live, cheaply-cloneable storage client.
    pub client: B2StorageClient,
}

/// Lightweight, serializable view of a connection for the UI (no client handle, no secrets).
#[derive(Debug, Clone, serde::Serialize)]
pub struct ConnectionInfo {
    /// Stable id.
    pub id: ConnectionId,
    /// Bucket name.
    pub bucket_name: String,
    /// S3 endpoint host.
    pub endpoint_url: String,
    /// Region.
    pub region: String,
    /// Whether this is the currently active connection.
    pub active: bool,
}

/// A thread-safe registry of multiple simultaneous B2 connections.
#[derive(Clone)]
pub struct ConnectionRegistry {
    connections: Arc<RwLock<HashMap<ConnectionId, ConnectionEntry>>>,
    active: Arc<ArcSwap<Option<ConnectionId>>>,
}

impl Default for ConnectionRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ConnectionRegistry {
    /// Creates an empty registry (no connections, none active).
    #[must_use]
    pub fn new() -> Self {
        Self {
            connections: Arc::new(RwLock::new(HashMap::new())),
            active: Arc::new(ArcSwap::from_pointee(None)),
        }
    }

    /// Creates a registry seeded with a single initial connection (from `.env`), marked active.
    #[must_use]
    pub fn with_initial(entry: Option<ConnectionEntry>) -> Self {
        let registry = Self::new();
        if let Some(entry) = entry {
            registry.insert(entry);
        }
        registry
    }

    /// Derives the deterministic connection id for a bucket name.
    #[must_use]
    pub fn id_for_bucket(bucket_name: &str) -> ConnectionId {
        let sanitized: String = bucket_name
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        format!("conn_{sanitized}")
    }

    /// Inserts (or replaces) a connection and makes it the active one. Returns its id.
    ///
    /// Reconnecting an already-registered bucket updates its entry in place (same id).
    pub fn insert(&self, entry: ConnectionEntry) -> ConnectionId {
        let id = entry.id.clone();
        if let Ok(mut map) = self.connections.write() {
            map.insert(id.clone(), entry);
        }
        self.active.store(Arc::new(Some(id.clone())));
        id
    }

    /// Returns the active connection's client, or `None` if nothing is connected.
    #[must_use]
    pub fn active_client(&self) -> Option<B2StorageClient> {
        let active = self.active.load();
        let id = (**active).as_ref()?;
        let map = self.connections.read().ok()?;
        map.get(id).map(|e| e.client.clone())
    }

    /// Returns the active connection's id, if any.
    #[must_use]
    pub fn active_id(&self) -> Option<ConnectionId> {
        (**self.active.load()).clone()
    }

    /// Returns the active connection's bucket name, if any.
    #[must_use]
    pub fn active_bucket(&self) -> Option<String> {
        let active = self.active.load();
        let id = (**active).as_ref()?;
        let map = self.connections.read().ok()?;
        map.get(id).map(|e| e.bucket_name.clone())
    }

    /// Returns the client for a specific connection id (regardless of which is active).
    #[must_use]
    pub fn client_by_id(&self, id: &str) -> Option<B2StorageClient> {
        let map = self.connections.read().ok()?;
        map.get(id).map(|e| e.client.clone())
    }

    /// Returns `true` if any connection is registered.
    #[must_use]
    pub fn is_connected(&self) -> bool {
        self.connections
            .read()
            .map(|m| !m.is_empty())
            .unwrap_or(false)
    }

    /// Number of registered connections.
    #[must_use]
    pub fn len(&self) -> usize {
        self.connections.read().map(|m| m.len()).unwrap_or(0)
    }

    /// Whether the registry has no connections.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Marks an existing connection active. Returns `true` if the id was found.
    pub fn set_active(&self, id: &str) -> bool {
        let exists = self
            .connections
            .read()
            .map(|m| m.contains_key(id))
            .unwrap_or(false);
        if exists {
            self.active.store(Arc::new(Some(id.to_string())));
        }
        exists
    }

    /// Removes a connection by id. If it was active, promotes another (arbitrary) one, or clears
    /// the active pointer if none remain. Returns `true` if the id was present.
    pub fn remove(&self, id: &str) -> bool {
        let removed = if let Ok(mut map) = self.connections.write() {
            map.remove(id).is_some()
        } else {
            false
        };
        if !removed {
            return false;
        }
        // Fix up the active pointer if we just removed the active connection.
        let active_is_gone = (**self.active.load()).as_deref() == Some(id);
        if active_is_gone {
            let next = self
                .connections
                .read()
                .ok()
                .and_then(|m| m.keys().next().cloned());
            self.active.store(Arc::new(next));
        }
        true
    }

    /// Returns UI-facing metadata for all connections, sorted by bucket name, with the active one
    /// flagged.
    #[must_use]
    pub fn list(&self) -> Vec<ConnectionInfo> {
        let active = self.active_id();
        let Ok(map) = self.connections.read() else {
            return Vec::new();
        };
        let mut infos: Vec<ConnectionInfo> = map
            .values()
            .map(|e| ConnectionInfo {
                id: e.id.clone(),
                bucket_name: e.bucket_name.clone(),
                endpoint_url: e.endpoint_url.clone(),
                region: e.region.clone(),
                active: active.as_deref() == Some(e.id.as_str()),
            })
            .collect();
        infos.sort_by(|a, b| a.bucket_name.cmp(&b.bucket_name));
        infos
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::B2Config;

    /// Builds a well-formed test client (no network I/O — `B2StorageClient::new` only validates
    /// non-empty creds and constructs the S3 config).
    fn test_client(bucket: &str) -> B2StorageClient {
        B2StorageClient::new(&B2Config {
            key_id: "test-key-id".to_string(),
            application_key: "test-app-key".to_string(),
            bucket_name: bucket.to_string(),
            endpoint_url: "s3.eu-central-003.backblazeb2.com".to_string(),
            region: "eu-central-003".to_string(),
        })
        .expect("test client should construct")
    }

    fn entry(bucket: &str) -> ConnectionEntry {
        ConnectionEntry {
            id: ConnectionRegistry::id_for_bucket(bucket),
            bucket_name: bucket.to_string(),
            endpoint_url: "s3.eu-central-003.backblazeb2.com".to_string(),
            region: "eu-central-003".to_string(),
            client: test_client(bucket),
        }
    }

    #[test]
    fn empty_registry_has_no_active_connection() {
        let reg = ConnectionRegistry::new();
        assert!(!reg.is_connected());
        assert_eq!(reg.len(), 0);
        assert!(reg.active_client().is_none());
        assert!(reg.active_id().is_none());
        assert!(reg.list().is_empty());
    }

    #[test]
    fn id_is_deterministic_and_sanitized() {
        assert_eq!(
            ConnectionRegistry::id_for_bucket("my-bucket"),
            "conn_my-bucket"
        );
        // Dots and other chars are sanitized to underscores.
        assert_eq!(ConnectionRegistry::id_for_bucket("a.b/c"), "conn_a_b_c");
        // Same bucket → same id (so reconnect updates in place).
        assert_eq!(
            ConnectionRegistry::id_for_bucket("bucket-x"),
            ConnectionRegistry::id_for_bucket("bucket-x")
        );
    }

    #[test]
    fn multiple_connections_coexist_and_are_addressable() {
        let reg = ConnectionRegistry::new();
        let id_a = reg.insert(entry("alpha-bucket"));
        let id_b = reg.insert(entry("beta-bucket"));
        let id_c = reg.insert(entry("gamma-bucket"));

        // All three are held simultaneously.
        assert_eq!(reg.len(), 3);
        assert!(reg.client_by_id(&id_a).is_some());
        assert!(reg.client_by_id(&id_b).is_some());
        assert!(reg.client_by_id(&id_c).is_some());

        // Each client reports its own bucket — proving they are distinct live connections.
        assert_eq!(
            reg.client_by_id(&id_a).unwrap().bucket_name(),
            "alpha-bucket"
        );
        assert_eq!(
            reg.client_by_id(&id_b).unwrap().bucket_name(),
            "beta-bucket"
        );
        assert_eq!(
            reg.client_by_id(&id_c).unwrap().bucket_name(),
            "gamma-bucket"
        );

        // The most recently inserted is active.
        assert_eq!(reg.active_id().as_deref(), Some(id_c.as_str()));
        assert_eq!(reg.active_bucket().as_deref(), Some("gamma-bucket"));
    }

    #[test]
    fn switching_active_connection_changes_the_hot_path_client() {
        let reg = ConnectionRegistry::new();
        let id_a = reg.insert(entry("alpha-bucket"));
        let _id_b = reg.insert(entry("beta-bucket"));

        // Active is beta (last inserted); switch to alpha.
        assert_eq!(reg.active_bucket().as_deref(), Some("beta-bucket"));
        assert!(reg.set_active(&id_a));
        assert_eq!(reg.active_id().as_deref(), Some(id_a.as_str()));
        assert_eq!(reg.active_client().unwrap().bucket_name(), "alpha-bucket");

        // Switching to a non-existent id fails and leaves the active pointer unchanged.
        assert!(!reg.set_active("conn_does-not-exist"));
        assert_eq!(reg.active_bucket().as_deref(), Some("alpha-bucket"));
    }

    #[test]
    fn removing_active_promotes_another_connection() {
        let reg = ConnectionRegistry::new();
        let id_a = reg.insert(entry("alpha-bucket"));
        let id_b = reg.insert(entry("beta-bucket"));

        // beta active; remove it → alpha should be promoted automatically.
        assert_eq!(reg.active_id().as_deref(), Some(id_b.as_str()));
        assert!(reg.remove(&id_b));
        assert_eq!(reg.len(), 1);
        assert_eq!(reg.active_id().as_deref(), Some(id_a.as_str()));
        assert_eq!(reg.active_bucket().as_deref(), Some("alpha-bucket"));

        // Removing the last one clears the active pointer.
        assert!(reg.remove(&id_a));
        assert_eq!(reg.len(), 0);
        assert!(reg.active_id().is_none());
        assert!(reg.active_client().is_none());
    }

    #[test]
    fn removing_non_active_keeps_active_intact() {
        let reg = ConnectionRegistry::new();
        let id_a = reg.insert(entry("alpha-bucket"));
        let id_b = reg.insert(entry("beta-bucket")); // active

        assert!(reg.remove(&id_a)); // remove the non-active one
        assert_eq!(reg.active_id().as_deref(), Some(id_b.as_str()));
        assert_eq!(reg.len(), 1);
    }

    #[test]
    fn reconnecting_same_bucket_updates_in_place() {
        let reg = ConnectionRegistry::new();
        reg.insert(entry("shared-bucket"));
        reg.insert(entry("shared-bucket")); // same id → replace, not duplicate
        assert_eq!(reg.len(), 1);
    }

    #[test]
    fn list_flags_active_and_sorts_by_bucket() {
        let reg = ConnectionRegistry::new();
        reg.insert(entry("zeta-bucket"));
        reg.insert(entry("alpha-bucket"));
        let active_id = reg.insert(entry("mid-bucket"));

        let list = reg.list();
        assert_eq!(list.len(), 3);
        // Sorted alphabetically by bucket name.
        assert_eq!(list[0].bucket_name, "alpha-bucket");
        assert_eq!(list[1].bucket_name, "mid-bucket");
        assert_eq!(list[2].bucket_name, "zeta-bucket");
        // Exactly one active, and it's the one we inserted last.
        let active: Vec<&ConnectionInfo> = list.iter().filter(|c| c.active).collect();
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].id, active_id);
    }

    #[test]
    fn with_initial_seeds_active_connection() {
        let reg = ConnectionRegistry::with_initial(Some(entry("boot-bucket")));
        assert!(reg.is_connected());
        assert_eq!(reg.active_bucket().as_deref(), Some("boot-bucket"));

        let empty = ConnectionRegistry::with_initial(None);
        assert!(!empty.is_connected());
    }
}
