//! Opt-in Prometheus metrics.
//!
//! Metrics collection is entirely opt-in: unless [`init()`](crate::metrics::init)
//! has installed the global recorder, every recording function here is a cheap
//! no-op. This keeps
//! the short-lived CLI path allocation-free while letting the long-running
//! `llm-wiki serve` process expose runtime metrics at `/metrics`.
//!
//! The facade crate is referenced as `::metrics` throughout to disambiguate it
//! from this module (`crate::metrics`).

use std::sync::OnceLock;
use std::time::Duration;

use metrics_exporter_prometheus::{Matcher, PrometheusBuilder, PrometheusHandle};

/// Global Prometheus handle, set once by [`init`].
static HANDLE: OnceLock<PrometheusHandle> = OnceLock::new();

const CALLS_METRIC: &str = "wiki_tool_calls_total";
const DURATION_METRIC: &str = "wiki_tool_call_duration_seconds";
const MOUNTED_METRIC: &str = "wiki_mounted_wikis";

/// Latency histogram buckets in seconds — tuned for sub-millisecond index reads
/// up to multi-second graph/index rebuilds.
const DURATION_BUCKETS: &[f64] = &[
    0.0005, 0.001, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0,
];

/// Install the global Prometheus recorder. Idempotent: a second call (or a call
/// after another recorder was installed) is a no-op that returns `Ok`.
pub fn init() -> anyhow::Result<()> {
    if HANDLE.get().is_some() {
        return Ok(());
    }
    let handle = PrometheusBuilder::new()
        .set_buckets_for_metric(Matcher::Full(DURATION_METRIC.to_string()), DURATION_BUCKETS)
        .map_err(|e| anyhow::anyhow!("metrics bucket configuration failed: {e}"))?
        .install_recorder()
        .map_err(|e| anyhow::anyhow!("failed to install metrics recorder: {e}"))?;
    describe_metrics();
    // Ignore the error: another thread winning the race leaves us correctly initialized.
    let _ = HANDLE.set(handle);
    Ok(())
}

/// Whether metrics collection is currently active.
pub fn is_enabled() -> bool {
    HANDLE.get().is_some()
}

/// Render the current metrics in the Prometheus text exposition format.
/// Returns `None` when metrics have not been initialized.
pub fn render() -> Option<String> {
    HANDLE.get().map(PrometheusHandle::render)
}

/// Drain idle metric state. Safe to call periodically (e.g. on the heartbeat);
/// a no-op when metrics are disabled.
pub fn run_upkeep() {
    if let Some(handle) = HANDLE.get() {
        handle.run_upkeep();
    }
}

fn describe_metrics() {
    ::metrics::describe_counter!(
        CALLS_METRIC,
        "Total MCP tool calls dispatched, labeled by tool and outcome (ok|error|panic)"
    );
    ::metrics::describe_histogram!(
        DURATION_METRIC,
        ::metrics::Unit::Seconds,
        "MCP tool call handler duration in seconds, labeled by tool"
    );
    ::metrics::describe_gauge!(
        MOUNTED_METRIC,
        "Number of wiki spaces currently mounted by the server"
    );
}

/// Record one dispatched MCP tool call. No-op when metrics are disabled.
///
/// `outcome` is one of `"ok"`, `"error"`, or `"panic"`.
pub fn record_tool_call(tool: &str, outcome: &str, duration: Duration) {
    if !is_enabled() {
        return;
    }
    ::metrics::counter!(
        CALLS_METRIC,
        "tool" => tool.to_string(),
        "outcome" => outcome.to_string(),
    )
    .increment(1);
    ::metrics::histogram!(DURATION_METRIC, "tool" => tool.to_string())
        .record(duration.as_secs_f64());
}

/// Set the gauge for the number of mounted wiki spaces. No-op when metrics are disabled.
pub fn set_mounted_wikis(count: usize) {
    if !is_enabled() {
        return;
    }
    ::metrics::gauge!(MOUNTED_METRIC).set(count as f64);
}
