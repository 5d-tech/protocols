//! The wire shapes: W3C `traceparent`, the finished-span record, and the
//! OTLP/JSON subset the platform's relay accepts.
//!
//! Everything here is plain data with no I/O, so the codec is testable by
//! itself and the `traceparent` vectors can be shared with the relay's own
//! parser tests.

use std::fmt;
use std::time::SystemTime;

use serde_json::{Value, json};

/// Longest string attribute value, in UTF-8 bytes. Matches the platform cap.
pub const MAX_STRING_BYTES: usize = 256;

/// A 128-bit trace id, rendered as 32 lower-case hex digits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TraceId(pub [u8; 16]);

/// A 64-bit span id, rendered as 16 lower-case hex digits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SpanId(pub [u8; 8]);

impl fmt::Display for TraceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_hex(f, &self.0)
    }
}

impl fmt::Display for SpanId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_hex(f, &self.0)
    }
}

fn write_hex(f: &mut fmt::Formatter<'_>, bytes: &[u8]) -> fmt::Result {
    for byte in bytes {
        write!(f, "{byte:02x}")?;
    }
    Ok(())
}

/// A parsed `traceparent`: the trace, the parent span, and the sampled flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TraceContext {
    pub trace_id: TraceId,
    pub span_id: SpanId,
    pub sampled: bool,
}

/// A fresh random trace id. Random bytes come from the v4 UUID generator the
/// workspace already ships, so no second entropy dependency is needed.
pub fn new_trace_id() -> TraceId {
    loop {
        let bytes = *uuid::Uuid::new_v4().as_bytes();
        if bytes != [0; 16] {
            return TraceId(bytes);
        }
    }
}

/// A fresh random, non-zero span id.
pub fn new_span_id() -> SpanId {
    loop {
        let uuid = *uuid::Uuid::new_v4().as_bytes();
        let mut bytes = [0u8; 8];
        bytes.copy_from_slice(&uuid[..8]);
        if bytes != [0; 8] {
            return SpanId(bytes);
        }
    }
}

/// Parses a W3C `traceparent` header. Only version `00` with lower-case hex
/// and non-zero ids is accepted; anything else is `None`, never a partial
/// context. The platform's parser applies the same rules.
pub fn parse_traceparent(header: &str) -> Option<TraceContext> {
    let header = header.trim();
    if header.len() != 55 {
        return None;
    }
    let mut parts = header.split('-');
    let version = parts.next()?;
    let trace = parts.next()?;
    let span = parts.next()?;
    let flags = parts.next()?;
    if parts.next().is_some() || version != "00" {
        return None;
    }
    let trace_id = TraceId(decode_hex::<16>(trace)?);
    let span_id = SpanId(decode_hex::<8>(span)?);
    let flags = decode_hex::<1>(flags)?;
    if trace_id.0 == [0; 16] || span_id.0 == [0; 8] {
        return None;
    }
    Some(TraceContext { trace_id, span_id, sampled: flags[0] & 1 == 1 })
}

/// Renders a context as a `traceparent` header.
pub fn format_traceparent(context: &TraceContext) -> String {
    let flags = if context.sampled { "01" } else { "00" };
    format!("00-{}-{}-{flags}", context.trace_id, context.span_id)
}

/// Decodes exactly `N` bytes of lower-case hex, or `None`.
fn decode_hex<const N: usize>(text: &str) -> Option<[u8; N]> {
    if text.len() != N * 2 || !text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return None;
    }
    let mut out = [0u8; N];
    for (index, chunk) in text.as_bytes().chunks(2).enumerate() {
        let hi = hex_nibble(chunk[0]);
        let lo = hex_nibble(chunk[1]);
        out[index] = (hi << 4) | lo;
    }
    Some(out)
}

fn hex_nibble(byte: u8) -> u8 {
    match byte {
        b'0'..=b'9' => byte - b'0',
        _ => byte - b'a' + 10,
    }
}

/// The span kinds the harness emits. Functions are internal; the two
/// outbound platform calls are clients.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SpanKind {
    #[default]
    Internal,
    Client,
}

impl SpanKind {
    /// The OTLP enum value.
    fn code(self) -> u8 {
        match self {
            SpanKind::Internal => 1,
            SpanKind::Client => 3,
        }
    }
}

/// A scalar attribute value. Nothing else leaves the process.
#[derive(Debug, Clone, PartialEq)]
pub enum AttrValue {
    Str(String),
    Int(i64),
    Float(f64),
    Bool(bool),
}

/// One closed span, ready to serialize.
#[derive(Debug, Clone, PartialEq)]
pub struct FinishedSpan {
    pub trace_id: TraceId,
    pub span_id: SpanId,
    pub parent_span_id: Option<SpanId>,
    pub name: &'static str,
    pub kind: SpanKind,
    pub start: SystemTime,
    pub end: SystemTime,
    pub attributes: Vec<(String, AttrValue)>,
}

impl FinishedSpan {
    /// The `error.type` attribute, which marks the span's status as an error.
    fn error_type(&self) -> Option<&str> {
        self.attributes.iter().find_map(|(key, value)| match value {
            AttrValue::Str(text) if key == "error.type" => Some(text.as_str()),
            _ => None,
        })
    }
}

/// True for an attribute key the platform accepts. This is the platform's
/// allowlist applied at the source: a key that fails here is never
/// serialized, so a field name typo cannot leak a value through.
pub fn allowed_attribute_key(key: &str) -> bool {
    const PREFIXES: [&str; 5] = ["agent.", "tokens.", "mcp.", "rpc.", "gen_ai.usage."];
    const EXACT: [&str; 2] = ["error.type", "http.response.status_code"];
    let body_ok = |rest: &str| {
        !rest.is_empty()
            && rest.bytes().all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'.'))
    };
    EXACT.contains(&key)
        || PREFIXES.iter().any(|prefix| key.strip_prefix(prefix).is_some_and(body_ok))
}

/// Cuts a string at the byte cap on a character boundary.
pub fn truncate_utf8(value: &str) -> String {
    if value.len() <= MAX_STRING_BYTES {
        return value.to_owned();
    }
    let mut end = MAX_STRING_BYTES;
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    value[..end].to_owned()
}

/// Serializes spans as the OTLP/JSON document the relay accepts: one
/// resource and one scope, both named `agrt` (the guest runtime), with every
/// span. Nanosecond timestamps and integers are
/// decimal strings, as the OTLP/JSON mapping requires for 64-bit values.
pub fn to_otlp_json(spans: &[FinishedSpan], service_version: &str) -> Value {
    let spans: Vec<Value> = spans.iter().map(span_json).collect();
    json!({
        "resourceSpans": [{
            "resource": { "attributes": [
                { "key": "service.name", "value": { "stringValue": "agrt" } },
                { "key": "service.version", "value": { "stringValue": service_version } },
            ]},
            "scopeSpans": [{
                "scope": { "name": "agrt" },
                "spans": spans,
            }],
        }],
    })
}

fn span_json(span: &FinishedSpan) -> Value {
    let attributes: Vec<Value> = span
        .attributes
        .iter()
        .map(|(key, value)| json!({ "key": key, "value": attr_json(value) }))
        .collect();
    let status = match span.error_type() {
        Some(error) => json!({ "code": 2, "message": error }),
        None => json!({ "code": 1 }),
    };
    json!({
        "traceId": span.trace_id.to_string(),
        "spanId": span.span_id.to_string(),
        "parentSpanId": span.parent_span_id.map(|id| id.to_string()).unwrap_or_default(),
        "name": span.name,
        "kind": span.kind.code(),
        "startTimeUnixNano": unix_nanos(span.start),
        "endTimeUnixNano": unix_nanos(span.end),
        "attributes": attributes,
        "status": status,
    })
}

fn attr_json(value: &AttrValue) -> Value {
    match value {
        AttrValue::Str(text) => json!({ "stringValue": text }),
        AttrValue::Int(number) => json!({ "intValue": number.to_string() }),
        AttrValue::Float(number) => json!({ "doubleValue": number }),
        AttrValue::Bool(flag) => json!({ "boolValue": flag }),
    }
}

/// Nanoseconds since the Unix epoch as a decimal string; a clock before the
/// epoch renders as zero rather than failing the batch.
fn unix_nanos(time: SystemTime) -> String {
    time.duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_nanos().to_string())
        .unwrap_or_else(|_| "0".to_owned())
}
