//! Benchmarks for the multi-connection registry — the shared hot path that every asset operation
//! and the batcher hit to resolve the active B2 connection.
//!
//! Measures the read path (`active_client`, resolving the client on every request) as the number of
//! simultaneous connections grows, plus insert, switch, and list. Run with
//! `cargo bench --bench connection_registry`.

use criterion::{BenchmarkId, Criterion, black_box, criterion_group, criterion_main};

use bzml::config::B2Config;
use bzml::storage::{B2StorageClient, ConnectionEntry, ConnectionRegistry};

/// Builds a registry pre-populated with `n` distinct connections (no network I/O).
fn registry_with(n: usize) -> (ConnectionRegistry, Vec<String>) {
    let reg = ConnectionRegistry::new();
    let mut ids = Vec::with_capacity(n);
    for i in 0..n {
        let bucket = format!("bench-bucket-{i}");
        let client = B2StorageClient::new(&B2Config {
            key_id: "bench-key".to_string(),
            application_key: "bench-secret".to_string(),
            bucket_name: bucket.clone(),
            endpoint_url: "s3.eu-central-003.backblazeb2.com".to_string(),
            region: "eu-central-003".to_string(),
        })
        .expect("bench client should construct");
        let id = reg.insert(ConnectionEntry {
            id: ConnectionRegistry::id_for_bucket(&bucket),
            bucket_name: bucket,
            endpoint_url: "s3.eu-central-003.backblazeb2.com".to_string(),
            region: "eu-central-003".to_string(),
            client,
        });
        ids.push(id);
    }
    (reg, ids)
}

/// The hot read path: resolving the active client as the connection count scales.
fn bench_active_client_lookup(c: &mut Criterion) {
    let mut group = c.benchmark_group("registry/active_client");
    for n in [1usize, 4, 16, 64] {
        let (reg, _ids) = registry_with(n);
        group.bench_function(BenchmarkId::from_parameter(n), |b| {
            b.iter(|| black_box(reg.active_client()));
        });
    }
    group.finish();
}

/// Switching the active connection by id as the count scales.
fn bench_set_active(c: &mut Criterion) {
    let mut group = c.benchmark_group("registry/set_active");
    for n in [4usize, 16, 64] {
        let (reg, ids) = registry_with(n);
        let first = ids[0].clone();
        let last = ids[n - 1].clone();
        let mut toggle = false;
        group.bench_function(BenchmarkId::from_parameter(n), |b| {
            b.iter(|| {
                toggle = !toggle;
                let target = if toggle { &first } else { &last };
                black_box(reg.set_active(black_box(target)))
            });
        });
    }
    group.finish();
}

/// Listing all connections (used by the sidebar UI) as the count scales.
fn bench_list(c: &mut Criterion) {
    let mut group = c.benchmark_group("registry/list");
    for n in [1usize, 16, 64] {
        let (reg, _ids) = registry_with(n);
        group.bench_function(BenchmarkId::from_parameter(n), |b| {
            b.iter(|| black_box(reg.list()));
        });
    }
    group.finish();
}

/// Inserting a fresh connection into a registry that already holds `n`.
fn bench_insert(c: &mut Criterion) {
    let mut group = c.benchmark_group("registry/insert");
    for n in [0usize, 16, 64] {
        group.bench_function(BenchmarkId::from_parameter(n), |b| {
            b.iter_batched(
                || registry_with(n).0,
                |reg| {
                    let client = B2StorageClient::new(&B2Config {
                        key_id: "bench-key".to_string(),
                        application_key: "bench-secret".to_string(),
                        bucket_name: "new-bucket".to_string(),
                        endpoint_url: "s3.eu-central-003.backblazeb2.com".to_string(),
                        region: "eu-central-003".to_string(),
                    })
                    .expect("client");
                    black_box(reg.insert(ConnectionEntry {
                        id: ConnectionRegistry::id_for_bucket("new-bucket"),
                        bucket_name: "new-bucket".to_string(),
                        endpoint_url: "s3.eu-central-003.backblazeb2.com".to_string(),
                        region: "eu-central-003".to_string(),
                        client,
                    }))
                },
                criterion::BatchSize::SmallInput,
            );
        });
    }
    group.finish();
}

criterion_group!(
    benches,
    bench_active_client_lookup,
    bench_set_active,
    bench_list,
    bench_insert
);
criterion_main!(benches);
