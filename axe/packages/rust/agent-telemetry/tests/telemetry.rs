//! The plan's §7.3 tests: the wire codec, the layer's id and field rules, the
//! exporter's batching and failure handling, and the public surface. Each
//! test installs its own subscriber with `set_default`, so they run in
//! parallel without sharing state.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use agent_telemetry::wire::{
    AttrValue, FinishedSpan, SpanId, SpanKind, TraceContext, TraceId, format_traceparent,
    parse_traceparent, to_otlp_json,
};
use agent_telemetry::{ExporterConfig, SpanLayer, current_traceparent, span_layer};
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::post;
use axum::{Json, Router};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

const TRACE: &str = "4bf92f3577b34da6a3ce929d0e0e4736";
const SPAN: &str = "00f067aa0ba902b7";

// --- wire -------------------------------------------------------------------

#[test]
fn traceparent_accepts_the_specification_example_and_rejects_the_rest() {
    let parsed = parse_traceparent(&format!("00-{TRACE}-{SPAN}-01")).expect("valid");
    assert_eq!(parsed.trace_id.to_string(), TRACE);
    assert_eq!(parsed.span_id.to_string(), SPAN);
    assert!(parsed.sampled);
    assert!(!parse_traceparent(&format!("00-{TRACE}-{SPAN}-00")).expect("valid").sampled);
    assert!(parse_traceparent(&format!("  00-{TRACE}-{SPAN}-01 ")).is_some());

    let rejected = [
        String::new(),
        "00".to_owned(),
        format!("00-{TRACE}-{SPAN}"),
        format!("00-{}-{SPAN}-01", &TRACE[1..]),
        format!("00-{}-{SPAN}-01", TRACE.to_uppercase()),
        format!("ff-{TRACE}-{SPAN}-01"),
        format!("00-{}-{SPAN}-01", "0".repeat(32)),
        format!("00-{TRACE}-{}-01", "0".repeat(16)),
        format!("00-{TRACE}-{SPAN}-1"),
        format!("00-{TRACE}-{SPAN}-01-extra"),
    ];
    for header in rejected {
        assert!(parse_traceparent(&header).is_none(), "accepted {header:?}");
    }
}

#[test]
fn traceparent_round_trips() {
    let context = parse_traceparent(&format!("00-{TRACE}-{SPAN}-01")).expect("valid");
    let header = format_traceparent(&context);
    assert_eq!(header, format!("00-{TRACE}-{SPAN}-01"));
    assert_eq!(parse_traceparent(&header), Some(context));
}

fn sample_span(parent: Option<SpanId>, name: &'static str) -> FinishedSpan {
    let start = std::time::UNIX_EPOCH + Duration::from_secs(1_756_060_000);
    FinishedSpan {
        trace_id: TraceId([0xaa; 16]),
        span_id: SpanId([0x82; 8]),
        parent_span_id: parent,
        name,
        kind: SpanKind::Client,
        start,
        end: start + Duration::from_millis(750),
        attributes: vec![
            ("tokens.attempt".to_owned(), AttrValue::Int(0)),
            ("agent.flag".to_owned(), AttrValue::Bool(true)),
        ],
    }
}

#[test]
fn otlp_json_has_the_exact_shape_the_relay_accepts() {
    let document = to_otlp_json(
        &[sample_span(None, "tokens.attempt"), sample_span(Some(SpanId([1; 8])), "loop.round")],
        "0.1.0",
    );
    let resource = &document["resourceSpans"][0]["resource"]["attributes"];
    assert_eq!(resource[0]["key"], "service.name");
    assert_eq!(resource[0]["value"]["stringValue"], "agrt");
    assert_eq!(resource[1]["value"]["stringValue"], "0.1.0");
    assert_eq!(document["resourceSpans"][0]["scopeSpans"][0]["scope"]["name"], "agrt");
    let spans = &document["resourceSpans"][0]["scopeSpans"][0]["spans"];
    assert_eq!(spans.as_array().map(Vec::len), Some(2));
    let first = &spans[0];
    assert_eq!(first["traceId"], "aa".repeat(16));
    assert_eq!(first["spanId"], "82".repeat(8));
    assert_eq!(first["parentSpanId"], "");
    assert_eq!(first["name"], "tokens.attempt");
    assert_eq!(first["kind"], 3);
    assert_eq!(first["startTimeUnixNano"], "1756060000000000000");
    assert_eq!(first["endTimeUnixNano"], "1756060000750000000");
    assert_eq!(first["attributes"][0]["value"]["intValue"], "0");
    assert_eq!(first["attributes"][1]["value"]["boolValue"], true);
    assert_eq!(first["status"]["code"], 1);
    assert_eq!(spans[1]["parentSpanId"], "01".repeat(8));
}

#[test]
fn an_error_type_attribute_marks_the_status() {
    let mut span = sample_span(None, "mcp.rpc");
    span.attributes.push(("error.type".to_owned(), AttrValue::Str("Timeout".to_owned())));
    let document = to_otlp_json(&[span], "0.1.0");
    let status = &document["resourceSpans"][0]["scopeSpans"][0]["spans"][0]["status"];
    assert_eq!(status["code"], 2);
    assert_eq!(status["message"], "Timeout");
}

// --- layer ------------------------------------------------------------------

/// Installs a fresh layer for one test; drop the guard to uninstall it.
fn installed() -> (tracing::subscriber::DefaultGuard, mpsc::Receiver<FinishedSpan>, Arc<AtomicU64>)
{
    let (layer, rx, dropped) = span_layer();
    let guard = tracing_subscriber::registry().with(layer).set_default();
    (guard, rx, dropped)
}

fn drain(rx: &mut mpsc::Receiver<FinishedSpan>) -> Vec<FinishedSpan> {
    let mut out = Vec::new();
    while let Ok(span) = rx.try_recv() {
        out.push(span);
    }
    out
}

fn attr<'a>(span: &'a FinishedSpan, key: &str) -> Option<&'a AttrValue> {
    span.attributes.iter().find_map(|(k, v)| (k == key).then_some(v))
}

#[test]
fn nested_spans_share_a_trace_and_chain_their_parents() {
    let (_guard, mut rx, _) = installed();
    {
        let parent = tracing::info_span!(target: "agrt::test", "brain.run_turn");
        let _p = parent.enter();
        {
            let child = tracing::info_span!(target: "agrt::test", "loop.round");
            let _c = child.enter();
            let grandchild = tracing::info_span!(target: "agrt::test", "tokens.attempt");
            let _g = grandchild.enter();
        }
    }
    let spans = drain(&mut rx);
    assert_eq!(spans.len(), 3, "{spans:?}");
    let names: Vec<&str> = spans.iter().map(|s| s.name).collect();
    assert_eq!(names, ["tokens.attempt", "loop.round", "brain.run_turn"]);
    let root = &spans[2];
    let round = &spans[1];
    let attempt = &spans[0];
    assert_eq!(root.parent_span_id, None);
    assert_eq!(round.trace_id, root.trace_id);
    assert_eq!(round.parent_span_id, Some(root.span_id));
    assert_eq!(attempt.trace_id, root.trace_id);
    assert_eq!(attempt.parent_span_id, Some(round.span_id));
    for span in &spans {
        assert!(span.end >= span.start);
    }
}

#[test]
fn a_root_with_a_traceparent_field_joins_that_trace() {
    let (_guard, mut rx, _) = installed();
    let header = format!("00-{TRACE}-{SPAN}-01");
    {
        let span =
            tracing::info_span!(target: "agrt::test", "brain.run_turn", otel.traceparent = %header);
        let _e = span.enter();
        let child = tracing::info_span!(target: "agrt::test", "loop.round");
        let _c = child.enter();
    }
    let spans = drain(&mut rx);
    let root = spans.iter().find(|s| s.name == "brain.run_turn").expect("root");
    assert_eq!(root.trace_id.to_string(), TRACE);
    assert_eq!(root.parent_span_id.map(|id| id.to_string()), Some(SPAN.to_owned()));
    assert!(attr(root, "otel.traceparent").is_none());
    let child = spans.iter().find(|s| s.name == "loop.round").expect("child");
    assert_eq!(child.trace_id.to_string(), TRACE);
    assert_eq!(child.parent_span_id, Some(root.span_id));
}

#[test]
fn a_malformed_traceparent_field_yields_a_fresh_root() {
    let (_guard, mut rx, _) = installed();
    {
        let span = tracing::info_span!(target: "agrt::test", "brain.run_turn", otel.traceparent = "nonsense");
        let _e = span.enter();
    }
    let spans = drain(&mut rx);
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].parent_span_id, None);
    assert_ne!(spans[0].trace_id.to_string(), TRACE);
}

#[test]
fn the_kind_field_marks_a_client_span_and_is_consumed() {
    let (_guard, mut rx, _) = installed();
    {
        let span =
            tracing::info_span!(target: "agrt::test", "tokens.attempt", otel.kind = "client");
        let _e = span.enter();
        let plain = tracing::info_span!(target: "agrt::test", "loop.round");
        let _p = plain.enter();
    }
    let spans = drain(&mut rx);
    let client = spans.iter().find(|s| s.name == "tokens.attempt").expect("client");
    assert_eq!(client.kind, SpanKind::Client);
    assert!(attr(client, "otel.kind").is_none());
    let plain = spans.iter().find(|s| s.name == "loop.round").expect("plain");
    assert_eq!(plain.kind, SpanKind::Internal);
}

#[test]
fn foreign_targets_are_not_recorded() {
    let (_guard, mut rx, _) = installed();
    {
        let foreign = tracing::info_span!(target: "hyper::client", "connect");
        let _f = foreign.enter();
        let ours = tracing::info_span!(target: "agrt::web", "web.fetch");
        let _o = ours.enter();
    }
    let spans = drain(&mut rx);
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].name, "web.fetch");
}

#[test]
fn only_allowlisted_scalar_fields_survive() {
    let (_guard, mut rx, _) = installed();
    let long = "x".repeat(1_024);
    {
        let span = tracing::info_span!(
            target: "agrt::test", "loop.run_tool",
            agent.tool.name = "bash",
            agent.turn_id = "t1",
            gen_ai.usage.input_tokens = 12_u64,
            agent.ratio = 0.5_f64,
            agent.flag = true,
            agent.note = %long,
            error.type = "Timeout",
            prompt = "the secret prompt",
            content = "more secret",
            auth_token = "AGRT-SECRET-VALUE",
            note = "AGRT-SECRET-VALUE",
            agent.debug = ?vec![1, 2],
        );
        let _e = span.enter();
    }
    let spans = drain(&mut rx);
    let span = &spans[0];
    let keys: Vec<&str> = span.attributes.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(
        keys,
        [
            "agent.tool.name",
            "agent.turn_id",
            "gen_ai.usage.input_tokens",
            "agent.ratio",
            "agent.flag",
            "agent.note",
            "error.type",
            "agent.debug",
        ]
    );
    assert_eq!(attr(span, "agent.debug"), Some(&AttrValue::Str("[1, 2]".to_owned())));
    assert_eq!(attr(span, "gen_ai.usage.input_tokens"), Some(&AttrValue::Int(12)));
    match attr(span, "agent.note") {
        Some(AttrValue::Str(text)) => assert_eq!(text.len(), 256),
        other => panic!("unexpected {other:?}"),
    }
    let serialized = to_otlp_json(&spans, "0.1.0").to_string();
    assert!(!serialized.contains("AGRT-SECRET-VALUE"));
    assert!(!serialized.contains("secret"));
}

#[test]
fn late_recorded_fields_land_on_the_span() {
    let (_guard, mut rx, _) = installed();
    {
        let span = tracing::info_span!(
            target: "agrt::test", "tokens.attempt",
            tokens.first_byte_ms = tracing::field::Empty,
            tokens.attempt = 0_u64,
        );
        let _e = span.enter();
        span.record("tokens.first_byte_ms", 412_u64);
        span.record("tokens.attempt", 1_u64);
    }
    let spans = drain(&mut rx);
    let span = &spans[0];
    assert_eq!(attr(span, "tokens.first_byte_ms"), Some(&AttrValue::Int(412)));
    assert_eq!(attr(span, "tokens.attempt"), Some(&AttrValue::Int(1)));
}

#[test]
fn a_full_queue_drops_spans_without_blocking() {
    let (tx, mut rx) = mpsc::channel(2);
    let dropped = Arc::new(AtomicU64::new(0));
    let layer = SpanLayer::new(tx, Arc::clone(&dropped));
    let _guard = tracing_subscriber::registry().with(layer).set_default();
    let started = std::time::Instant::now();
    for _ in 0..4 {
        let span = tracing::info_span!(target: "agrt::test", "loop.round");
        let _e = span.enter();
    }
    assert!(started.elapsed() < Duration::from_secs(1));
    assert_eq!(drain(&mut rx).len(), 2);
    assert_eq!(dropped.load(Ordering::Relaxed), 2);
}

#[test]
fn current_traceparent_reflects_the_entered_span() {
    let (_guard, mut rx, _) = installed();
    assert_eq!(current_traceparent(), None);
    let header;
    {
        let span = tracing::info_span!(target: "agrt::test", "mcp.rpc");
        let _e = span.enter();
        header = current_traceparent().expect("inside a span");
    }
    let spans = drain(&mut rx);
    let context = parse_traceparent(&header).expect("well-formed");
    assert_eq!(context.trace_id, spans[0].trace_id);
    assert_eq!(context.span_id, spans[0].span_id);
    assert!(context.sampled);
    assert_eq!(current_traceparent(), None);
}

#[tokio::test]
async fn spawned_tasks_carry_the_span_when_instrumented() {
    use tracing::Instrument;
    let (_guard, mut rx, _) = installed();
    let parent = tracing::info_span!(target: "agrt::test", "brain.run_turn");
    let inner = async {
        let child = tracing::info_span!(target: "agrt::test", "bridge.events");
        let _c = child.enter();
    }
    .instrument(parent.clone());
    tokio::spawn(inner).await.expect("task");
    drop(parent);
    let spans = drain(&mut rx);
    let root = spans.iter().find(|s| s.name == "brain.run_turn").expect("root");
    let child = spans.iter().find(|s| s.name == "bridge.events").expect("child");
    assert_eq!(child.parent_span_id, Some(root.span_id));
}

// --- exporter ---------------------------------------------------------------

#[derive(Clone, Default)]
struct Received {
    requests: Arc<Mutex<Vec<(HeaderMap, serde_json::Value)>>>,
    status: Arc<Mutex<u16>>,
}

async fn receive(
    State(state): State<Received>,
    headers: HeaderMap,
    body: Bytes,
) -> (StatusCode, Json<serde_json::Value>) {
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
    state.requests.lock().expect("lock").push((headers, json));
    let status = *state.status.lock().expect("lock");
    (StatusCode::from_u16(status).expect("status"), Json(serde_json::json!({})))
}

/// A relay stand-in: records every POST and answers with the configured status.
async fn relay(status: u16) -> (String, Received) {
    let state = Received::default();
    *state.status.lock().expect("lock") = status;
    let app = Router::new().route("/otlp/v1/traces", post(receive)).with_state(state.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let address: SocketAddr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        axum::serve(listener, app).await.expect("serve");
    });
    (format!("http://{address}"), state)
}

fn config(runtime_url: &str) -> ExporterConfig {
    let mut config = ExporterConfig::new(runtime_url, "the-token", "0.1.0");
    config.flush_interval = Duration::from_millis(100);
    config.retry_delay = Duration::from_millis(50);
    config
}

async fn run_exporter(
    config: ExporterConfig,
    spans: Vec<FinishedSpan>,
) -> Arc<agent_telemetry::ExporterStats> {
    let (tx, rx) = mpsc::channel(1_000);
    for span in spans {
        tx.send(span).await.expect("queue");
    }
    drop(tx);
    let stats = Arc::new(agent_telemetry::ExporterStats::default());
    agent_telemetry::run_exporter(
        config,
        reqwest::Client::new(),
        rx,
        CancellationToken::new(),
        Arc::clone(&stats),
    )
    .await;
    stats
}

#[tokio::test]
async fn a_batch_is_posted_with_the_bearer_to_the_relay_path() {
    let (url, received) = relay(202).await;
    let stats = run_exporter(config(&url), vec![sample_span(None, "loop.round"); 3]).await;
    assert_eq!(stats.batches_sent.load(Ordering::Relaxed), 1);
    let requests = received.requests.lock().expect("lock");
    assert_eq!(requests.len(), 1);
    let (headers, body) = &requests[0];
    assert_eq!(
        headers.get("authorization").and_then(|v| v.to_str().ok()),
        Some("Bearer the-token")
    );
    assert_eq!(headers.get("content-type").and_then(|v| v.to_str().ok()), Some("application/json"));
    let spans = &body["resourceSpans"][0]["scopeSpans"][0]["spans"];
    assert_eq!(spans.as_array().map(Vec::len), Some(3));
}

#[tokio::test]
async fn a_full_batch_is_sent_before_the_timer() {
    let (url, received) = relay(202).await;
    let mut config = config(&url);
    config.flush_interval = Duration::from_secs(60);
    config.batch_size = 5;
    let (tx, rx) = mpsc::channel(1_000);
    let stats = Arc::new(agent_telemetry::ExporterStats::default());
    let shutdown = CancellationToken::new();
    let task = tokio::spawn(agent_telemetry::run_exporter(
        config,
        reqwest::Client::new(),
        rx,
        shutdown.clone(),
        Arc::clone(&stats),
    ));
    for _ in 0..5 {
        tx.send(sample_span(None, "loop.round")).await.expect("queue");
    }
    tokio::time::timeout(Duration::from_secs(5), async {
        while received.requests.lock().expect("lock").is_empty() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("batch sent before the timer");
    shutdown.cancel();
    task.await.expect("task");
    assert_eq!(stats.batches_sent.load(Ordering::Relaxed), 1);
}

#[tokio::test]
async fn a_server_fault_is_retried_once_then_dropped() {
    let (url, received) = relay(500).await;
    let stats = run_exporter(config(&url), vec![sample_span(None, "loop.round")]).await;
    assert_eq!(received.requests.lock().expect("lock").len(), 2);
    assert_eq!(stats.batches_dropped.load(Ordering::Relaxed), 1);
    assert_eq!(stats.batches_sent.load(Ordering::Relaxed), 0);
}

#[tokio::test]
async fn a_client_refusal_is_never_retried() {
    let (url, received) = relay(400).await;
    let stats = run_exporter(config(&url), vec![sample_span(None, "loop.round")]).await;
    assert_eq!(received.requests.lock().expect("lock").len(), 1);
    assert_eq!(stats.batches_dropped.load(Ordering::Relaxed), 1);
}

#[tokio::test]
async fn an_unreachable_relay_drops_the_batch_without_panicking() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let closed = format!("http://{}", listener.local_addr().expect("addr"));
    drop(listener);
    let stats = run_exporter(config(&closed), vec![sample_span(None, "loop.round")]).await;
    assert_eq!(stats.batches_dropped.load(Ordering::Relaxed), 1);
}

#[tokio::test]
async fn shutdown_flushes_the_pending_batch() {
    let (url, received) = relay(202).await;
    let mut config = config(&url);
    config.flush_interval = Duration::from_secs(60);
    let (tx, rx) = mpsc::channel(1_000);
    let stats = Arc::new(agent_telemetry::ExporterStats::default());
    let shutdown = CancellationToken::new();
    let task = tokio::spawn(agent_telemetry::run_exporter(
        config,
        reqwest::Client::new(),
        rx,
        shutdown.clone(),
        Arc::clone(&stats),
    ));
    tx.send(sample_span(None, "loop.round")).await.expect("queue");
    tokio::time::sleep(Duration::from_millis(50)).await;
    shutdown.cancel();
    tokio::time::timeout(Duration::from_secs(5), task).await.expect("stops").expect("task");
    assert_eq!(received.requests.lock().expect("lock").len(), 1);
    assert_eq!(stats.batches_sent.load(Ordering::Relaxed), 1);
}

#[tokio::test]
async fn shutdown_drains_in_bounded_batches() {
    let (url, received) = relay(202).await;
    let mut config = config(&url);
    config.flush_interval = Duration::from_secs(60);
    config.batch_size = 200;
    let (tx, rx) = mpsc::channel(1_000);
    // More than two batches queued before the exporter ever runs: the drain
    // must send them in batch-sized requests, never one oversized request.
    for _ in 0..450 {
        tx.send(sample_span(None, "loop.round")).await.expect("queue");
    }
    let stats = Arc::new(agent_telemetry::ExporterStats::default());
    let shutdown = CancellationToken::new();
    shutdown.cancel();
    agent_telemetry::run_exporter(config, reqwest::Client::new(), rx, shutdown, Arc::clone(&stats))
        .await;
    let requests = received.requests.lock().expect("lock");
    let sizes: Vec<usize> = requests
        .iter()
        .map(|(_, body)| {
            body["resourceSpans"][0]["scopeSpans"][0]["spans"].as_array().map_or(0, Vec::len)
        })
        .collect();
    assert_eq!(sizes, vec![200, 200, 50]);
    assert_eq!(stats.batches_sent.load(Ordering::Relaxed), 3);
}

// --- install ----------------------------------------------------------------

#[test]
fn install_is_off_without_a_runtime_url_or_token() {
    let runtime = tokio::runtime::Runtime::new().expect("runtime");
    let _enter = runtime.enter();
    let http = reqwest::Client::new();
    let off = agent_telemetry::TelemetryConfig {
        runtime_url: None,
        auth_token: Some("t".to_owned()),
        service_version: "0.1.0".to_owned(),
    };
    assert!(agent_telemetry::install(&off, http.clone()).is_none());
    let off = agent_telemetry::TelemetryConfig {
        runtime_url: Some("http://127.0.0.1:1".to_owned()),
        auth_token: None,
        service_version: "0.1.0".to_owned(),
    };
    assert!(agent_telemetry::install(&off, http).is_none());
    // Nothing was installed, so a span is a no-op and has no context.
    let span = tracing::info_span!(target: "agrt::test", "loop.round");
    let _e = span.enter();
    assert_eq!(current_traceparent(), None);
}

#[test]
fn the_traceparent_context_type_is_plain_data() {
    let context =
        TraceContext { trace_id: TraceId([7; 16]), span_id: SpanId([9; 8]), sampled: false };
    assert_eq!(
        format_traceparent(&context),
        format!("00-{}-{}-00", "07".repeat(16), "09".repeat(8))
    );
}
