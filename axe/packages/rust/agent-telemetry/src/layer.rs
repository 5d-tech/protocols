//! The `tracing` layer that turns spans into [`FinishedSpan`] records.
//!
//! The layer accepts spans only from this workspace's crates — `tracing` is
//! also used by hyper and rustls, and their spans are noise here — and only
//! spans, never events. On creation it assigns ids: the trace id and parent
//! come from the enclosing span, or from an `otel.traceparent` field for a
//! turn's root (the platform-minted context), or are minted fresh for a span
//! outside any turn. On close it hands the record to a bounded channel with
//! `try_send`: a full queue drops the span and counts it, and no path here
//! can block the code that created the span.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime};

use tokio::sync::mpsc;
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::subscriber::Interest;
use tracing::{Metadata, Subscriber};
use tracing_subscriber::Layer;
use tracing_subscriber::layer::Context;

use crate::wire::{
    AttrValue, FinishedSpan, SpanId, SpanKind, TraceContext, allowed_attribute_key, new_span_id,
    new_trace_id, parse_traceparent, truncate_utf8,
};

/// The crates whose spans are recorded. Everything else is dropped at the
/// callsite, so an instrumented dependency costs nothing.
const RECORDED_CRATES: [&str; 3] = ["agrt", "mcp_client", "agent_telemetry"];

/// The field a turn's root span carries with the platform-minted context.
const TRACEPARENT_FIELD: &str = "otel.traceparent";
/// The field that marks an outbound platform call as a client span.
const KIND_FIELD: &str = "otel.kind";

/// A span that has started and not yet closed.
struct ActiveSpan {
    context: TraceContext,
    parent: Option<SpanId>,
    name: &'static str,
    kind: SpanKind,
    start: SystemTime,
    started: Instant,
    attributes: Vec<(String, AttrValue)>,
}

/// The layer. Clone-free: it is installed once and shared by the subscriber.
pub struct SpanLayer {
    active: Mutex<HashMap<u64, ActiveSpan>>,
    sink: mpsc::Sender<FinishedSpan>,
    dropped: Arc<AtomicU64>,
}

impl SpanLayer {
    /// Builds a layer that feeds `sink` and counts overflow on `dropped`.
    pub fn new(sink: mpsc::Sender<FinishedSpan>, dropped: Arc<AtomicU64>) -> Self {
        Self { active: Mutex::new(HashMap::new()), sink, dropped }
    }

    /// The trace context of an open span, for outbound propagation.
    pub fn context_of(&self, id: &Id) -> Option<TraceContext> {
        let active = self.active.lock().ok()?;
        active.get(&id.into_u64()).map(|span| span.context)
    }

    /// The context an enclosing span gives a new child.
    fn inherited(&self, id: &Id) -> Option<TraceContext> {
        self.context_of(id)
    }
}

fn recorded_target(target: &str) -> bool {
    RECORDED_CRATES.iter().any(|name| {
        target.strip_prefix(name).is_some_and(|rest| rest.is_empty() || rest.starts_with("::"))
    })
}

fn recorded(metadata: &Metadata<'_>) -> bool {
    metadata.is_span() && recorded_target(metadata.target())
}

impl<S: Subscriber> Layer<S> for SpanLayer {
    fn register_callsite(&self, metadata: &'static Metadata<'static>) -> Interest {
        if recorded(metadata) { Interest::always() } else { Interest::never() }
    }

    fn enabled(&self, metadata: &Metadata<'_>, _ctx: Context<'_, S>) -> bool {
        recorded(metadata)
    }

    fn on_new_span(&self, attrs: &Attributes<'_>, id: &Id, ctx: Context<'_, S>) {
        let mut fields = FieldCollector::default();
        attrs.record(&mut fields);

        // Explicit parent, else the contextually current span, else none.
        let parent_id = if let Some(parent) = attrs.parent() {
            Some(parent.clone())
        } else if attrs.is_contextual() {
            ctx.current_span().id().cloned()
        } else {
            None
        };
        let inherited = parent_id.as_ref().and_then(|parent| self.inherited(parent));

        let (context, parent) = match (inherited, fields.remote) {
            (Some(parent), _) => (
                TraceContext {
                    trace_id: parent.trace_id,
                    span_id: new_span_id(),
                    sampled: parent.sampled,
                },
                Some(parent.span_id),
            ),
            (None, Some(remote)) => (
                TraceContext {
                    trace_id: remote.trace_id,
                    span_id: new_span_id(),
                    sampled: remote.sampled,
                },
                Some(remote.span_id),
            ),
            (None, None) => (
                TraceContext { trace_id: new_trace_id(), span_id: new_span_id(), sampled: true },
                None,
            ),
        };

        let span = ActiveSpan {
            context,
            parent,
            name: attrs.metadata().name(),
            kind: fields.kind,
            start: SystemTime::now(),
            started: Instant::now(),
            attributes: fields.attributes,
        };
        if let Ok(mut active) = self.active.lock() {
            active.insert(id.into_u64(), span);
        }
    }

    fn on_record(&self, id: &Id, values: &Record<'_>, _ctx: Context<'_, S>) {
        let mut fields = FieldCollector::default();
        values.record(&mut fields);
        if let Ok(mut active) = self.active.lock()
            && let Some(span) = active.get_mut(&id.into_u64())
        {
            for (key, value) in fields.attributes {
                span.attributes.retain(|(existing, _)| existing != &key);
                span.attributes.push((key, value));
            }
        }
    }

    fn on_close(&self, id: Id, _ctx: Context<'_, S>) {
        let Some(span) =
            self.active.lock().ok().and_then(|mut active| active.remove(&id.into_u64()))
        else {
            return;
        };
        let end = span.start + span.started.elapsed();
        let finished = FinishedSpan {
            trace_id: span.context.trace_id,
            span_id: span.context.span_id,
            parent_span_id: span.parent,
            name: span.name,
            kind: span.kind,
            start: span.start,
            end,
            attributes: span.attributes,
        };
        if self.sink.try_send(finished).is_err() {
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// Collects a span's fields into scalar attributes. Keys that fail the
/// allowlist and values that are not scalars are dropped at the source; the
/// two `otel.*` control fields are consumed here and never serialized.
#[derive(Default)]
struct FieldCollector {
    attributes: Vec<(String, AttrValue)>,
    remote: Option<TraceContext>,
    kind: SpanKind,
}

impl FieldCollector {
    fn push(&mut self, field: &Field, value: AttrValue) {
        let key = field.name();
        if allowed_attribute_key(key) {
            self.attributes.push((key.to_owned(), value));
        }
    }
}

impl Visit for FieldCollector {
    fn record_f64(&mut self, field: &Field, value: f64) {
        if value.is_finite() {
            self.push(field, AttrValue::Float(value));
        }
    }

    fn record_i64(&mut self, field: &Field, value: i64) {
        self.push(field, AttrValue::Int(value));
    }

    fn record_u64(&mut self, field: &Field, value: u64) {
        self.push(field, AttrValue::Int(i64::try_from(value).unwrap_or(i64::MAX)));
    }

    fn record_bool(&mut self, field: &Field, value: bool) {
        self.push(field, AttrValue::Bool(value));
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        match field.name() {
            TRACEPARENT_FIELD => self.remote = parse_traceparent(value),
            KIND_FIELD => {
                if value == "client" {
                    self.kind = SpanKind::Client;
                }
            }
            _ => self.push(field, AttrValue::Str(truncate_utf8(value))),
        }
    }

    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        // `%value` (Display) and `?value` (Debug) both arrive here as the
        // formatted text. The key allowlist is the guard: a dynamic string is
        // kept only under a key the platform accepts, and cut at the byte cap.
        let text = format!("{value:?}");
        match field.name() {
            TRACEPARENT_FIELD | KIND_FIELD => self.record_str(field, text.trim_matches('"')),
            _ => self.push(field, AttrValue::Str(truncate_utf8(&text))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::TraceId;

    #[test]
    fn only_workspace_targets_are_recorded() {
        assert!(recorded_target("agrt"));
        assert!(recorded_target("agrt::boot_trace"));
        assert!(recorded_target("mcp_client::client"));
        assert!(!recorded_target("hyper::client"));
        assert!(!recorded_target("agrt_extra::x"));
        assert!(!recorded_target("rustls"));
    }

    #[test]
    fn trace_id_and_span_id_types_are_copyable_for_context() {
        let context =
            TraceContext { trace_id: TraceId([1; 16]), span_id: SpanId([2; 8]), sampled: true };
        let copy = context;
        assert_eq!(copy, context);
    }
}
