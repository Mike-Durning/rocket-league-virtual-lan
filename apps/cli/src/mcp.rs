use anyhow::Result;
use rl_platform::EngineProfile;
use rl_protocol::{decode_operation, operations};
use serde_json::{Value, json};
use std::collections::HashMap;
use tokio::{
    io::{AsyncWriteExt, BufReader},
    sync::mpsc,
    task::JoinSet,
};

const MODERN: &str = "2026-07-28";
const LEGACY: &str = "2025-06-18";

pub(crate) async fn serve(profile: EngineProfile) -> Result<()> {
    let (send, mut replies) = mpsc::channel::<Value>(16);
    let writer = tokio::spawn(async move {
        let mut out = tokio::io::stdout();
        while let Some(reply) = replies.recv().await {
            let mut bytes = serde_json::to_vec(&reply)?;
            bytes.push(b'\n');
            out.write_all(&bytes).await?;
            out.flush().await?;
        }
        Ok::<_, anyhow::Error>(())
    });
    let (input_tx, mut input) = mpsc::channel(1);
    let reader = tokio::spawn(async move {
        let mut stdin = BufReader::new(tokio::io::stdin());
        while let Some(line) = crate::stdio::frame(&mut stdin).await? {
            if input_tx.send(line).await.is_err() {
                break;
            }
        }
        Ok::<_, anyhow::Error>(())
    });
    let mut calls = JoinSet::new();
    let mut active = HashMap::new();
    let mut initialized = false;
    let mut legacy_ready = false;
    loop {
        tokio::select! {
            biased;
            Some(Ok((id, reply))) = calls.join_next(), if !calls.is_empty() => {
                active.remove(&id);
                send.send(reply).await?;
            }
            next = input.recv() => {
                let Some(line) = next else { break };
                let rpc: Value = match serde_json::from_slice(&line) {
                    Ok(value) => value, Err(_) => { send.send(failure(Value::Null, -32700, "Invalid JSON")).await?; continue; }
                };
                let id = rpc["id"].clone();
                let method = rpc["method"].as_str().unwrap_or("");
                if rpc["jsonrpc"] != "2.0" || method.is_empty() || (rpc.get("id").is_some() && !valid_id(&id)) {
                    send.send(failure(id, -32600, "Invalid JSON-RPC request")).await?; continue;
                }
                if rpc.get("id").is_none() {
                    if method == "notifications/initialized" && initialized { legacy_ready = true; }
                    if method == "notifications/cancelled" {
                        let key = rpc["params"]["requestId"].to_string();
                        if let Some(handle) = active.remove(&key) { let handle: tokio::task::AbortHandle = handle; handle.abort(); }
                    }
                    continue;
                }
                let params = &rpc["params"];
                let meta = &params["_meta"];
                if method == "initialize" && meta["io.modelcontextprotocol/protocolVersion"].is_null() {
                    initialized = true;
                    send.send(json!({"jsonrpc":"2.0","id":id,"result":{"protocolVersion":LEGACY,"capabilities":{"tools":{}},"serverInfo":info()}})).await?;
                    continue;
                }
                let modern = !legacy_ready || meta.get("io.modelcontextprotocol/protocolVersion").is_some();
                if modern {
                    let Some(version) = meta["io.modelcontextprotocol/protocolVersion"].as_str() else {
                        send.send(failure(id,-32602,"Missing protocol version")).await?; continue;
                    };
                    if version != MODERN {
                        let mut r = failure(id,-32022,"Unsupported protocol version");
                        r["error"]["data"] = json!({"supported":[MODERN,LEGACY],"requested":version});
                        send.send(r).await?; continue;
                    }
                    if !meta["io.modelcontextprotocol/clientCapabilities"].is_object() {
                        send.send(failure(id,-32602,"Missing clientCapabilities object")).await?; continue;
                    }
                }
                let key = id.to_string();
                if active.contains_key(&key) || active.len() >= 16 {
                    send.send(failure(id, 1001, "In-flight request limit or duplicate ID")).await?; continue;
                }
                let profile = profile.clone();
                let token = key.clone();
                active.insert(key, calls.spawn(async move { (token, handle(profile, rpc, modern).await) }));
            }
        }
    }
    while let Some(result) = calls.join_next().await {
        if let Ok((_, reply)) = result {
            send.send(reply).await?;
        }
    }
    drop(send);
    writer.await??;
    reader.await??;
    Ok(())
}

async fn handle(profile: EngineProfile, rpc: Value, modern: bool) -> Value {
    let id = rpc["id"].clone();
    let params = &rpc["params"];
    let mut result = match rpc["method"].as_str() {
        Some("server/discover") => {
            json!({"supportedVersions":[MODERN,LEGACY], "capabilities":{"tools":{}},
            "_meta":{"io.modelcontextprotocol/serverInfo":info()}})
        }
        Some("ping") => json!({}),
        Some("tools/list") => json!({"tools":operations()}),
        Some("tools/call") => {
            let Some(name) = params["name"].as_str() else {
                return failure(id, -32602, "Missing tool name");
            };
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            let command = match decode_operation(name, args) {
                Ok(command) => command,
                Err(error) => {
                    let mut reply = failure(id, -32602, &error.message);
                    reply["error"]["data"] = json!({"code":error.code,"retryable":error.retryable});
                    return reply;
                }
            };
            let token = match params["_meta"].get("org.rllan/requestId") {
                None => uuid::Uuid::new_v4(),
                Some(value) => match value.as_str().and_then(|s| uuid::Uuid::parse_str(s).ok()) {
                    Some(id) => id,
                    None => return failure(id, -32602, "requestId must be a UUID"),
                },
            };
            let (content, failed) = match profile.call(command, token).await {
                Ok(value) => (value, false),
                Err(error) => (json!({"error":error}), true),
            };
            json!({"structuredContent":content, "content":[{"type":"text","text":content.to_string()}],"isError":failed})
        }
        _ => return failure(id, -32601, "Method not found"),
    };
    if modern {
        result["resultType"] = json!("complete");
    }
    json!({"jsonrpc":"2.0","id":id,"result":result})
}
fn info() -> Value {
    json!({"name":"rl-lan-companion","version":env!("CARGO_PKG_VERSION")})
}
fn valid_id(id: &Value) -> bool {
    id.is_string() || id.is_i64() || id.is_u64()
}
fn failure(id: Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}
