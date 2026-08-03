//! Benchmarks for native local image generation — the hot path of the engine's offline generator.
//!
//! Measures the deterministic procedural synthesizer across the transformation kinds (which drive
//! the output resolution) and across prompt lengths. Run with `cargo bench --bench generation`.

use criterion::{BenchmarkId, Criterion, Throughput, black_box, criterion_group, criterion_main};

use bzml::orchestrator::native_ai::generate_native_candle_image;

/// Benchmark generation across the four transformation kinds (each a different output resolution).
fn bench_generation_by_transformation(c: &mut Criterion) {
    let mut group = c.benchmark_group("generation/by_transformation");
    // Fewer samples: each generation renders a full multi-hundred-KB image, so keep it bounded.
    group.sample_size(20);

    let prompt = "a serene alpine lake at dawn with mist over the water";
    let transforms = [
        ("square_768", "custom_remix"),         // 768x768
        ("landscape_16x9", "outpainting_16x9"), // 960x540
        ("portrait_9x16", "outpainting_9x16"),  // 540x960
        ("video_teaser", "video_teaser_5s"),    // 960x540
    ];

    for (label, transform) in transforms {
        // Report throughput in pixels so results are comparable across resolutions.
        let (w, h) = match transform {
            "outpainting_16x9" | "video_teaser_5s" => (960u64, 540u64),
            "outpainting_9x16" => (540, 960),
            _ => (768, 768),
        };
        group.throughput(Throughput::Elements(w * h));
        group.bench_function(BenchmarkId::from_parameter(label), |b| {
            b.iter(|| {
                let out =
                    generate_native_candle_image(black_box(prompt), black_box(transform), None);
                black_box(out.map(|(bytes, _, _)| bytes.len()))
            })
        });
    }
    group.finish();
}

/// Benchmark generation across prompt lengths (seeding cost scales with prompt bytes).
fn bench_generation_by_prompt_length(c: &mut Criterion) {
    let mut group = c.benchmark_group("generation/by_prompt_length");
    group.sample_size(20);

    let lengths = [8usize, 64, 256, 1024];
    for len in lengths {
        let prompt: String = "lo".repeat(len / 2 + 1)[..len].to_string();
        group.bench_with_input(BenchmarkId::from_parameter(len), &prompt, |b, p| {
            b.iter(|| {
                let out =
                    generate_native_candle_image(black_box(p), black_box("outpainting_16x9"), None);
                black_box(out.map(|(bytes, _, _)| bytes.len()))
            })
        });
    }
    group.finish();
}

criterion_group!(
    benches,
    bench_generation_by_transformation,
    bench_generation_by_prompt_length
);
criterion_main!(benches);
