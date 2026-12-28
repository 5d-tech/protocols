//! Compile tool input schemas once per listing. Only properties paths select arguments.
use super::{McpError, ToolDef, transport};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use serde_json::Value;
use std::collections::HashMap;

type Fields = HashMap<HeaderName, (Vec<String>, String)>;

/// Keep rejected names so a direct call cannot bypass discovery.
#[derive(Default)]
pub(super) struct Catalog(HashMap<String, Result<Fields, &'static str>>);

impl Catalog {
    /// Drop only malformed tools. Never log schemas or argument values.
    pub(super) fn from_listing(tools: &mut Vec<ToolDef>) -> Self {
        let mut catalog = Self::default();
        tools.retain(|tool| {
            let mut fields = Fields::new();
            let result =
                scan(tool.input_schema.as_ref().unwrap_or(&Value::Null), Some(&[]), &mut fields);
            if let Err(reason) = result {
                tracing::warn!(tool = %tool.name, reason, "Invalid x-mcp-header");
            }
            catalog.0.insert(tool.name.clone(), result.map(|()| fields));
            result.is_ok()
        });
        catalog
    }

    /// Read only the exact object keys from this round's arguments.
    pub(super) fn headers(&self, name: &str, args: &Value) -> Result<HeaderMap, McpError> {
        let mut headers = HeaderMap::new();
        let Some(fields) = self.0.get(name) else { return Ok(headers) };
        let fields = fields.as_ref().map_err(|reason| McpError::transport(*reason, None))?;
        for (header, (path, kind)) in fields {
            let Some(value) = path.iter().try_fold(args, |v, key| v.get(key.as_str())) else {
                continue;
            };
            let text = match (kind.as_str(), value) {
                (_, Value::Null) => continue,
                ("string", Value::String(s)) => transport::header_value(s),
                ("boolean", Value::Bool(b)) => b.to_string(),
                ("integer", Value::Number(n)) => {
                    let n = n
                        .as_f64()
                        .filter(|n| n.fract() == 0.0 && n.abs() <= 9_007_199_254_740_991.0)
                        .ok_or_else(|| McpError::transport("Invalid MCP header integer", None))?;
                    (n as i64).to_string()
                }
                _ => return Err(McpError::transport("Invalid MCP header argument", None)),
            };
            headers.insert(
                header.clone(),
                HeaderValue::from_str(&text)
                    .map_err(|_| McpError::transport("Invalid MCP header value", None))?,
            );
        }
        Ok(headers)
    }
}

/// A missing path means the schema is behind an array, reference or other
/// keyword. Still inspect those schemas for misplaced annotations.
fn scan(schema: &Value, path: Option<&[String]>, fields: &mut Fields) -> Result<(), &'static str> {
    let Some(object) = schema.as_object() else { return Ok(()) };
    if let Some(mark) = object.get("x-mcp-header") {
        let path = path.filter(|p| !p.is_empty()).ok_or("Invalid x-mcp-header path")?;
        let suffix = mark.as_str().filter(|s| !s.is_empty()).ok_or("Invalid x-mcp-header name")?;
        let header = HeaderName::from_bytes(format!("mcp-param-{suffix}").as_bytes())
            .map_err(|_| "Invalid x-mcp-header token")?;
        let kind = schema["type"]
            .as_str()
            .filter(|t| matches!(*t, "string" | "boolean" | "integer"))
            .ok_or("Invalid x-mcp-header type")?;
        if fields.insert(header, (path.to_vec(), kind.to_owned())).is_some() {
            return Err("Duplicate x-mcp-header");
        }
    }
    for (key, child) in object {
        match key.as_str() {
            "properties" | "$defs" | "definitions" | "patternProperties" | "dependentSchemas"
            | "dependencies" => {
                if let Some(map) = child.as_object() {
                    for (name, sub) in map {
                        let next = path.filter(|_| key == "properties").map(|p| {
                            let mut next = p.to_vec();
                            next.push(name.clone());
                            next
                        });
                        scan(sub, next.as_deref(), fields)?;
                    }
                }
            }
            "default" | "examples" | "enum" | "const" => {}
            _ => match child {
                Value::Array(items) => {
                    for item in items {
                        scan(item, None, fields)?;
                    }
                }
                _ => scan(child, None, fields)?,
            },
        }
    }
    Ok(())
}
