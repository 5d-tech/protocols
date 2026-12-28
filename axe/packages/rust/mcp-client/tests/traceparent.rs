//! The client's headers and trace behaviour against a real HTTP server: every
//! request names its protocol revision in `MCP-Protocol-Version`, the trace
//! header it sends comes from the injected source, and each round trip is a
//! client span carrying the method, the tool, the status, and — on failure —
//! the class.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use agent_telemetry::wire::{AttrValue, FinishedSpan, SpanKind, TraceId, parse_traceparent};

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::post;
use axum::{Json, Router};
use mcp_client::{McpClient, McpConfig};
use serde_json::{Value, json};
use tracing::Instrument;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

#[derive(Clone, Default)]
struct Seen {
    headers: Arc<Mutex<Vec<HeaderMap>>>,
    not_found: Arc<Mutex<bool>>,
}

async fn handle(
    State(seen): State<Seen>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> (StatusCode, Json<Value>) {
    seen.headers.lock().expect("lock").push(headers);
    if *seen.not_found.lock().expect("lock") {
        return (StatusCode::NOT_FOUND, Json(json!({})));
    }
    (
        StatusCode::OK,
        Json(json!({
            "jsonrpc": "2.0",
            "id": body["id"],
            "result": { "content": [{ "type": "text", "text": "ok" }], "isError": false },
        })),
    )
}

async fn runtime() -> (String, Seen) {
    let seen = Seen::default();
    let app = Router::new().route("/mcp", post(handle)).with_state(seen.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let address: SocketAddr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        axum::serve(listener, app).await.expect("serve");
    });
    (format!("http://{address}/mcp"), seen)
}

fn client(endpoint: &str) -> McpClient {
    McpClient::new(McpConfig {
        endpoint: endpoint.to_string(),
        token: Some("t".into()),
        timeout: None,
    })
}

fn attribute(span: &agent_telemetry::wire::FinishedSpan, key: &str) -> Option<AttrValue> {
    span.attributes.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone())
}

/// One global span pipeline for this binary, as `main.rs` installs it — a
/// thread-scoped `set_default` can miss callsites other tests hit first.
static PIPELINE: std::sync::OnceLock<std::sync::Mutex<tokio::sync::mpsc::Receiver<FinishedSpan>>> =
    std::sync::OnceLock::new();
static SEEN: std::sync::Mutex<Vec<FinishedSpan>> = std::sync::Mutex::new(Vec::new());

fn install_pipeline() {
    PIPELINE.get_or_init(|| {
        let (layer, rx, _) = agent_telemetry::span_layer();
        tracing_subscriber::registry().with(layer).try_init().expect("first global subscriber");
        std::sync::Mutex::new(rx)
    });
}

/// Opens a root span for one test and returns it with its trace id.
fn test_root(name: &'static str) -> (tracing::Span, TraceId) {
    install_pipeline();
    let root = tracing::info_span!(target: "agrt::test", "test.root", agent.turn_id = name);
    let trace_id = {
        let _entered = root.enter();
        parse_traceparent(&agent_telemetry::current_traceparent().expect("inside the root"))
            .expect("well-formed")
            .trace_id
    };
    (root, trace_id)
}

/// Every finished span in `trace_id`, whatever thread closed it.
fn spans_in(trace_id: TraceId) -> Vec<FinishedSpan> {
    let mut rx = PIPELINE.get().expect("installed").lock().expect("lock");
    let mut seen = SEEN.lock().expect("lock");
    while let Ok(span) = rx.try_recv() {
        seen.push(span);
    }
    seen.iter().filter(|s| s.trace_id == trace_id).cloned().collect()
}

#[tokio::test]
async fn a_call_names_its_protocol_revision_in_a_header() {
    let (endpoint, seen) = runtime().await;
    client(&endpoint).call_tool("memory_search", json!({}), None).await.expect("call");
    let headers = seen.headers.lock().expect("lock");
    assert_eq!(
        headers.last().unwrap().get("mcp-protocol-version").and_then(|v| v.to_str().ok()),
        Some(mcp_client::PROTOCOL_REVISION)
    );
}

#[tokio::test]
async fn a_call_carries_the_header_its_source_renders() {
    let (endpoint, seen) = runtime().await;
    let header = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";
    let client = client(&endpoint).with_trace_context(Arc::new(move || Some(header.to_string())));
    client.call_tool("memory_search", json!({}), None).await.expect("call");
    let headers = seen.headers.lock().expect("lock");
    assert_eq!(
        headers.last().unwrap().get("traceparent").and_then(|v| v.to_str().ok()),
        Some(header)
    );
}

#[tokio::test]
async fn a_round_trip_is_a_client_span_with_method_tool_and_status() {
    let (root, trace_id) = test_root("round-trip");
    let (endpoint, seen) = runtime().await;
    let client =
        client(&endpoint).with_trace_context(Arc::new(agent_telemetry::current_traceparent));
    client
        .call_tool("memory_search", json!({}), None)
        .instrument(root.clone())
        .await
        .expect("call");
    drop(root);

    let finished = spans_in(trace_id);
    let rpc = finished
        .iter()
        .find(|s| attribute(s, "mcp.method") == Some(AttrValue::Str("tools/call".into())))
        .expect("rpc span");
    assert_eq!(rpc.kind, SpanKind::Client);
    assert_eq!(attribute(rpc, "mcp.method"), Some(AttrValue::Str("tools/call".into())));
    assert_eq!(attribute(rpc, "mcp.tool"), Some(AttrValue::Str("memory_search".into())));
    assert_eq!(attribute(rpc, "http.response.status_code"), Some(AttrValue::Int(200)));
    assert_eq!(attribute(rpc, "error.type"), None);
    let headers = seen.headers.lock().expect("lock");
    let sent =
        headers.last().unwrap().get("traceparent").and_then(|v| v.to_str().ok()).expect("header");
    assert_eq!(sent, format!("00-{}-{}-01", rpc.trace_id, rpc.span_id));
}

#[tokio::test]
async fn a_refused_call_records_the_status_and_its_class() {
    let (root, trace_id) = test_root("refused");
    let (endpoint, seen) = runtime().await;
    *seen.not_found.lock().expect("lock") = true;
    let error = client(&endpoint).list_tools().instrument(root.clone()).await.expect_err("refused");
    assert_eq!(error.class(), "http_status");
    drop(root);

    let finished = spans_in(trace_id);
    let rpc = finished.iter().find(|s| s.name == "mcp.rpc").expect("rpc span");
    assert_eq!(attribute(rpc, "http.response.status_code"), Some(AttrValue::Int(404)));
    assert_eq!(attribute(rpc, "error.type"), Some(AttrValue::Str("http_status".into())));
}
