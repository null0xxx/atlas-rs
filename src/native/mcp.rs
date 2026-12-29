//! Bounded, single-use stdio verifier. The client cannot change project or suite.
use super::*;
use std::io::{BufRead, Read};
pub(super) fn serve(b: &Binding, pattern: &str) -> R<()> {
    let mut input = std::io::stdin().lock();
    let mut out = std::io::stdout().lock();
    let mut initialized = false;
    let mut used = false;
    for _ in 0..128 {
        let mut line = Vec::new();
        if input
            .by_ref()
            .take(65537)
            .read_until(b'\n', &mut line)
            .map_err(io)?
            == 0
        {
            return Ok(());
        }
        if line.len() > 65536 || line.last() != Some(&b'\n') {
            return Err("invalid MCP frame".into());
        }
        let v: Value = serde_json::from_slice(&line).map_err(|_| "invalid MCP JSON")?;
        if v["jsonrpc"] != "2.0" {
            return Err("invalid RPC version".into());
        }
        let Some(id) = v.get("id") else { continue };
        let method = v["method"].as_str().unwrap_or("");
        let result = match method {
            "initialize" if !initialized => {
                initialized = true;
                let version = v["params"]["protocolVersion"]
                    .as_str()
                    .filter(|s| {
                        ["2024-11-05", "2025-03-26", "2025-06-18", "2025-11-25"].contains(s)
                    })
                    .unwrap_or("2025-06-18");
                Ok(
                    json!({"protocolVersion":version,"capabilities":{"tools":{}},"serverInfo":{"name":"atlas","version":env!("CARGO_PKG_VERSION")}}),
                )
            }
            "ping" => Ok(json!({})),
            "tools/list" if initialized => Ok(json!({"tools":[{
                "name":"atlas_verify","description":format!("Run Atlas isolated Python verification once for {pattern} in the bound project. Return the JSON receipt."),
                "inputSchema":{"type":"object","properties":{"pattern":{"type":"string","enum":[pattern]}},"required":["pattern"],"additionalProperties":false}
            }]})),
            "tools/call" if initialized => {
                let p = &v["params"];
                if used
                    || p["name"] != "atlas_verify"
                    || p["arguments"] != json!({"pattern":pattern})
                {
                    Err((-32602, "wrong suite or tool already consumed"))
                } else {
                    used = true;
                    let (failed, text) = match b.verify(pattern) {
                        Ok(receipt) => (receipt["verdict"] != "TestSignal", receipt.to_string()),
                        Err(reason) => (true, reason),
                    };
                    Ok(json!({"isError":failed,"content":[{"type":"text","text":text}]}))
                }
            }
            _ => Err((-32601, "unsupported method or state")),
        };
        let response = match result {
            Ok(body) => json!({"jsonrpc":"2.0","id":id,"result":body}),
            Err((code, message)) => {
                json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
            }
        };
        writeln!(out, "{response}").map_err(io)?;
        out.flush().map_err(io)?;
    }
    Err("MCP session limit".into())
}
