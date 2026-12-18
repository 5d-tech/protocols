//! Harness spans, shipped to the platform as OTLP/JSON.
//!
//! The harness never reaches the trace backend. It records spans with the
//! `tracing` crate, this crate serializes the finished ones as an OTLP/JSON
//! `ExportTraceServiceRequest`, and a background task POSTs batches to the
//! runtime's telemetry relay (`<PIC_URL>/otlp/v1/traces`) with the
//! same bearer every other platform call uses. The platform validates each
//! batch, stamps identity from the token, and forwards it. The rules a
//! harness follows for this call are in `axe/specs/agent-process.md`.
//!
//! Three rules shape everything here:
//!
//! - **No OpenTelemetry crates.** `tracing` is already in the dependency
//!   graph; the OTLP/JSON subset the relay accepts is small enough to write
//!   by hand, and the binary's size is the sandbox's launch latency.
//! - **Fail open, never block.** A full queue drops spans, a failed POST drops
//!   the batch, and nothing here can slow or fail a turn.
//! - **No content.** Only fields whose keys pass the platform allowlist and
//!   whose values are scalars leave the process; strings are cut at 256 bytes.
//!   The platform enforces the same allowlist again.
//!
//! The platform owns the trace id of a turn and hands it to the harness as a
//! `traceparent` header on the prompt command. The turn's root span carries
//! it in an `otel.traceparent` field; every span below inherits the trace id,
//! and [`current_traceparent`] renders the current span for outbound calls.

mod exporter;
mod layer;
pub mod wire;

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

pub use exporter::{ExporterConfig, ExporterStats, run as run_exporter};
pub use layer::SpanLayer;
use wire::format_traceparent;

/// Spans waiting for the exporter before new ones are dropped.
pub const QUEUE_CAPACITY: usize = 1_000;

/// What the harness needs to decide whether, and where, to export.
#[derive(Debug, Clone)]
pub struct TelemetryConfig {
    /// `PIC_URL`. Export is off without it.
    pub runtime_url: Option<String>,
    /// `PIC_AUTH_TOKEN`. Export is off without it.
    pub auth_token: Option<String>,
    /// Reported as `service.version` on the resource.
    pub service_version: String,
}

/// The installed pipeline: keeps the exporter task and exposes a clean stop.
pub struct TelemetryHandle {
    shutdown: CancellationToken,
    task: tokio::task::JoinHandle<()>,
    dropped: Arc<AtomicU64>,
}

impl TelemetryHandle {
    /// Flushes what is queued and stops the exporter, waiting at most
    /// `timeout`. A slow relay cannot hold the process past that.
    pub async fn shutdown(self, timeout: Duration) {
        self.shutdown.cancel();
        let _ = tokio::time::timeout(timeout, self.task).await;
    }

    /// Spans dropped because the queue was full. Diagnostics only.
    pub fn dropped_spans(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }
}

/// Builds the layer and the channel it feeds; the caller owns the receiver.
/// Exposed so tests can install the layer with a scoped default subscriber
/// and read finished spans directly, without an HTTP receiver.
pub fn span_layer() -> (SpanLayer, mpsc::Receiver<wire::FinishedSpan>, Arc<AtomicU64>) {
    let (tx, rx) = mpsc::channel(QUEUE_CAPACITY);
    let dropped = Arc::new(AtomicU64::new(0));
    (SpanLayer::new(tx, Arc::clone(&dropped)), rx, dropped)
}

/// Installs the span pipeline as the process's global subscriber and starts
/// the exporter. Returns `None` — and installs nothing, so every span stays a
/// no-op — when the runtime URL or the token is absent, or when a global
/// subscriber already exists.
pub fn install(config: &TelemetryConfig, http: reqwest::Client) -> Option<TelemetryHandle> {
    let runtime_url = config.runtime_url.as_deref()?;
    let auth_token = config.auth_token.as_deref()?;
    let (layer, rx, dropped) = span_layer();
    tracing_subscriber::registry().with(layer).try_init().ok()?;
    let exporter = ExporterConfig::new(runtime_url, auth_token, &config.service_version);
    let shutdown = CancellationToken::new();
    let task = exporter::spawn(exporter, http, rx, shutdown.clone());
    Some(TelemetryHandle { shutdown, task, dropped })
}

/// The `traceparent` header for the current span, or `None` outside any span
/// or when the pipeline is not installed. Outbound platform calls attach it
/// so their server spans become children of the harness span that made them.
pub fn current_traceparent() -> Option<String> {
    let span = tracing::Span::current();
    let id = span.id()?;
    tracing::dispatcher::get_default(|dispatch| {
        let layer = dispatch.downcast_ref::<SpanLayer>()?;
        layer.context_of(&id).map(|context| format_traceparent(&context))
    })
}
