//! The batching exporter: finished spans in, OTLP/JSON POSTs out.
//!
//! Batches close at 200 spans or 2 seconds, whichever comes first, and go to
//! the relay with the run's bearer. A 4xx is a client fault and is never
//! retried; a 5xx or a transport error is retried once after a second, then
//! the batch is dropped. Nothing here logs — the harness has no logging
//! pipeline, and a telemetry failure must not become stderr noise a
//! supervisor reads as a crash — so drops are counted and left at that.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::wire::{FinishedSpan, to_otlp_json};

/// Spans per batch before it is sent early.
pub const BATCH_SIZE: usize = 200;
/// Longest a non-empty batch waits before it is sent.
pub const FLUSH_INTERVAL: Duration = Duration::from_secs(2);
/// Wait before the single retry of a failed POST.
pub const RETRY_DELAY: Duration = Duration::from_secs(1);
/// Longest one POST may take.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);

/// Where and how the exporter sends.
#[derive(Debug, Clone)]
pub struct ExporterConfig {
    /// The full relay URL, `<runtime_url>/otlp/v1/traces`.
    pub endpoint: String,
    /// The run's bearer, sent as-is. Never logged.
    pub bearer: String,
    /// Reported as `service.version`.
    pub service_version: String,
    pub batch_size: usize,
    pub flush_interval: Duration,
    pub retry_delay: Duration,
}

impl ExporterConfig {
    /// The production shape for a runtime URL and token.
    pub fn new(runtime_url: &str, bearer: &str, service_version: &str) -> Self {
        Self {
            endpoint: format!("{}/otlp/v1/traces", runtime_url.trim_end_matches('/')),
            bearer: bearer.to_owned(),
            service_version: service_version.to_owned(),
            batch_size: BATCH_SIZE,
            flush_interval: FLUSH_INTERVAL,
            retry_delay: RETRY_DELAY,
        }
    }
}

/// Counters a test can read; production ignores them.
#[derive(Debug, Default)]
pub struct ExporterStats {
    pub batches_sent: AtomicU64,
    pub batches_dropped: AtomicU64,
}

/// Starts the exporter task. It runs until `shutdown` is cancelled or the
/// channel closes, flushing what remains before it returns.
pub fn spawn(
    config: ExporterConfig,
    http: reqwest::Client,
    rx: mpsc::Receiver<FinishedSpan>,
    shutdown: CancellationToken,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(run(config, http, rx, shutdown, Arc::new(ExporterStats::default())))
}

/// The exporter loop, with stats exposed for tests.
pub async fn run(
    config: ExporterConfig,
    http: reqwest::Client,
    mut rx: mpsc::Receiver<FinishedSpan>,
    shutdown: CancellationToken,
    stats: Arc<ExporterStats>,
) {
    let mut batch: Vec<FinishedSpan> = Vec::with_capacity(config.batch_size);
    let mut ticker = tokio::time::interval(config.flush_interval);
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            received = rx.recv() => match received {
                Some(span) => {
                    batch.push(span);
                    if batch.len() >= config.batch_size {
                        send(&config, &http, &stats, std::mem::take(&mut batch)).await;
                    }
                }
                None => break,
            },
            _ = ticker.tick() => {
                if !batch.is_empty() {
                    send(&config, &http, &stats, std::mem::take(&mut batch)).await;
                }
            }
            () = shutdown.cancelled() => break,
        }
    }
    // Drain what the channel still holds in bounded batches: the relay caps a
    // request at 500 spans, and a shutdown with a full queue would otherwise
    // build one request over that cap and lose the whole tail to a refusal.
    while let Ok(span) = rx.try_recv() {
        batch.push(span);
        if batch.len() >= config.batch_size {
            send(&config, &http, &stats, std::mem::take(&mut batch)).await;
        }
    }
    if !batch.is_empty() {
        send(&config, &http, &stats, batch).await;
    }
}

/// POSTs one batch, retrying once on a server or transport fault.
async fn send(
    config: &ExporterConfig,
    http: &reqwest::Client,
    stats: &ExporterStats,
    batch: Vec<FinishedSpan>,
) {
    let body = to_otlp_json(&batch, &config.service_version);
    for attempt in 0..2 {
        match post(config, http, &body).await {
            Outcome::Accepted => {
                stats.batches_sent.fetch_add(1, Ordering::Relaxed);
                return;
            }
            Outcome::Refused => break,
            Outcome::Retryable if attempt == 0 => tokio::time::sleep(config.retry_delay).await,
            Outcome::Retryable => break,
        }
    }
    stats.batches_dropped.fetch_add(1, Ordering::Relaxed);
}

enum Outcome {
    Accepted,
    Refused,
    Retryable,
}

async fn post(
    config: &ExporterConfig,
    http: &reqwest::Client,
    body: &serde_json::Value,
) -> Outcome {
    let response = http
        .post(&config.endpoint)
        .bearer_auth(&config.bearer)
        .timeout(REQUEST_TIMEOUT)
        .json(body)
        .send()
        .await;
    match response {
        Ok(response) if response.status().is_success() => Outcome::Accepted,
        Ok(response) if response.status().is_client_error() => Outcome::Refused,
        Ok(_) | Err(_) => Outcome::Retryable,
    }
}
