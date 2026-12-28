//! Replay the same replies and approval sequence as @5d-tech/agent-core over loopback HTTP.
use axum::{
    Json, Router,
    body::{Body, Bytes},
    http::HeaderMap,
    routing::post,
};
use futures_util::stream::{self, StreamExt};
use mcp_client::{McpClient, McpConfig, ToolCallOutcome};
use serde_json::{Map, Value, json};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::time::timeout;

/// Shared wire examples with an id placeholder for each independent request.
fn vectors() -> Value {
    serde_json::from_str(include_str!("../../../../specs/runtime-transport-vectors.json")).unwrap()
}

/// Bind an ephemeral server. Each test runtime owns its listener.
async fn client(app: Router, deadline: Duration) -> McpClient {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = format!("http://{}/mcp", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    McpClient::new(McpConfig { endpoint, token: None, timeout: Some(deadline) })
}

/// Send split bytes, then either close, exceed the bound or wait forever.
fn wire(vector: &Value, id: &Value) -> Body {
    let text = vector["wire"].as_str().unwrap().replace("$id", &id.to_string());
    let mut chunks: Vec<_> = text.bytes().map(|b| Bytes::from(vec![b])).collect();
    if vector["case"] == "oversize" {
        let chunk = Bytes::from(vec![b'a'; 1024 * 1024]);
        chunks.extend(std::iter::repeat_n(chunk, 64));
    }
    let parts = stream::iter(chunks.into_iter().map(Ok::<_, std::io::Error>));
    if vector["stall"] == true {
        Body::from_stream(parts.chain(stream::pending()))
    } else {
        Body::from_stream(parts)
    }
}

/// Each failure has its own replayable wire example, even if the server sent no result.
#[tokio::test]
async fn replies() {
    for vector in vectors()["replies"].as_array().unwrap() {
        let expected = vector["expect"].as_str().unwrap();
        let vector = vector.clone();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let requests = seen.clone();
        let app = Router::new().route(
            "/mcp",
            post(move |Json(body): Json<Value>| async move {
                requests.lock().unwrap().push(body.clone());
                (
                    [("content-type", vector["type"].as_str().unwrap().to_owned())],
                    wire(&vector, &body["id"]),
                )
            }),
        );
        let deadline = if expected == "timeout" {
            Duration::from_millis(200)
        } else {
            Duration::from_secs(15)
        };
        let rt = client(app, deadline).await;
        let result = timeout(
            if expected == "cancel" { Duration::from_millis(150) } else { Duration::from_secs(10) },
            rt.request(
                "tools/call",
                Some("send"),
                json!({"name":"send","arguments":{}}).as_object().unwrap().clone(),
            ),
        )
        .await;
        assert_eq!(seen.lock().unwrap().len(), 1, "{expected}");
        if expected == "cancel" {
            assert!(result.is_err());
            continue;
        }
        let reply = result.expect("must finish without waiting for EOF");
        match expected {
            "ok" => assert_eq!(reply.unwrap(), json!({"ok":"✓"})),
            "refused" => assert_eq!(reply.unwrap_err().code, Some(-32602)),
            "timeout" => assert_eq!(reply.unwrap_err().status, Some(200)),
            _ => {
                let error = reply.unwrap_err();
                assert!(error.message.contains(expected), "{expected}: {error}");
            }
        }
    }
}

/// The manual MRTR driver only echoes state returned by the preceding round.
async fn redeem(rt: &McpClient, approval: &Value, to: &str) {
    let mut state = None;
    let name = approval["name"].as_str().unwrap();
    let args = json!({"to":to});
    for next in approval["states"].as_array().unwrap() {
        let result = rt.call_tool(name, args.clone(), state.as_deref()).await.unwrap();
        let ToolCallOutcome::InputRequired { request_state, card } = result else {
            panic!("expected a wait")
        };
        assert_eq!(request_state, Some(format!("{}{to}", next.as_str().unwrap())));
        assert_eq!(card.as_ref(), approval["card"].as_object());
        state = request_state;
    }
    assert!(matches!(
        rt.call_tool(name, args, state.as_deref()).await.unwrap(),
        ToolCallOutcome::Complete { is_error: false, .. }
    ));
}

/// Cross two independent requests against a JSON-only provider.
#[tokio::test]
async fn approvals() {
    let fixture = vectors();
    let approval = &fixture["approval"];
    let seen = Arc::new(Mutex::new(Vec::new()));
    let requests = seen.clone();
    let app=Router::new().route("/mcp",post(move |headers:HeaderMap,Json(body):Json<Value>|async move{
        if body["method"] == "tools/list" {
            return Json(json!({"jsonrpc":"2.0","id":body["id"],"result":{"tools":[]}}));
        }
        let fixture=vectors();
        let approval=&fixture["approval"];
        let params=&body["params"];
        let to=params["arguments"]["to"].as_str().unwrap();
        let states=approval["states"].as_array().unwrap();
        let round=states.iter().position(|s|params["requestState"]==format!("{}{to}",s.as_str().unwrap())).map_or(0,|n|n+1);
        let result=match states.get(round) {
            Some(state)=>json!({"resultType":"input_required","requestState":format!("{}{to}",state.as_str().unwrap()),"_meta":{"pic/card":approval["card"]}}),
            None=>json!({"content":[]}),
        };
        requests.lock().unwrap().push((headers,body.clone(),round));
        Json(json!({"jsonrpc":"2.0","id":body["id"],"result":result}))
    }));
    let rt = client(app, Duration::from_secs(3)).await;
    tokio::join!(
        redeem(&rt, approval, approval["arguments"]["to"].as_str().unwrap()),
        redeem(&rt, approval, "other")
    );
    let mut ids = std::collections::HashSet::new();
    let mut executions = 0;
    for (headers, request, round) in seen.lock().unwrap().iter() {
        assert_eq!(headers["mcp-name"].to_str().unwrap(), approval["header"]);
        assert_eq!(request["method"], "tools/call");
        assert_eq!(request["params"]["name"], approval["name"]);
        assert!(ids.insert(request["id"].to_string()));
        if *round == 3 {
            executions += 1;
        }
    }
    assert_eq!(ids.len(), 8);
    assert_eq!(executions, 2);
}

/// Check every POST, including the first call on a client without a listing.
#[tokio::test]
async fn parameter_headers() {
    let cases: Value =
        serde_json::from_str(include_str!("../../../../specs/runtime-header-vectors.json"))
            .unwrap();
    let mut tools = cases["invalidTools"].as_array().unwrap().clone();
    tools.push(cases["tool"].clone());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let requests = seen.clone();
    let app = Router::new().route(
        "/mcp",
        post(move |headers: HeaderMap, Json(body): Json<Value>| async move {
            let result = if body["method"] == "tools/list" {
                json!({"tools":tools})
            } else {
                let params = &body["params"];
                let fields: Map<String, Value> = headers
                    .iter()
                    .filter(|(name, _)| name.as_str().starts_with("mcp-param-"))
                    .map(|(name, value)| (name.to_string(), json!(value.to_str().unwrap())))
                    .collect();
                requests.lock().unwrap().push((Value::Object(fields), params.clone()));
                let fixture = vectors();
                let states = fixture["approval"]["states"].as_array().unwrap();
                let round =
                    states.iter().position(|s| s == &params["requestState"]).map_or(0, |n| n + 1);
                match states.get(round) {
                    Some(state) => json!({"resultType":"input_required","requestState":state}),
                    None => json!({"content":[]}),
                }
            };
            Json(json!({"jsonrpc":"2.0","id":body["id"],"result":result}))
        }),
    );
    let rt = client(app, Duration::from_secs(3)).await;
    let name = cases["tool"]["name"].as_str().unwrap();
    let mut expected = Vec::new();
    for case in cases["requests"].as_array().unwrap() {
        let mut state = None;
        let args = &case["arguments"];
        let fixture = vectors();
        for next in fixture["approval"]["states"].as_array().unwrap().iter().chain([&Value::Null]) {
            let outcome = rt.call_tool(name, args.clone(), state.as_deref()).await.unwrap();
            let mut params = json!({"name":name,"arguments":args});
            if let Some(value) = state {
                params["requestState"] = json!(value);
            }
            expected.push((case["headers"].clone(), params));
            state = match outcome {
                ToolCallOutcome::InputRequired { request_state, .. } => request_state,
                ToolCallOutcome::Complete { is_error: false, .. } => None,
                _ => panic!("unexpected tool error"),
            };
            assert_eq!(json!(state), *next);
        }
    }
    let listed = rt.list_tools().await.unwrap();
    assert_eq!(listed.iter().map(|t| &t.name).collect::<Vec<_>>(), [name]);
    for invalid in cases["invalidTools"].as_array().unwrap() {
        assert!(rt.call_tool(invalid["name"].as_str().unwrap(), json!({}), None).await.is_err());
    }
    for args in cases["invalidArguments"].as_array().unwrap() {
        assert!(rt.call_tool(name, args.clone(), None).await.is_err());
    }
    let mut actual = seen.lock().unwrap();
    for (_, params) in actual.iter_mut() {
        params.as_object_mut().unwrap().remove("_meta");
    }
    assert_eq!(*actual, expected);
}
