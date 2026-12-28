//! A minimal stateless MCP client for the PIC runtime profile (RT).
//!
//! Speaks MCP revision 2026-07-28 over plain HTTP: one POST per JSON-RPC
//! request, the modern `_meta` envelope on every call, no handshake, no
//! session. A lost response leaves the outcome unknown. Never replay a call
//! automatically.
//!
//! The profile's normative spec is `axe/specs/RuntimeMCP.md`; the server half
//! is part of the platform that hosts the agent.
//!
//! Two properties carry over from the rt.v1 client this replaces:
//!
//! - **Credential-free requests.** The capability token rides in the
//!   `authorization` header; no request body ever carries an identity.
//! - **The MRTR driver is MANUAL.** [`call_tool`](McpClient::call_tool)
//!   performs ONE round trip and surfaces `input_required` + `requestState`
//!   to the caller instead of retrying in-call: an owner approval can take
//!   minutes, and the harness parks the turn through its approval-resume
//!   machinery rather than holding a call open.

use std::sync::{Arc, RwLock};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

mod headers;
pub mod pic_info;
mod runtime_version;
mod transport;
pub use runtime_version::{pic_version_from, runtime_version_at_least, runtime_version_from};

/// The protocol revision this client speaks and asserts per request.
pub const PROTOCOL_REVISION: &str = "2026-07-28";

/// A refusal from the runtime, or a failure reaching it.
#[derive(Debug, Clone, thiserror::Error)]
#[error("{message}")]
pub struct McpError {
    /// JSON-RPC error code, when the failure was an in-protocol error.
    pub code: Option<i64>,
    pub message: String,
    /// HTTP status, when the failure happened at the transport.
    pub status: Option<u16>,
}

impl McpError {
    fn transport(message: impl Into<String>, status: Option<u16>) -> Self {
        Self { code: None, message: message.into(), status }
    }

    /// The failure's class, for telemetry: never its message.
    pub fn class(&self) -> &'static str {
        match (self.code, self.status) {
            (Some(_), _) => "protocol",
            (None, Some(status)) if !(200..300).contains(&status) => "http_status",
            (None, _) => "transport",
        }
    }
}

// ---------------------------------------------------------------------------
// Run info (the rt://info resource shape)
// ---------------------------------------------------------------------------

/// Descriptive facts about this run. Never binding.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunFacts {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<String>,
    pub runtime_session_id: String,
}

/// The model pinned to this run, and how to sample it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelConfig {
    pub id: String,
    /// Explicit destination window, independent of summarizer capacity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_window: Option<u64>,
    /// Operator-attested request accounting for this exact model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_accounting: Option<ContextAccounting>,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<u32>,
    /// f64: a JSON number is a double, and narrowing perturbs the value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning: Option<Value>,
}

impl ModelConfig {
    /// True when the model may be sent images.
    pub fn supports_vision(&self) -> bool {
        self.capabilities.iter().any(|capability| capability == "vision")
    }
}

/// Explicit operator bounds for the selected destination model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ContextAccounting {
    /// Supported accounting algorithm identifier.
    pub kind: String,
    /// Additional request framing bound.
    pub framing_tokens: u64,
    /// Optional bound per image after provider image processing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub per_image_tokens: Option<u64>,
}

/// Runtime compaction service limits; none are destination model token limits.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeCompactionConfig {
    /// Maximum UTF8 request bytes.
    pub max_input_bytes: usize,
    /// Default UTF8 summary bytes.
    pub default_summary_bytes: usize,
    /// Maximum UTF8 summary bytes.
    pub max_summary_bytes: usize,
    /// Total runtime operation timeout.
    pub timeout_ms: u64,
    /// Server settings revision, used only to detect changed capabilities.
    pub config_revision: String,
}

/// Ceilings on one turn.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Budgets {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_tokens: Option<u64>,
    /// Absent means uncapped; must serialize as absent, never `null`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_cost_usd: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_steps: Option<u32>,
}

/// Limits on the shell tool.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BashToolConfig {
    pub timeout_ms: u64,
    pub output_cap_bytes: u64,
}

/// Limits on the structured file tools.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileToolConfig {
    pub enabled: bool,
    pub output_cap_bytes: u64,
}

/// The tool limits section.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolConfig {
    pub bash: BashToolConfig,
    pub files: FileToolConfig,
}

/// Prescriptive settings the harness obeys.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunConfig {
    /// Present if and only if the platform has runtime compaction configured.
    /// Availability is a platform configuration decision: there is no owner
    /// grant for it, and `grants` carries no compaction entry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compaction: Option<RuntimeCompactionConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<ModelConfig>,
    pub budgets: Budgets,
    pub tools: ToolConfig,
    /// The agent folders section (`config.files`), carried opaquely: absent
    /// when the runtime does not serve files, and decoded by the crate that
    /// owns the folders (`agent-files`) so this client stays ignorant of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files: Option<Value>,
}

/// One MCP connector snapshotted onto this run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConnectorGrant {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub approval: String,
}

/// The memory tier the launch granted ("none" | "owned" | "shared"). A tier
/// above "none" reads at that scope and writes its own memories — reading and
/// writing are one capability under the two-grant model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemoryGrants {
    pub tier: String,
}

/// Web capability grants.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WebGrants {
    pub search: bool,
}

/// User-summary capability grants (the rt://user-summary resource).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UserSummaryGrants {
    pub read: bool,
}

/// Pay capability grants.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PayGrants {
    pub spend: bool,
}

/// What the caller may use.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Grants {
    #[serde(default)]
    pub connectors: Vec<ConnectorGrant>,
    pub memory: MemoryGrants,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub web: Option<WebGrants>,
    #[serde(default, rename = "userSummary", skip_serializing_if = "Option::is_none")]
    pub user_summary: Option<UserSummaryGrants>,
    /// Absent on a server that predates pay = not granted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pay: Option<PayGrants>,
}

/// The run's description of itself, read from the `rt://info` resource.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunInfo {
    pub version: u32,
    /// The agrt compatibility date. Older hosts omit it.
    #[serde(
        rename = "runtimeVersion",
        default,
        deserialize_with = "runtime_version::read_date",
        skip_serializing_if = "Option::is_none"
    )]
    pub runtime_version: Option<String>,
    pub run: RunFacts,
    pub config: RunConfig,
    pub grants: Grants,
    /// Capability keys the run may ask its owner for mid-session
    /// (`"web:search"`, `"pay:spend"`, ...). Absent from older hosts, which
    /// offered nothing to ask for.
    #[serde(default)]
    pub requestable: Vec<String>,
}

// ---------------------------------------------------------------------------
// Tools
// ---------------------------------------------------------------------------

/// One tool from `tools/list`. Names arrive pre-partitioned by the profile
/// (first-party bare, third-party digest-suffixed) — there is NO client-side
/// naming pass anymore; every string is data, and third-party descriptions
/// carry the host's provenance framing already.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolDef {
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub input_schema: Option<Value>,
    /// Read PIC provenance and gating hints with [`runtime_meta`].
    #[serde(default, rename = "_meta")]
    pub meta: Option<Map<String, Value>>,
}

/// The `_meta` key of an approval's card in an `input_required` result
/// (RuntimeMCP.md, "Approvals (MRTR)"), without its prefix.
pub const APPROVAL_CARD_META: &str = "card";

/// One `_meta` value of the runtime profile, by its name without the prefix
/// (`card`, `grant`, ...). See RuntimeMCP.md, "Identity and `_meta`".
pub fn runtime_meta<'a>(meta: &'a Map<String, Value>, name: &str) -> Option<&'a Value> {
    ["pic", "agrt", "agency.rt"]
        .iter()
        .find_map(|prefix| meta.get(&format!("{prefix}/{name}")).filter(|value| !value.is_null()))
}

/// The outcome of one `tools/call` round trip.
#[derive(Debug, Clone, PartialEq)]
pub enum ToolCallOutcome {
    /// The tool ran (or refused in-band via `is_error`).
    Complete { content: Vec<Value>, structured: Option<Value>, is_error: bool },
    /// The server needs another round trip — for the runtime profile, an
    /// owner approval pending out-of-band. Retry the ORIGINAL call echoing
    /// `request_state`; the caller owns pacing and parking. `card` is the
    /// approval's card when `_meta["pic/card"]` holds an object. A
    /// caller that opens a Portal block for the wait copies it unchanged
    /// into the block's `payload.card`.
    InputRequired { request_state: Option<String>, card: Option<Map<String, Value>> },
}

impl ToolCallOutcome {
    /// Reads one `tools/call` result: `input_required` parks the call, and
    /// anything else is a completed call (an in-band refusal sets `is_error`).
    pub fn from_result(result: &Value) -> Self {
        if result.get("resultType").and_then(Value::as_str) == Some("input_required") {
            return Self::InputRequired {
                request_state: result
                    .get("requestState")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                card: result
                    .get("_meta")
                    .and_then(Value::as_object)
                    .and_then(|meta| runtime_meta(meta, APPROVAL_CARD_META))
                    .and_then(Value::as_object)
                    .cloned(),
            };
        }
        Self::Complete {
            content: result.get("content").and_then(Value::as_array).cloned().unwrap_or_default(),
            structured: result.get("structuredContent").cloned(),
            is_error: result.get("isError").and_then(Value::as_bool).unwrap_or(false),
        }
    }
}

/// What `server/discover` reports.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Discovered {
    #[serde(default)]
    pub supported_versions: Vec<String>,
}

// ---------------------------------------------------------------------------
// Client
// ---------------------------------------------------------------------------

/// How to reach the runtime profile server.
#[derive(Debug, Clone)]
pub struct McpConfig {
    /// The MCP endpoint, used verbatim (in an axe sandbox: `<PIC_URL>/mcp`).
    pub endpoint: String,
    /// The per-session capability token (`PIC_AUTH_TOKEN`).
    pub token: Option<String>,
    /// Per-request timeout. `None` leaves a call unbounded — right for tool
    /// calls whose legitimate duration is the upstream's to decide.
    pub timeout: Option<Duration>,
}

impl McpConfig {
    /// Read PIC settings. A broker-only launch has no MCP endpoint.
    pub fn from_env() -> Result<Option<Self>, McpError> {
        Self::from_reader(|key| std::env::var(key).ok())
    }

    /// Resolve a supplied launch environment without mutating the process.
    pub fn from_reader(read: impl Fn(&str) -> Option<String>) -> Result<Option<Self>, McpError> {
        let value = |key: &str| read(key).map(|v| v.trim().to_owned()).filter(|v| !v.is_empty());
        let setting = |key: &str, legacy: &str| match (value(key), value(legacy)) {
            (Some(a), Some(b)) if a != b => {
                Err(McpError::transport(format!("Conflicting {key} and {legacy} settings"), None))
            }
            (current, previous) => Ok(current.or(previous)),
        };
        let Some(root) = setting("PIC_URL", "RT_URL")? else { return Ok(None) };
        let token = setting("PIC_AUTH_TOKEN", "AGRT_AUTH_TOKEN")?
            .ok_or_else(|| McpError::transport("Missing PIC_AUTH_TOKEN", None))?;
        Ok(Some(Self {
            endpoint: format!("{}/mcp", root.trim_end_matches('/')),
            token: Some(token),
            timeout: None,
        }))
    }
}

/// Renders the caller's current trace context as a `traceparent` header value,
/// or `None` when there is none. Supplied by the harness so this crate stays
/// free of any tracing pipeline of its own.
pub type TraceContextSource = Arc<dyn Fn() -> Option<String> + Send + Sync>;

/// One endpoint and the header annotations from its latest tool listing.
pub struct McpClient {
    endpoint: String,
    token: Option<String>,
    http: reqwest::Client,
    timeout: Option<Duration>,
    trace_context: Option<TraceContextSource>,
    catalog: RwLock<Option<headers::Catalog>>,
}

impl McpClient {
    /// Builds a client for one endpoint.
    pub fn new(config: McpConfig) -> Self {
        Self {
            endpoint: config.endpoint,
            token: config.token,
            http: reqwest::Client::new(),
            timeout: config.timeout,
            trace_context: None,
            catalog: RwLock::new(None),
        }
    }

    /// Sends a `traceparent` header from `source` on every request, so the
    /// runtime's server span joins the span that made the call.
    pub fn with_trace_context(mut self, source: TraceContextSource) -> Self {
        self.trace_context = Some(source);
        self
    }

    /// One JSON-RPC round trip with the modern envelope and the required
    /// Streamable HTTP headers. `name` fills `Mcp-Name` for named operations.
    #[tracing::instrument(
        skip_all,
        name = "mcp.rpc",
        fields(
            otel.kind = "client",
            mcp.method = method,
            mcp.tool = tracing::field::Empty,
            http.response.status_code = tracing::field::Empty,
            error.type = tracing::field::Empty,
        )
    )]
    async fn rpc(
        &self,
        method: &str,
        name: Option<&str>,
        params: Map<String, Value>,
    ) -> Result<Value, McpError> {
        if let Some(name) = name {
            tracing::Span::current().record("mcp.tool", name);
        }
        let result = self.rpc_inner(method, name, params).await;
        if let Err(error) = &result {
            tracing::Span::current().record("error.type", error.class());
        }
        result
    }

    /// The round trip itself; `rpc` wraps it in the span.
    async fn rpc_inner(
        &self,
        method: &str,
        name: Option<&str>,
        mut params: Map<String, Value>,
    ) -> Result<Value, McpError> {
        params.insert(
            "_meta".into(),
            json!({
                "io.modelcontextprotocol/protocolVersion": PROTOCOL_REVISION,
                "io.modelcontextprotocol/clientCapabilities": {},
                "io.modelcontextprotocol/clientInfo": {
                    "name": "agency-agrt",
                    "version": env!("CARGO_PKG_VERSION"),
                },
            }),
        );
        let id = uuid::Uuid::new_v4().to_string();
        let body = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": Value::Object(params),
        });

        let mut request = self
            .http
            .post(&self.endpoint)
            .header("content-type", "application/json")
            .header("accept", "application/json, text/event-stream")
            .header("mcp-protocol-version", PROTOCOL_REVISION)
            .header("mcp-method", method)
            .json(&body);
        if let Some(name) = name {
            request = request.header("mcp-name", transport::header_value(name));
            if method == "tools/call"
                && let Some(catalog) = self.catalog.read().expect("catalog lock").as_ref()
            {
                request = request.headers(catalog.headers(name, &body["params"]["arguments"])?);
            }
        }
        if let Some(token) = &self.token {
            request = request.bearer_auth(token);
        }
        if let Some(timeout) = self.timeout {
            request = request.timeout(timeout);
        }
        if let Some(traceparent) = self.trace_context.as_ref().and_then(|source| source()) {
            request = request.header("traceparent", traceparent);
        }

        let response =
            request.send().await.map_err(|error| McpError::transport(error.to_string(), None))?;
        let status = response.status().as_u16();
        tracing::Span::current().record("http.response.status_code", u64::from(status));
        transport::reply(response, &id).await
    }

    /// Probes the endpoint: confirms the token is accepted and the profile
    /// revision is served. The discover call is the card's successor.
    pub async fn discover(&self) -> Result<Discovered, McpError> {
        let result = self.rpc("server/discover", None, Map::new()).await?;
        serde_json::from_value(result)
            .map_err(|error| McpError::transport(format!("malformed discover: {error}"), None))
    }

    /// Lists the tools this run's grants allow, pre-named by the profile.
    pub async fn list_tools(&self) -> Result<Vec<ToolDef>, McpError> {
        let result = self.rpc("tools/list", None, Map::new()).await?;
        let tools = result.get("tools").cloned().unwrap_or(Value::Array(vec![]));
        let mut tools = serde_json::from_value(tools)
            .map_err(|error| McpError::transport(format!("malformed tools: {error}"), None))?;
        let catalog = headers::Catalog::from_listing(&mut tools);
        *self.catalog.write().expect("catalog lock") = Some(catalog);
        Ok(tools)
    }

    /// One `tools/call` round trip. `request_state` echoes a prior
    /// `input_required` state — the manual MRTR retry.
    pub async fn call_tool(
        &self,
        name: &str,
        arguments: Value,
        request_state: Option<&str>,
    ) -> Result<ToolCallOutcome, McpError> {
        // A restored approval can be the first call on a fresh client.
        if self.catalog.read().expect("catalog lock").is_none() {
            self.list_tools().await?;
        }
        let mut params = Map::new();
        params.insert("name".into(), Value::from(name));
        params.insert("arguments".into(), arguments);
        if let Some(state) = request_state {
            params.insert("requestState".into(), Value::from(state));
        }
        let result = self.rpc("tools/call", Some(name), params).await?;
        Ok(ToolCallOutcome::from_result(&result))
    }

    /// Sends one JSON-RPC request and returns its `result` unchanged. For a
    /// caller that must see exactly what the server sent — a diagnostic
    /// agent, or a method this client has no typed wrapper for, such as
    /// `resources/list`. `name` fills `Mcp-Name` for named operations.
    pub async fn request(
        &self,
        method: &str,
        name: Option<&str>,
        params: Map<String, Value>,
    ) -> Result<Value, McpError> {
        self.rpc(method, name, params).await
    }

    /// Reads one resource and returns its matching text content parsed as JSON.
    pub async fn read_json_resource(&self, uri: &str) -> Result<Value, McpError> {
        let mut params = Map::new();
        params.insert("uri".into(), Value::from(uri));
        let result = self.rpc("resources/read", Some(uri), params).await?;
        let text = result
            .get("contents")
            .and_then(Value::as_array)
            .and_then(|contents| contents.iter().find(|item| item["uri"] == uri))
            .and_then(|entry| entry.get("text"))
            .and_then(Value::as_str)
            .ok_or_else(|| McpError::transport("resource carried no text content", None))?;
        serde_json::from_str(text)
            .map_err(|error| McpError::transport(format!("malformed resource: {error}"), None))
    }

    /// Reads the run description from `rt://info`.
    pub async fn read_run_info(&self) -> Result<RunInfo, McpError> {
        let value = self.read_json_resource("rt://info").await?;
        serde_json::from_value(value)
            .map_err(|error| McpError::transport(format!("malformed run info: {error}"), None))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pic_config_reads_either_launcher_and_rejects_conflicts() {
        for (url, token) in [("PIC_URL", "PIC_AUTH_TOKEN"), ("RT_URL", "AGRT_AUTH_TOKEN")] {
            let env = std::collections::HashMap::from([(url, "https://host/"), (token, "secret")]);
            let config =
                McpConfig::from_reader(|key| env.get(key).map(|v| v.to_string())).unwrap().unwrap();
            assert_eq!(config.endpoint, "https://host/mcp");
            assert_eq!(config.token.as_deref(), Some("secret"));
        }
        assert!(McpConfig::from_reader(|_| None).unwrap().is_none());
        let error = McpConfig::from_reader(|key| Some(key.to_owned())).unwrap_err();
        assert_eq!(error.message, "Conflicting PIC_URL and RT_URL settings");
        let error = McpConfig::from_reader(|key| match key {
            "PIC_URL" => Some("https://host".into()),
            "PIC_AUTH_TOKEN" => Some("secret".into()),
            "AGRT_AUTH_TOKEN" => Some("other".into()),
            _ => None,
        })
        .unwrap_err();
        assert_eq!(error.message, "Conflicting PIC_AUTH_TOKEN and AGRT_AUTH_TOKEN settings");
    }

    #[test]
    fn a_run_description_parses_and_absent_web_reads_as_none() {
        let info: RunInfo = serde_json::from_str(
            r#"{
                "version": 2,
                "run": { "runtimeSessionId": "rs1" },
                "config": {
                    "budgets": {},
                    "tools": {
                        "bash": { "timeoutMs": 1000, "outputCapBytes": 4096 },
                        "files": { "enabled": true, "outputCapBytes": 4096 }
                    }
                },
                "grants": { "connectors": [], "memory": { "tier": "shared" } }
            }"#,
        )
        .expect("parse");
        assert_eq!(info.grants.web, None);
        assert_eq!(info.runtime_version, None);
        // A document that predates the grant reads as not granted, like web.
        assert_eq!(info.grants.user_summary, None);
        assert_eq!(info.grants.memory.tier, "shared");
        // Absent means uncapped, never zero.
        assert_eq!(info.config.budgets.turn_cost_usd, None);
        // A host from before dynamic grants offered nothing to ask for.
        assert!(info.requestable.is_empty());
    }

    #[test]
    fn requestable_capabilities_parse_when_present() {
        let info: RunInfo = serde_json::from_str(
            r#"{
                "version": 2,
                "runtimeVersion": "2026-12-11",
                "run": { "runtimeSessionId": "rs1" },
                "config": {
                    "budgets": {},
                    "tools": {
                        "bash": { "timeoutMs": 1000, "outputCapBytes": 4096 },
                        "files": { "enabled": true, "outputCapBytes": 4096 }
                    }
                },
                "grants": { "connectors": [], "memory": { "tier": "owned" } },
                "requestable": ["web:search", "pay:spend"]
            }"#,
        )
        .expect("parse");
        assert_eq!(info.version, 2);
        assert_eq!(info.runtime_version.as_deref(), Some("2026-12-11"));
        assert_eq!(info.requestable, vec!["web:search", "pay:spend"]);
    }

    #[test]
    fn compaction_limits_parse_from_config_with_no_grant_entry() {
        // A configured platform puts the limits under `config.compaction` and
        // nothing under `grants`; an unconfigured one omits the section.
        let info: RunInfo = serde_json::from_str(
            r#"{
                "version": 2,
                "run": { "runtimeSessionId": "rs1" },
                "config": {
                    "compaction": {
                        "maxInputBytes": 4194304,
                        "defaultSummaryBytes": 1024,
                        "maxSummaryBytes": 65536,
                        "timeoutMs": 2000,
                        "configRevision": "rev-1"
                    },
                    "model": {
                        "id": "m",
                        "contextWindow": 60000,
                        "contextAccounting": { "kind": "utf8-bytes-v1", "framingTokens": 32 }
                    },
                    "budgets": {},
                    "tools": {
                        "bash": { "timeoutMs": 1000, "outputCapBytes": 4096 },
                        "files": { "enabled": true, "outputCapBytes": 4096 }
                    }
                },
                "grants": { "connectors": [], "memory": { "tier": "none" } }
            }"#,
        )
        .expect("parse");
        let limits = info.config.compaction.expect("configured");
        assert_eq!(limits.max_input_bytes, 4_194_304);
        assert_eq!(limits.config_revision, "rev-1");
        assert_eq!(info.config.model.and_then(|model| model.context_window), Some(60000));
    }

    #[test]
    fn a_user_summary_grant_parses() {
        let grants: Grants = serde_json::from_str(
            r#"{
                "connectors": [],
                "memory": { "tier": "none" },
                "userSummary": { "read": true }
            }"#,
        )
        .expect("parse");
        assert_eq!(grants.user_summary, Some(UserSummaryGrants { read: true }));
    }

    #[test]
    fn tool_defs_parse_with_vendor_meta() {
        let tools: Vec<ToolDef> = serde_json::from_str(
            r#"[{
                "name": "mcp_3p_linear_list_issues_abcdef0123456789",
                "description": "Third-party tool from the 'Linear' connector; ...",
                "inputSchema": { "type": "object" },
                "_meta": { "agency.rt/origin": "external", "agency.rt/approval": "gated" }
            }]"#,
        )
        .expect("parse");
        let meta = tools[0].meta.as_ref().expect("meta");
        assert_eq!(meta.get("agency.rt/approval"), Some(&Value::from("gated")));
    }

    /// An `input_required` result keeps its request state and the approval's
    /// card; a card that is not an object is dropped.
    #[test]
    fn an_input_required_result_carries_the_approval_card() {
        let card = serde_json::json!({ "title": "Send an email", "text": "to: team" });
        let parked = serde_json::json!({
            "resultType": "input_required",
            "requestState": "ap-1",
            "_meta": { "agency.rt/card": card },
        });
        assert_eq!(
            ToolCallOutcome::from_result(&parked),
            ToolCallOutcome::InputRequired {
                request_state: Some("ap-1".into()),
                card: card.as_object().cloned(),
            }
        );
        let malformed = serde_json::json!({
            "resultType": "input_required",
            "requestState": "ap-1",
            "_meta": { "agency.rt/card": "Send an email" },
        });
        assert_eq!(
            ToolCallOutcome::from_result(&malformed),
            ToolCallOutcome::InputRequired { request_state: Some("ap-1".into()), card: None }
        );
    }

    /// axe/specs/approval-result-vectors.json: the Portal block payload made
    /// from each `tools/call` result, with both `_meta` key names.
    #[test]
    fn approval_result_vectors() {
        let file: Value =
            serde_json::from_str(include_str!("../../../../specs/approval-result-vectors.json"))
                .expect("the vectors file is JSON");
        let vectors = file["vectors"].as_array().expect("vectors");
        assert!(vectors.len() > 5);
        for vector in vectors {
            let block = match ToolCallOutcome::from_result(&vector["result"]) {
                ToolCallOutcome::InputRequired { request_state: Some(state), card } => {
                    let mut payload = Map::new();
                    payload.insert("approvalId".into(), Value::from(state));
                    if let Some(card) = card {
                        payload.insert("card".into(), Value::Object(card));
                    }
                    Value::Object(payload)
                }
                _ => Value::Null,
            };
            assert_eq!(block, vector["block"], "{}", vector["name"]);
        }
    }
}
