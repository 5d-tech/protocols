# mcp-client (Rust)

A small Rust client for the runtime MCP profile ("RT"). An agent uses RT to
reach the tools its session may use beyond its own, such as web search,
memory, and services the user connected. The normative spec is
[RuntimeMCP.md](../../../specs/RuntimeMCP.md). The client speaks stateless
MCP over plain HTTP: one POST per JSON-RPC request, no session, and no
handshake. It sends the session's capability token as a bearer. A call to a
tool that needs the owner's approval does not wait: it returns
`InputRequired`, and the caller decides when to retry.

## Add it as a dependency

Nothing is published to crates.io yet. Clone this repository and use a path
dependency:

```toml
[dependencies]
mcp-client = { path = "../protocols/axe/packages/rust/mcp-client" }
```

## Usage

`McpConfig::from_env()` reads `PIC_URL` and `PIC_AUTH_TOKEN`. A broker-only run has no MCP endpoint.

```rust
use mcp_client::{McpClient, McpConfig, ToolCallOutcome, runtime_version_at_least, runtime_version_from};
use serde_json::json;

async fn search() -> Result<(), Box<dyn std::error::Error>> {
    let Some(config) = McpConfig::from_env()? else { return Ok(()) };
    let client = McpClient::new(config);

    // For pinned PIC information, use read_pic_info() and match PicInfo::V3 or Legacy.
    // The run description from `rt://info`: grants, budgets, and settings.
    let info = client.read_run_info().await?;
    let launch = std::env::var("PIC_VERSION").ok();
    let version = runtime_version_from(launch.as_deref(), info.runtime_version.as_deref());
    println!("supports 2026-12-11: {}", runtime_version_at_least(version, "2026-12-11"));
    println!("grants: {:?}", info.grants);

    for tool in client.list_tools().await? {
        println!("{}", tool.name);
    }

    match client.call_tool("web_search", json!({ "query": "agent protocols" }), None).await? {
        ToolCallOutcome::Complete { content, is_error, .. } => {
            println!("error: {is_error}, content: {content:?}");
        }
        ToolCallOutcome::InputRequired { request_state } => {
            // The owner has not approved the call yet. Retry the same call
            // later and pass `request_state.as_deref()` as the last argument.
            let _ = request_state;
        }
    }
    Ok(())
}
```

`McpClient::with_trace_context` adds a `traceparent` header to every
request, so the server's spans join the caller's trace.

## Test

From the repository root:

```sh
cargo test -p mcp-client
```
