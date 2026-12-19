// How fast the app does what it does most: cargo bench --features bench
//
// Each benchmark is named for what the player sees. To compare a change against the code
// before it, save a baseline on each and compare them (scripts/bench_compare.py):
//
//   cargo bench --features bench -- --save-baseline before     # on the old code
//   cargo bench --features bench -- --save-baseline after      # on the new code
//   python3 -I ../scripts/bench_compare.py before after
//
// CI does the same for every push to a task branch (.github/workflows/bench.yml) and fails
// when one gets slower than the threshold.
use criterion::{criterion_group, criterion_main, BatchSize, Criterion};
use poe_tracker_lib::bench::{self, Fixture};
use std::hint::black_box;

fn log(c: &mut Criterion) {
    let f = Fixture::new();
    assert!(f.parse_log() > 100, "the log has lines the app acts on");
    let mut g = c.benchmark_group("log");
    g.bench_function("parse_10k_lines", |b| b.iter(|| black_box(f.parse_log())));
    // the whole handler: parse, apply, save to disk, redraw, as the game writes a session
    let app = tauri::test::mock_app();
    bench::install(app.handle());
    bench::replay(app.handle(), f.session());
    let before = {
        bench::reset(app.handle());
        bench::taken(app.handle())
    };
    bench::replay(app.handle(), f.session());
    assert!(bench::taken(app.handle()) > before, "the session takes points");
    g.bench_function("play_session", |b| {
        b.iter_batched(|| bench::reset(app.handle()), |_| bench::replay(app.handle(), black_box(f.session())), BatchSize::PerIteration)
    });
    g.finish();
}

fn views(c: &mut Criterion) {
    let f = Fixture::new();
    // each view holds what it shows (an empty one is 4 bytes, "null"), or it measures nothing
    for (view, size) in [("corner", f.panel_view()), ("tree", f.tree_section()), ("guide", f.guide_view(false)), ("gems", f.gems_view()), ("items", f.items_view())] {
        assert!(size > 1000, "the {view} view is empty");
    }
    let mut g = c.benchmark_group("view");
    g.bench_function("corner_panel", |b| b.iter(|| black_box(f.panel_view())));
    g.bench_function("tree_section", |b| b.iter(|| black_box(f.tree_section())));
    g.bench_function("guide_section", |b| b.iter(|| black_box(f.guide_view(false))));
    g.bench_function("guide_panel", |b| b.iter(|| black_box(f.guide_view(true))));
    g.bench_function("gems_section", |b| b.iter(|| black_box(f.gems_view())));
    g.bench_function("items_section", |b| b.iter(|| black_box(f.items_view())));
    g.finish();
}

fn build(c: &mut Criterion) {
    let f = Fixture::new();
    let mut g = c.benchmark_group("build");
    g.bench_function("decode", |b| b.iter(|| black_box(bench::decode_build())));
    g.bench_function("order_spec", |b| b.iter(|| black_box(f.order_spec())));
    g.bench_function("serialize_state", |b| b.iter(|| black_box(f.serialize_state())));
    g.bench_function("price_table", |b| b.iter(|| black_box(f.price_table())));
    g.finish();
}

fn launch(c: &mut Criterion) {
    let mut g = c.benchmark_group("launch");
    g.sample_size(20);
    g.bench_function("load_tree", |b| b.iter(|| black_box(bench::load_tree())));
    g.bench_function("load_route", |b| b.iter(|| black_box(bench::load_route())));
    g.finish();
}

criterion_group!(benches, log, views, build, launch);
criterion_main!(benches);
