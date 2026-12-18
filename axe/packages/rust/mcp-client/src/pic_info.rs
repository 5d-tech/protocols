//! Read the pinned session resource without changing the legacy RunInfo API.
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::{McpClient, McpError, RunInfo, runtime_version_from};

const PINNED: &str = "pic://info/v3";

/// Original version-specific fields, including model schemas and provider extensions.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PicInfoV3 {
    pub schema_version: u32,
    pub runtime_version: String,
    pub session: Session,
    pub models: Map<String, Value>,
    pub capabilities: Map<String, Value>,
    pub storage: Storage,
    pub grants: Map<String, Value>,
    pub requestable: Map<String, Value>,
    pub network: Option<Network>,
    #[serde(flatten)]
    pub extensions: Map<String, Value>,
}

/// Runtime identity, not a Portal conversation identifier.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub id: String,
    pub agent_id: Option<String>,
    /// Opaque identifier scoped to this person and agent, when available.
    pub user_id: Option<String>,
    pub user_time_zone: Option<String>,
}

/// Folder persistence, independent of local file tools.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Storage {
    pub enabled: bool,
    pub schema_version: Option<u32>,
    pub state: Option<Map<String, Value>>,
    pub quotas: Option<Map<String, Value>>,
}

/// Direct network mode. A missing section means unknown.
#[derive(Debug, Deserialize)]
pub struct Network {
    pub internet: bool,
}

/// Which contract the provider actually supplied.
#[derive(Debug)]
pub enum PicInfo {
    V3(Box<PicInfoV3>),
    Legacy(Box<RunInfo>),
}

/** Decode only the pinned schema, never interpreting corrupt data as a legacy response. */
fn decode(value: Value) -> Result<PicInfo, McpError> {
    let info: PicInfoV3 = serde_json::from_value(value)
        .map_err(|e| McpError::transport(format!("malformed PIC info: {e}"), None))?;
    if info.schema_version != 3
        || runtime_version_from(None, Some(&info.runtime_version)).is_none()
        || (info.storage.enabled
            && (info.storage.schema_version != Some(3)
                || info.storage.state.is_none()
                || info.storage.quotas.is_none()))
    {
        return Err(McpError::transport("invalid PIC info v3", None));
    }
    Ok(PicInfo::V3(Box::new(info)))
}

impl McpClient {
    /// Use the old resource only when the pinned URI is unavailable.
    pub async fn read_pic_info(&self) -> Result<PicInfo, McpError> {
        match self.read_json_resource(PINNED).await {
            Ok(value) => return decode(value),
            Err(e) if e.code == Some(-32002) && matches!(e.status, Some(200 | 404)) => (),
            Err(e) if e.code == Some(-32602) && e.status == Some(200) => {
                // Older local providers return InvalidParams for unknown resources.
                let listing = self.rpc("resources/list", None, Map::new()).await?;
                let mut uris = listing["resources"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|item| item["uri"].as_str());
                if !listing["nextCursor"].is_null()
                    || uris.clone().any(|uri| uri == PINNED)
                    || !uris.any(|uri| uri == "rt://info")
                {
                    return Err(e);
                }
            }
            Err(e) => return Err(e),
        }
        let info = self.read_run_info().await?;
        if info.version != 2 {
            return Err(McpError::transport("unsupported legacy info version", None));
        }
        Ok(PicInfo::Legacy(Box::new(info)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_shape_and_version() {
        let cases: Value =
            serde_json::from_str(include_str!("../../../../specs/pic-info-vectors.json")).unwrap();
        let mut doc = cases["v3"].clone();
        let PicInfo::V3(info) = decode(doc.clone()).unwrap() else { panic!() };
        assert_eq!(info.session.id, "session-1");
        assert_eq!(info.session.user_id.as_deref(), cases["userId"].as_str());
        assert_eq!(info.requestable["memory:shared"]["arguments"]["across_agents"], true);
        assert!(decode(cases["legacy"].clone()).is_err());
        doc["schemaVersion"] = Value::from(4);
        assert!(decode(doc).is_err());
    }
}
