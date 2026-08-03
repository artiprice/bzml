//! # Local Filesystem Asset Store (offline fallback)
//!
//! When no Backblaze B2 bucket is connected, generated and uploaded asset bytes still need somewhere
//! to live so the in-UI viewer and provenance/lineage features work offline. This module provides a
//! small on-disk store keyed by the asset's B2-style key: bytes go to `<root>/blobs/<hashed-key>`
//! and lineage sidecars to `<root>/lineage/<hashed-key>.json`.
//!
//! Keys can contain `/`, so they are hashed to a flat, filesystem-safe filename (with the content
//! type recorded in a tiny companion file so the viewer can serve the right `Content-Type`).

#![forbid(unsafe_code)]

use std::io::Write;
use std::path::{Path, PathBuf};

use crate::util::sha256_hex;

/// A filesystem-backed store for asset bytes and lineage sidecars.
#[derive(Clone)]
pub struct LocalStore {
    blobs_dir: PathBuf,
    lineage_dir: PathBuf,
}

impl LocalStore {
    /// Opens (creating if needed) a local store rooted at `root` (e.g. `data/local_assets`).
    ///
    /// # Errors
    /// Returns an error if the directories cannot be created.
    pub fn open(root: impl AsRef<Path>) -> std::io::Result<Self> {
        let root = root.as_ref();
        let blobs_dir = root.join("blobs");
        let lineage_dir = root.join("lineage");
        std::fs::create_dir_all(&blobs_dir)?;
        std::fs::create_dir_all(&lineage_dir)?;
        Ok(Self {
            blobs_dir,
            lineage_dir,
        })
    }

    /// Flat, filesystem-safe filename for a (possibly slash-containing) asset key.
    fn key_filename(key: &str) -> String {
        sha256_hex(key.as_bytes())
    }

    /// Stores asset bytes and their content type under `key`.
    ///
    /// # Errors
    /// Returns an error on write failure.
    pub fn put_blob(&self, key: &str, bytes: &[u8], content_type: &str) -> std::io::Result<()> {
        let name = Self::key_filename(key);
        let blob_path = self.blobs_dir.join(&name);
        let ct_path = self.blobs_dir.join(format!("{name}.ct"));
        let mut f = std::fs::File::create(&blob_path)?;
        f.write_all(bytes)?;
        std::fs::write(ct_path, content_type.as_bytes())?;
        Ok(())
    }

    /// Retrieves asset bytes and content type for `key`, if present.
    #[must_use]
    pub fn get_blob(&self, key: &str) -> Option<(Vec<u8>, String)> {
        let name = Self::key_filename(key);
        let blob_path = self.blobs_dir.join(&name);
        let bytes = std::fs::read(&blob_path).ok()?;
        let content_type = std::fs::read_to_string(self.blobs_dir.join(format!("{name}.ct")))
            .unwrap_or_else(|_| "application/octet-stream".to_string());
        Some((bytes, content_type))
    }

    /// Returns `true` if a blob for `key` exists locally.
    #[must_use]
    pub fn has_blob(&self, key: &str) -> bool {
        self.blobs_dir.join(Self::key_filename(key)).exists()
    }

    /// Deletes a blob (and its content-type companion) for `key`. Missing files are ignored.
    pub fn delete_blob(&self, key: &str) {
        let name = Self::key_filename(key);
        let _ = std::fs::remove_file(self.blobs_dir.join(&name));
        let _ = std::fs::remove_file(self.blobs_dir.join(format!("{name}.ct")));
    }

    /// Stores a lineage sidecar (raw JSON) for the asset `key`.
    ///
    /// # Errors
    /// Returns an error on write failure.
    pub fn put_lineage(&self, key: &str, json: &str) -> std::io::Result<()> {
        let path = self
            .lineage_dir
            .join(format!("{}.json", Self::key_filename(key)));
        std::fs::write(path, json.as_bytes())
    }

    /// Retrieves the lineage sidecar JSON for the asset `key`, if present.
    #[must_use]
    pub fn get_lineage(&self, key: &str) -> Option<String> {
        let path = self
            .lineage_dir
            .join(format!("{}.json", Self::key_filename(key)));
        std::fs::read_to_string(path).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root() -> PathBuf {
        std::env::temp_dir().join(format!(
            "bzml-localstore-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ))
    }

    #[test]
    fn blob_roundtrip_with_slash_key() {
        let store = LocalStore::open(temp_root()).unwrap();
        let key = "generated/gen_abc_123.png";
        assert!(!store.has_blob(key));

        store.put_blob(key, &[1, 2, 3, 4], "image/png").unwrap();
        assert!(store.has_blob(key));

        let (bytes, ct) = store.get_blob(key).unwrap();
        assert_eq!(bytes, vec![1, 2, 3, 4]);
        assert_eq!(ct, "image/png");

        store.delete_blob(key);
        assert!(!store.has_blob(key));
        assert!(store.get_blob(key).is_none());
    }

    #[test]
    fn lineage_roundtrip() {
        let store = LocalStore::open(temp_root()).unwrap();
        let key = "generated/gen_xyz.png";
        assert!(store.get_lineage(key).is_none());

        let json = r#"{"asset_id":"gen_xyz","transformation_type":"outpainting_16x9"}"#;
        store.put_lineage(key, json).unwrap();
        assert_eq!(store.get_lineage(key).as_deref(), Some(json));
    }

    #[test]
    fn distinct_keys_do_not_collide() {
        let store = LocalStore::open(temp_root()).unwrap();
        store.put_blob("a/b.png", b"aaa", "image/png").unwrap();
        store.put_blob("c/d.png", b"bbb", "image/png").unwrap();
        assert_eq!(store.get_blob("a/b.png").unwrap().0, b"aaa");
        assert_eq!(store.get_blob("c/d.png").unwrap().0, b"bbb");
    }
}
