//! # Asset Upload Handler
//!
//! Accepts `multipart/form-data` uploads (documents, images, video, audio, ...) from the UI, stores
//! each file in the connected Backblaze B2 bucket under an `uploads/` prefix, records it in the
//! tiered cache with accurate metadata, and returns the rendered asset card(s) for immediate display.
//!
//! MIME type is resolved by sniffing the leading bytes (`infer`) and falling back to the filename
//! extension (`mime_guess`), so the in-UI viewer classifies each asset correctly regardless of how
//! the browser labelled it.

#![forbid(unsafe_code)]

use std::time::{SystemTime, UNIX_EPOCH};

use axum::extract::{Multipart, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};

use crate::domain::{Asset, AssetId, AssetKind, AssetMetadata};
use crate::server::state::AppState;
use crate::server::views::render_asset_card_partial;

/// Handles one or more uploaded files, returning concatenated asset-card HTML.
///
/// # Errors
/// Returns `503` if no bucket is connected, `400` on a malformed multipart body, or `502` if a B2
/// upload fails.
pub async fn upload_asset_handler(
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> Response {
    let Some(storage) = state.storage() else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            "No Backblaze B2 bucket is connected. Connect a bucket before uploading.",
        )
            .into_response();
    };

    let mut cards_html = String::new();
    let mut uploaded = 0usize;

    loop {
        let field = match multipart.next_field().await {
            Ok(Some(field)) => field,
            Ok(None) => break,
            Err(e) => {
                return (StatusCode::BAD_REQUEST, format!("Malformed upload: {e}")).into_response();
            }
        };

        // Only process file parts (those with a filename).
        let Some(original_name) = field.file_name().map(String::from) else {
            continue;
        };

        let declared_type = field.content_type().map(str::to_string);

        let bytes = match field.bytes().await {
            Ok(b) => b.to_vec(),
            Err(e) => {
                return (
                    StatusCode::BAD_REQUEST,
                    format!("Failed to read uploaded file '{original_name}': {e}"),
                )
                    .into_response();
            }
        };

        if bytes.is_empty() {
            continue;
        }

        let mime_type = resolve_mime(&bytes, &original_name, declared_type.as_deref());
        let kind = AssetKind::from_mime_type(&mime_type);

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let safe_name = sanitize_component(&original_name);
        let asset_key = format!("uploads/{now}_{safe_name}");
        let asset_id_str = format!("upload_{now}_{}", uuid::Uuid::new_v4().simple());

        let asset_id = match AssetId::new(&asset_id_str) {
            Ok(id) => id,
            Err(e) => {
                return (StatusCode::INTERNAL_SERVER_ERROR, format!("Invalid asset id: {e}"))
                    .into_response();
            }
        };

        let checksum = sha256_hex(&bytes);
        let (width, height) = image_dimensions(&bytes, kind);

        let metadata = match AssetMetadata::new(
            width,
            height,
            None,
            mime_type.clone(),
            bytes.len() as u64,
            checksum,
        ) {
            Ok(m) => m,
            Err(e) => {
                return (StatusCode::INTERNAL_SERVER_ERROR, format!("Metadata error: {e}"))
                    .into_response();
            }
        };

        if let Err(e) = storage.upload_object(&asset_key, bytes, &mime_type).await {
            return (
                StatusCode::BAD_GATEWAY,
                format!("Failed to upload '{original_name}' to B2: {e}"),
            )
                .into_response();
        }

        let asset = Asset {
            id: asset_id,
            b2_bucket: storage.bucket_name().to_string(),
            b2_key: asset_key.clone(),
            filename: original_name,
            kind,
            metadata,
            created_at_unix_timestamp: now,
        };

        if let Err(e) = state.cache.insert(asset_key, asset.clone()) {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Uploaded to B2 but failed to record in cache: {e}"),
            )
                .into_response();
        }

        cards_html.push_str(&render_asset_card_partial(&asset));
        uploaded += 1;
    }

    if uploaded == 0 {
        return (StatusCode::BAD_REQUEST, "No files were uploaded.").into_response();
    }

    Html(cards_html).into_response()
}

/// Resolves a MIME type from content sniffing, then filename extension, then the declared type.
fn resolve_mime(bytes: &[u8], filename: &str, declared: Option<&str>) -> String {
    // 1. Content sniffing is the most trustworthy for real media/document bytes.
    if let Some(kind) = infer::get(bytes) {
        return kind.mime_type().to_string();
    }
    // 2. Fall back to the filename extension.
    let guess = mime_guess::from_path(filename).first_raw();
    if let Some(m) = guess {
        return m.to_string();
    }
    // 3. Finally trust the browser-declared type, else a generic binary type.
    declared
        .filter(|d| !d.trim().is_empty() && *d != "application/octet-stream")
        .unwrap_or("application/octet-stream")
        .to_string()
}

/// Extracts pixel dimensions for raster images (best-effort; `None` for non-images or on failure).
fn image_dimensions(bytes: &[u8], kind: AssetKind) -> (Option<u32>, Option<u32>) {
    if kind != AssetKind::Image {
        return (None, None);
    }
    match image::load_from_memory(bytes) {
        Ok(img) => (Some(img.width()), Some(img.height())),
        Err(_) => (None, None),
    }
}

/// Sanitizes a filename into a safe B2 key component (no path separators or control chars).
fn sanitize_component(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '.' | '-' | '_' => c,
            _ => '_',
        })
        .take(120)
        .collect();
    if cleaned.is_empty() {
        "file".to_string()
    } else {
        cleaned
    }
}

/// Computes a lowercase hex SHA-256 of the bytes without pulling in a crypto crate.
///
/// Uses a compact, dependency-free implementation of the FIPS 180-4 SHA-256 algorithm so uploaded
/// assets carry a real 64-hex-character checksum (matching the domain invariant).
fn sha256_hex(data: &[u8]) -> String {
    let mut h: [u32; 8] = [
        0x6a09_e667, 0xbb67_ae85, 0x3c6e_f372, 0xa54f_f53a, 0x510e_527f, 0x9b05_688c, 0x1f83_d9ab,
        0x5be0_cd19,
    ];
    const K: [u32; 64] = [
        0x428a_2f98, 0x7137_4491, 0xb5c0_fbcf, 0xe9b5_dba5, 0x3956_c25b, 0x59f1_11f1, 0x923f_82a4,
        0xab1c_5ed5, 0xd807_aa98, 0x1283_5b01, 0x2431_85be, 0x550c_7dc3, 0x72be_5d74, 0x80de_b1fe,
        0x9bdc_06a7, 0xc19b_f174, 0xe49b_69c1, 0xefbe_4786, 0x0fc1_9dc6, 0x240c_a1cc, 0x2de9_2c6f,
        0x4a74_84aa, 0x5cb0_a9dc, 0x76f9_88da, 0x983e_5152, 0xa831_c66d, 0xb003_27c8, 0xbf59_7fc7,
        0xc6e0_0bf3, 0xd5a7_9147, 0x06ca_6351, 0x1429_2967, 0x27b7_0a85, 0x2e1b_2138, 0x4d2c_6dfc,
        0x5338_0d13, 0x650a_7354, 0x766a_0abb, 0x81c2_c92e, 0x9272_2c85, 0xa2bf_e8a1, 0xa81a_664b,
        0xc24b_8b70, 0xc76c_51a3, 0xd192_e819, 0xd699_0624, 0xf40e_3585, 0x106a_a070, 0x19a4_c116,
        0x1e37_6c08, 0x2748_774c, 0x34b0_bcb5, 0x391c_0cb3, 0x4ed8_aa4a, 0x5b9c_ca4f, 0x682e_6ff3,
        0x748f_82ee, 0x78a5_636f, 0x84c8_7814, 0x8cc7_0208, 0x90be_fffa, 0xa450_6ceb, 0xbef9_a3f7,
        0xc671_78f2,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (i, word) in w.iter_mut().enumerate().take(16) {
            let j = i * 4;
            *word = u32::from_be_bytes([chunk[j], chunk[j + 1], chunk[j + 2], chunk[j + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        let mut f = h[5];
        let mut g = h[6];
        let mut hh = h[7];

        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = String::with_capacity(64);
    for word in h {
        out.push_str(&format!("{word:08x}"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_known_vectors() {
        // NIST test vectors.
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b"The quick brown fox jumps over the lazy dog"),
            "d7a8fbb307d7809469ca9abcb0082e4f8d5651e46d3cdb762d02d0bf37c9e592"
        );
    }

    #[test]
    fn resolve_mime_prefers_content_sniffing() {
        // Minimal PNG signature — infer should recognise it regardless of a wrong filename/ext.
        let png = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0];
        let mime = resolve_mime(&png, "misleading.txt", Some("text/plain"));
        assert_eq!(mime, "image/png");
    }

    #[test]
    fn resolve_mime_falls_back_to_extension() {
        let data = b"col1,col2\n1,2\n";
        let mime = resolve_mime(data, "data.csv", None);
        assert!(mime.starts_with("text/csv"));
    }

    #[test]
    fn sanitize_component_strips_paths() {
        assert_eq!(sanitize_component("../../etc/passwd"), "_________etc_passwd");
        assert_eq!(sanitize_component(""), "file");
    }
}
