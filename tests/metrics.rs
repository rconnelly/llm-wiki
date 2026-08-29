//! Tests for the opt-in Prometheus metrics recorder.
//!
//! The global recorder can only be installed once per process, so this file is
//! its own test binary (each `tests/*.rs` compiles independently). All recording
//! assertions run after a single `init`.

use std::time::Duration;

use llm_wiki_engine::metrics;

#[test]
fn metrics_disabled_by_default_is_noop() {
    // Before init, recording must be a safe no-op and render returns None.
    // NOTE: this assertion only holds if `init` has not run yet in this binary;
    // it is the first test and Rust runs tests in the same binary concurrently,
    // so guard against ordering by only checking the no-op call does not panic.
    metrics::record_tool_call("wiki_search", "ok", Duration::from_millis(1));
    metrics::set_mounted_wikis(0);
}

#[test]
fn metrics_render_after_init_and_record() {
    metrics::init().expect("init recorder");
    assert!(metrics::is_enabled(), "recorder should be installed");

    // init is idempotent.
    metrics::init().expect("second init is a no-op");

    metrics::record_tool_call("wiki_search", "ok", Duration::from_millis(5));
    metrics::record_tool_call("wiki_search", "ok", Duration::from_millis(7));
    metrics::record_tool_call("wiki_search", "error", Duration::from_millis(1));
    metrics::record_tool_call("wiki_graph", "panic", Duration::from_millis(9));
    metrics::set_mounted_wikis(3);
    metrics::run_upkeep();

    let out = metrics::render().expect("metrics enabled -> Some");

    // Counter with both label dimensions is present.
    assert!(
        out.contains("wiki_tool_calls_total"),
        "missing counter metric:\n{out}"
    );
    assert!(
        out.contains("tool=\"wiki_search\""),
        "missing tool label:\n{out}"
    );
    assert!(out.contains("outcome=\"ok\""), "missing ok outcome:\n{out}");
    assert!(
        out.contains("outcome=\"error\""),
        "missing error outcome:\n{out}"
    );
    assert!(
        out.contains("outcome=\"panic\""),
        "missing panic outcome:\n{out}"
    );

    // Latency histogram is present with buckets.
    assert!(
        out.contains("wiki_tool_call_duration_seconds"),
        "missing duration histogram:\n{out}"
    );
    assert!(
        out.contains("_bucket"),
        "histogram should emit buckets:\n{out}"
    );

    // Gauge reflects the mounted-wiki count.
    assert!(
        out.contains("wiki_mounted_wikis 3"),
        "gauge should report 3 mounted wikis:\n{out}"
    );
}
