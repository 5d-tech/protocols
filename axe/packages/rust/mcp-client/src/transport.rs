//! One bounded response per POST. Dropping the future drops the HTTP body.
use super::McpError;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::Value;

// Room for web_fetch's 30 MiB binary result after base64 and JSON framing.
const MAX_BYTES: usize = 64 * 1024 * 1024;

/// Escape unsafe UTF-8 and strings that would be mistaken for encoded values.
pub(super) fn header_value(name: &str) -> String {
    if name.trim() == name
        && name.bytes().all(|b| matches!(b, b'\t' | b' '..=b'~'))
        && !(name.starts_with("=?base64?") && name.ends_with("?="))
    {
        name.to_owned()
    } else {
        format!("=?base64?{}?=", STANDARD.encode(name))
    }
}

/// Keep raw bytes until the event boundary so a chunk may split any code point.
#[derive(Default)]
struct Events {
    line: Vec<u8>,
    data: Vec<u8>,
    after_cr: bool,
}

/// Consume data lines, ignoring comments and event metadata.
impl Events {
    fn push(&mut self, chunk: &[u8]) -> Result<Option<Value>, serde_json::Error> {
        for &byte in chunk {
            let skip = self.after_cr && byte == b'\n';
            self.after_cr = byte == b'\r';
            if skip {
                continue;
            }
            if !matches!(byte, b'\r' | b'\n') {
                self.line.push(byte);
            } else if self.line.is_empty() {
                if let Some(reply) = self.dispatch()? {
                    return Ok(Some(reply));
                }
            } else {
                let line = self.line.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&self.line);
                if let Some(data) = line.strip_prefix(b"data:") {
                    self.data.extend_from_slice(data.strip_prefix(b" ").unwrap_or(data));
                    self.data.push(b'\n');
                } else if line == b"data" {
                    self.data.push(b'\n');
                }
                self.line.clear();
            }
        }
        Ok(None)
    }

    /// Only a blank line commits an event. Notifications precede the final reply.
    fn dispatch(&mut self) -> Result<Option<Value>, serde_json::Error> {
        if self.data.is_empty() {
            return Ok(None);
        }
        self.data.pop();
        if self.data.is_empty() {
            return Ok(None);
        }
        let body: Value = serde_json::from_slice(&self.data)?;
        self.data.clear();
        if body.get("id").is_none()
            && body["method"].as_str().is_some_and(|m| m.starts_with("notifications/"))
        {
            return Ok(None);
        }
        Ok(Some(body))
    }
}

/// Read to the first complete reply, including on a stream that stays open.
async fn read(mut response: reqwest::Response) -> Result<Value, McpError> {
    let status = response.status().as_u16();
    let fail =
        |reason: &str| McpError::transport(format!("{reason}, outcome unknown"), Some(status));
    let streaming = response
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("text/event-stream"));
    let mut bytes = 0;
    let mut events = Events::default();
    let mut json = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|error| {
        fail(if error.is_timeout() { "runtime timed out" } else { "runtime response interrupted" })
    })? {
        bytes += chunk.len();
        if bytes > MAX_BYTES {
            return Err(fail("runtime response too large"));
        }
        if !streaming {
            json.extend_from_slice(&chunk);
        } else if let Some(reply) =
            events.push(&chunk).map_err(|_| fail("invalid runtime event"))?
        {
            return Ok(reply);
        }
    }
    if streaming {
        return Err(fail("runtime stream ended before the reply"));
    }
    serde_json::from_slice(&json).map_err(|_| fail("unreadable answer"))
}

/// Preserve HTTP errors even when a gateway supplies no JSON-RPC body.
pub(super) async fn reply(response: reqwest::Response, id: &str) -> Result<Value, McpError> {
    let status = response.status().as_u16();
    let ok = response.status().is_success();
    let http_error =
        || McpError::transport(format!("the runtime answered HTTP {status}"), Some(status));
    let body = match read(response).await {
        Ok(body) => body,
        Err(_) if !ok => return Err(http_error()),
        Err(error) => return Err(error),
    };
    if !ok && !body["error"].is_object() {
        return Err(http_error());
    }
    if body["id"] != id {
        return Err(McpError::transport(
            "runtime reply id mismatch, outcome unknown",
            Some(status),
        ));
    }
    if body["jsonrpc"] != "2.0"
        || body.get("method").is_some()
        || (body.get("error").is_some() && body.get("result").is_some())
    {
        return Err(McpError::transport("invalid runtime reply, outcome unknown", Some(status)));
    }
    if let Some(error) = body.get("error") {
        let message = error["message"].as_str().unwrap_or("unnamed protocol error");
        return Err(McpError {
            code: error["code"].as_i64(),
            message: if ok {
                message.to_owned()
            } else {
                format!("the runtime answered HTTP {status}: {message}")
            },
            status: Some(status),
        });
    }
    if !body["result"].is_object() {
        return Err(McpError::transport("answer carried no result, outcome unknown", Some(status)));
    }
    let mut body = body;
    Ok(body["result"].take())
}
