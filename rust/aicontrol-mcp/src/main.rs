//! Lightweight zero-dependency Rust MCP stdio↔HTTP bridge for aicontrol-browser.
//!
//! Replaces spawning a second 50-80 MB Node.js process (`mcp/server.mjs`) with a
//! tiny static binary (<5 ms cold start, ~3 MB RSS) that speaks JSON-RPC 2.0 over
//! stdio and forwards tool calls to the running aicontrol-browser REST server.

use std::env;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const VERSION: &str = env!("CARGO_PKG_VERSION");

struct Config {
    host: String,
    port: u16,
    access_key: Option<String>,
    user_id: String,
    session_key: String,
}

impl Config {
    fn from_env() -> Self {
        let base_url = env::var("AICONTROL_BASE_URL").unwrap_or_else(|_| {
            let port = env::var("AICONTROL_PORT").unwrap_or_else(|_| "9377".into());
            format!("http://127.0.0.1:{port}")
        });
        let (host, port) = parse_host_port(&base_url);
        let access_key = env::var("AICONTROL_ACCESS_KEY")
            .ok()
            .filter(|s| !s.is_empty());
        let user_id = env::var("AICONTROL_USER_ID").unwrap_or_else(|_| {
            let ts = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0);
            format!("mcp-rs-{ts}")
        });
        let session_key = env::var("AICONTROL_SESSION_KEY").unwrap_or_else(|_| "default".into());
        Self {
            host,
            port,
            access_key,
            user_id,
            session_key,
        }
    }
}

fn parse_host_port(url: &str) -> (String, u16) {
    let trimmed = url
        .trim()
        .strip_prefix("http://")
        .or_else(|| url.trim().strip_prefix("https://"))
        .unwrap_or(url.trim());
    let authority = trimmed.split('/').next().unwrap_or("127.0.0.1:9377");
    if let Some((h, p)) = authority.rsplit_once(':') {
        if let Ok(port) = p.parse::<u16>() {
            return (h.to_string(), port);
        }
    }
    (authority.to_string(), 9377)
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Extract a top-level or nested string field `"key":"value"` from a JSON object.
fn extract_json_str(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let idx = json.find(&needle)?;
    let rest = &json[idx + needle.len()..];
    let colon = rest.find(':')?;
    let after = rest[colon + 1..].trim_start();
    if !after.starts_with('"') {
        return None;
    }
    let mut out = String::new();
    let mut chars = after[1..].chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                other => out.push(other),
            },
            other => out.push(other),
        }
    }
    None
}

/// Extract the raw JSON `id` token (number or quoted string) for JSON-RPC responses.
fn extract_json_id(json: &str) -> Option<String> {
    let idx = json.find("\"id\"")?;
    let rest = &json[idx + 4..];
    let colon = rest.find(':')?;
    let after = rest[colon + 1..].trim_start();
    if after.starts_with('"') {
        let end = after[1..].find('"')?;
        return Some(after[..end + 2].to_string());
    }
    let end = after
        .find(|c: char| !(c.is_ascii_digit() || c == '-'))
        .unwrap_or(after.len());
    if end == 0 {
        None
    } else {
        Some(after[..end].to_string())
    }
}

fn extract_json_num(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let idx = json.find(&needle)?;
    let rest = &json[idx + needle.len()..];
    let colon = rest.find(':')?;
    let after = rest[colon + 1..].trim_start();
    let end = after.find(|c: char| !(c.is_ascii_digit() || c == '-' || c == '.')).unwrap_or(after.len());
    if end == 0 { None } else { Some(after[..end].to_string()) }
}

fn http_request(cfg: &Config, method: &str, path: &str, body: Option<&str>) -> Result<(u16, String), String> {
    let addr = format!("{}:{}", cfg.host, cfg.port);
    let mut stream = TcpStream::connect(&addr).map_err(|e| format!("connect {addr}: {e}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(60)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(15)));

    let body_bytes = body.unwrap_or("").as_bytes();
    let mut req = format!(
        "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n",
        body_bytes.len()
    );
    if let Some(ref key) = cfg.access_key {
        req.push_str(&format!("Authorization: Bearer {key}\r\n"));
    }
    req.push_str("\r\n");

    stream
        .write_all(req.as_bytes())
        .and_then(|_| stream.write_all(body_bytes))
        .map_err(|e| format!("write failed: {e}"))?;

    let mut raw = Vec::new();
    stream
        .read_to_end(&mut raw)
        .map_err(|e| format!("read failed: {e}"))?;
    let text = String::from_utf8_lossy(&raw).into_owned();
    let (head, resp_body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    let status = head
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|c| c.parse::<u16>().ok())
        .unwrap_or(500);
    Ok((status, resp_body.to_string()))
}

fn tools_list_json() -> &'static str {
    r#"{"tools":[{"name":"health","description":"Check aicontrol-browser server health and memory status","inputSchema":{"type":"object","properties":{}}},{"name":"create_tab","description":"Create a new browser tab","inputSchema":{"type":"object","properties":{"url":{"type":"string"}}}},{"name":"navigate","description":"Navigate an existing tab to a URL","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"},"url":{"type":"string"}},"required":["tabId","url"]}},{"name":"snapshot","description":"Capture a compacted accessibility snapshot of a tab","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"}},"required":["tabId"]}},{"name":"click","description":"Click an element by ref or selector","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"},"ref":{"type":"string"},"selector":{"type":"string"}},"required":["tabId"]}},{"name":"type_text","description":"Type text into an element","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"},"ref":{"type":"string"},"text":{"type":"string"}},"required":["tabId","text"]}},{"name":"close_tab","description":"Close a browser tab","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"}},"required":["tabId"]}},{"name":"evaluate","description":"Evaluate JavaScript in a tab","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"},"expression":{"type":"string"}},"required":["tabId","expression"]}},{"name":"scroll","description":"Scroll a tab","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"},"direction":{"type":"string"},"amount":{"type":"number"}},"required":["tabId"]}},{"name":"press","description":"Press a key in a tab","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"},"key":{"type":"string"}},"required":["tabId","key"]}},{"name":"back","description":"Navigate back","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"}},"required":["tabId"]}},{"name":"forward","description":"Navigate forward","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"}},"required":["tabId"]}},{"name":"refresh","description":"Reload a tab","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"}},"required":["tabId"]}},{"name":"links","description":"List links in a tab","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"}},"required":["tabId"]}},{"name":"images","description":"List images in a tab","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"}},"required":["tabId"]}},{"name":"ax","description":"Accessibility tree of a tab","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"}},"required":["tabId"]}},{"name":"actionables","description":"Actionable elements in a tab","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"}},"required":["tabId"]}},{"name":"list_tabs","description":"List open tabs","inputSchema":{"type":"object","properties":{}}},{"name":"screenshot","description":"Screenshot a tab (base64 in response)","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"}},"required":["tabId"]}},{"name":"wait","description":"Wait for page readiness","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"},"timeout":{"type":"number"}},"required":["tabId"]}},{"name":"viewport","description":"Set tab viewport size","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"},"width":{"type":"number"},"height":{"type":"number"}},"required":["tabId","width","height"]}},{"name":"activate","description":"Bring a tab to front","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"}},"required":["tabId"]}}]}"#
}

fn handle_tool_call(cfg: &Config, line: &str) -> Result<String, String> {
    let name = extract_json_str(line, "name").ok_or("missing tool name")?;
    let tab_id = extract_json_str(line, "tabId");
    let url = extract_json_str(line, "url");
    let elem_ref = extract_json_str(line, "ref");
    let selector = extract_json_str(line, "selector");
    let text = extract_json_str(line, "text");
    let expression = extract_json_str(line, "expression");
    let key = extract_json_str(line, "key");
    let direction = extract_json_str(line, "direction");
    let amount = extract_json_num(line, "amount");
    let width = extract_json_num(line, "width");
    let height = extract_json_num(line, "height");
    let timeout = extract_json_num(line, "timeout");

    let (status, resp) = match name.as_str() {
        "health" => http_request(cfg, "GET", "/health", None)?,
        "create_tab" => {
            let body = format!(
                r#"{{"userId":{},"sessionKey":{}{}}}"#,
                json_escape(&cfg.user_id),
                json_escape(&cfg.session_key),
                url.map(|u| format!(r#","url":{}"#, json_escape(&u)))
                    .unwrap_or_default()
            );
            http_request(cfg, "POST", "/tabs", Some(&body))?
        }
        "navigate" => {
            let tid = tab_id.ok_or("missing tabId")?;
            let u = url.ok_or("missing url")?;
            let body = format!(
                r#"{{"userId":{},"url":{}}}"#,
                json_escape(&cfg.user_id),
                json_escape(&u)
            );
            http_request(cfg, "POST", &format!("/tabs/{tid}/navigate"), Some(&body))?
        }
        "snapshot" => {
            let tid = tab_id.ok_or("missing tabId")?;
            let (st, raw) = http_request(
                cfg,
                "GET",
                &format!("/tabs/{tid}/snapshot?userId={}", cfg.user_id),
                None,
            )?;
            let (compacted, _) = aicontrol_core::snapshot::compact_snapshot(&raw, 48_000);
            (st, compacted)
        }
        "click" => {
            let tid = tab_id.ok_or("missing tabId")?;
            let target = if let Some(r) = elem_ref {
                format!(r#","ref":{}"#, json_escape(&r))
            } else if let Some(s) = selector {
                format!(r#","selector":{}"#, json_escape(&s))
            } else {
                String::new()
            };
            let body = format!(r#"{{"userId":{}{}}}"#, json_escape(&cfg.user_id), target);
            http_request(cfg, "POST", &format!("/tabs/{tid}/click"), Some(&body))?
        }
        "type_text" => {
            let tid = tab_id.ok_or("missing tabId")?;
            let txt = text.ok_or("missing text")?;
            let target = elem_ref
                .map(|r| format!(r#","ref":{}"#, json_escape(&r)))
                .unwrap_or_default();
            let body = format!(
                r#"{{"userId":{},"text":{}{}}}"#,
                json_escape(&cfg.user_id),
                json_escape(&txt),
                target
            );
            http_request(cfg, "POST", &format!("/tabs/{tid}/type"), Some(&body))?
        }
        "close_tab" => {
            let tid = tab_id.ok_or("missing tabId")?;
            http_request(
                cfg,
                "DELETE",
                &format!("/tabs/{tid}?userId={}", cfg.user_id),
                None,
            )?
        }

        "evaluate" => {
            let tid = tab_id.ok_or("missing tabId")?;
            let expr = expression.ok_or("missing expression")?;
            let body = format!(r#"{{"userId":{},"expression":{}}}"#, json_escape(&cfg.user_id), json_escape(&expr));
            http_request(cfg, "POST", &format!("/tabs/{tid}/evaluate"), Some(&body))?
        }
        "scroll" => {
            let tid = tab_id.ok_or("missing tabId")?;
            let body = format!(r#"{{"userId":{},"direction":{},"amount":{}}}"#,
                json_escape(&cfg.user_id),
                json_escape(direction.as_deref().unwrap_or("down")),
                amount.as_deref().unwrap_or("600"));
            http_request(cfg, "POST", &format!("/tabs/{tid}/scroll"), Some(&body))?
        }
        "press" => {
            let tid = tab_id.ok_or("missing tabId")?;
            let k = key.ok_or("missing key")?;
            let body = format!(r#"{{"userId":{},"key":{}}}"#, json_escape(&cfg.user_id), json_escape(&k));
            http_request(cfg, "POST", &format!("/tabs/{tid}/press"), Some(&body))?
        }
        "back" | "forward" | "refresh" | "activate" => {
            let tid = tab_id.ok_or("missing tabId")?;
            let body = format!(r#"{{"userId":{}}}"#, json_escape(&cfg.user_id));
            http_request(cfg, "POST", &format!("/tabs/{tid}/{name}"), Some(&body))?
        }
        "links" | "images" | "ax" | "actionables" | "screenshot" => {
            let tid = tab_id.ok_or("missing tabId")?;
            http_request(cfg, "GET", &format!("/tabs/{tid}/{name}?userId={}", cfg.user_id), None)?
        }
        "list_tabs" => http_request(cfg, "GET", &format!("/tabs?userId={}", cfg.user_id), None)?,
        "wait" => {
            let tid = tab_id.ok_or("missing tabId")?;
            let body = format!(r#"{{"userId":{},"timeout":{}}}"#, json_escape(&cfg.user_id), timeout.as_deref().unwrap_or("10000"));
            http_request(cfg, "POST", &format!("/tabs/{tid}/wait"), Some(&body))?
        }
        "viewport" => {
            let tid = tab_id.ok_or("missing tabId")?;
            let body = format!(r#"{{"userId":{},"width":{},"height":{}}}"#,
                json_escape(&cfg.user_id),
                width.as_deref().unwrap_or("1920"),
                height.as_deref().unwrap_or("1080"));
            http_request(cfg, "POST", &format!("/tabs/{tid}/viewport"), Some(&body))?
        }
        other => return Err(format!("Unknown tool: {other}")),
    };

    if status >= 400 {
        return Err(format!("HTTP {status}: {resp}"));
    }
    Ok(resp)
}

fn main() {
    let cfg = Config::from_env();
    eprintln!(
        "[aicontrol-mcp-rs] v{VERSION} connected -> http://{}:{} (user={})",
        cfg.host, cfg.port, cfg.user_id
    );

    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();

    for line_res in BufReader::new(stdin.lock()).lines() {
        let line = match line_res {
            Ok(l) => l,
            Err(_) => break,
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let method = extract_json_str(trimmed, "method").unwrap_or_default();
        let id = match extract_json_id(trimmed) {
            Some(v) => v,
            None => continue, // JSON-RPC notification
        };

        let response = match method.as_str() {
            "initialize" => format!(
                r#"{{"jsonrpc":"2.0","id":{id},"result":{{"protocolVersion":"2024-11-05","capabilities":{{"tools":{{}}}},"serverInfo":{{"name":"aicontrol-browser","version":"{VERSION}"}}}}}}"#
            ),
            "ping" => format!(r#"{{"jsonrpc":"2.0","id":{id},"result":{{}}}}"#),
            "tools/list" => format!(
                r#"{{"jsonrpc":"2.0","id":{id},"result":{}}}"#,
                tools_list_json()
            ),
            "tools/call" => match handle_tool_call(&cfg, trimmed) {
                Ok(text) => format!(
                    r#"{{"jsonrpc":"2.0","id":{id},"result":{{"content":[{{"type":"text","text":{}}}]}}}}"#,
                    json_escape(&text)
                ),
                Err(err) => format!(
                    r#"{{"jsonrpc":"2.0","id":{id},"result":{{"isError":true,"content":[{{"type":"text","text":{}}}]}}}}"#,
                    json_escape(&format!("aicontrol error: {err}"))
                ),
            },
            _ => format!(
                r#"{{"jsonrpc":"2.0","id":{id},"error":{{"code":-32601,"message":{}}}}}"#,
                json_escape(&format!("Method not found: {method}"))
            ),
        };

        if writeln!(out, "{response}").is_err() || out.flush().is_err() {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_host_and_port() {
        assert_eq!(parse_host_port("http://127.0.0.1:9377"), ("127.0.0.1".into(), 9377));
        assert_eq!(parse_host_port("http://localhost:8080/v1"), ("localhost".into(), 8080));
    }

    #[test]
    fn extracts_rpc_fields() {
        let req = r#"{"jsonrpc":"2.0","id":42,"method":"tools/call","params":{"name":"health"}}"#;
        assert_eq!(extract_json_id(req).as_deref(), Some("42"));
        assert_eq!(extract_json_str(req, "method").as_deref(), Some("tools/call"));
        assert_eq!(extract_json_str(req, "name").as_deref(), Some("health"));
    }
}
