# agent-telemetry (Rust)

This is a test-support crate, not an SDK. It serves Agency's guest runtime
(agrt): the list of crates whose spans it records is fixed in
`src/layer.rs` (`agrt`, `mcp_client` and `agent_telemetry`), and the OTLP
exporter names the service and scope `agrt`. An agent with other crate names
records nothing until that list changes.

In this repository only the tests of [`mcp-client`](../mcp-client) use it,
as a dev-dependency. They use it to check that the client sends a correct
W3C `traceparent` header and records the spans it should.

What it contains:

- `SpanLayer`, a `tracing` layer that captures finished spans as
  `wire::FinishedSpan` records. `span_layer()` returns the layer and the
  channel the spans arrive on.
- `current_traceparent()`, which renders the current span as a
  `traceparent` header value. `wire::parse_traceparent` and
  `wire::format_traceparent` read and write that header.
- An OTLP/JSON exporter (`install`) that a harness can use to send its
  spans to the runtime's telemetry relay. The rules a harness follows for
  that call are in Agency's host notes, [agency.md](../../../specs/agency.md). The relay
  itself is not part of the open specs.

## Add it as a dependency

Nothing is published to crates.io. Clone this repository and use a path
dependency, normally as a dev-dependency:

```toml
[dev-dependencies]
agent-telemetry = { path = "../protocols/axe/packages/rust/agent-telemetry" }
```

## Usage

The client tests install the layer as the global subscriber and read the
spans back.
See `tests/traceparent.rs` in `mcp-client` for a complete example.

```rust
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

let (layer, mut spans, _dropped) = agent_telemetry::span_layer();
tracing_subscriber::registry().with(layer).try_init()?;

// The target must name a recorded crate; the tests use `agrt::test`.
let root = tracing::info_span!(target: "agrt::test", "test.root");
let header = root.in_scope(agent_telemetry::current_traceparent);
// Pass `Arc::new(agent_telemetry::current_traceparent)` to a client's
// `with_trace_context`, run a call inside `root`, then read `spans.recv()`.
```

The layer records spans only from the crates in `RECORDED_CRATES`
(`agrt`, `mcp_client` and `agent_telemetry`), and only span fields whose keys pass the allowlist in
`src/wire.rs`.

## Test

From the repository root:

```sh
cargo test -p agent-telemetry
```
