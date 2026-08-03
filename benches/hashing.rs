//! Benchmarks for the dependency-free SHA-256 used to checksum uploaded/generated assets.
//!
//! Measures throughput across payload sizes representative of real uploads (from a tiny text file to
//! a multi-megabyte image/video chunk). Run with `cargo bench --bench hashing`.

use criterion::{BenchmarkId, Criterion, Throughput, black_box, criterion_group, criterion_main};

use bzml::util::sha256_hex;

/// Hash throughput across a range of payload sizes.
fn bench_sha256_by_size(c: &mut Criterion) {
    const KB: usize = 1024;
    const MB: usize = 1024 * 1024;

    let mut group = c.benchmark_group("hashing/sha256");

    let sizes = [64usize, KB, 64 * KB, MB, 8 * MB];
    for size in sizes {
        // Deterministic pseudo-random-ish payload (content-dependent avalanche, cheap to build).
        let data: Vec<u8> = (0..size)
            .map(|i| (i.wrapping_mul(31) ^ (i >> 3)) as u8)
            .collect();

        group.throughput(Throughput::Bytes(size as u64));
        group.bench_with_input(BenchmarkId::from_parameter(size), &data, |b, d| {
            b.iter(|| black_box(sha256_hex(black_box(d))));
        });
    }
    group.finish();
}

criterion_group!(benches, bench_sha256_by_size);
criterion_main!(benches);
