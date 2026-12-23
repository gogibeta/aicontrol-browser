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
    api_key: Option<String>,
    cookies_dir: String,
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
        let api_key = env::var("AICONTROL_API_KEY").ok().filter(|s| !s.is_empty());
        let cookies_dir = env::var("AICONTROL_COOKIES_DIR").unwrap_or_else(|_| {
            let home = env::var("HOME").unwrap_or_else(|_| ".".into());
            format!("{home}/.aicontrol/cookies")
        });
        Self {
            host,
            port,
            access_key,
            api_key,
            cookies_dir,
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


/// Raw balanced JSON object after `"arguments":` (nested schema/origins preserved).
fn extract_arguments_raw(json: &str) -> String {
    let Some(idx) = json.find("\"arguments\"") else { return "{}".into() };
    let Some(brace) = json[idx..].find('{') else { return "{}".into() };
    let start = idx + brace;
    let bytes = json.as_bytes();
    let (mut depth, mut in_str, mut esc) = (0i32, false, false);
    for i in start..bytes.len() {
        let c = bytes[i] as char;
        if in_str {
            if esc { esc = false; } else if c == '\\' { esc = true; } else if c == '"' { in_str = false; }
        } else {
            match c {
                '"' => in_str = true,
                '{' | '[' => depth += 1,
                '}' | ']' => { depth -= 1; if depth == 0 { return json[start..=i].to_string(); } }
                _ => {}
            }
        }
    }
    "{}".into()
}
fn split_top_level(s: &str) -> Vec<String> {
    let (mut out, mut depth, mut in_str, mut esc, mut start) = (Vec::new(), 0i32, false, false, 0usize);
    for (i, c) in s.char_indices() {
        if in_str {
            if esc { esc = false; } else if c == '\\' { esc = true; } else if c == '"' { in_str = false; }
        } else {
            match c {
                '"' => in_str = true,
                '{' | '[' => depth += 1,
                '}' | ']' => depth -= 1,
                ',' if depth == 0 => { out.push(s[start..i].to_string()); start = i + 1; }
                _ => {}
            }
        }
    }
    if start < s.len() { out.push(s[start..].to_string()); }
    out
}
fn inject_user(args: &str, user_id: &str, session_key: Option<&str>) -> String {
    let t = args.trim();
    let inner = t.strip_prefix('{').and_then(|x| x.strip_suffix('}')).unwrap_or(t).trim();
    let kept: Vec<String> = split_top_level(inner).into_iter()
        .map(|seg| seg.trim().to_string())
        .filter(|seg| !seg.is_empty() && !["tabId", "userId", "sessionKey"].iter()
            .any(|k| seg.starts_with(&format!("\"{k}\""))))
        .collect();
    let mut extra = format!("\"userId\":{}", json_escape(user_id));
    if let Some(sk) = session_key { extra.push_str(&format!(",\"sessionKey\":{}", json_escape(sk))); }
    if kept.is_empty() { format!("{{{extra}}}") } else { format!("{{{},{extra}}}", kept.join(",")) }
}
fn base64_encode(data: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for ch in data.chunks(3) {
        let n = ((ch[0] as u32) << 16) | ((*ch.get(1).unwrap_or(&0) as u32) << 8) | (*ch.get(2).unwrap_or(&0) as u32);
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if ch.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if ch.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}
fn url_encode(s: &str) -> String {
    s.bytes().map(|b| match b { b'A'..=b'Z'|b'a'..=b'z'|b'0'..=b'9'|b'-'|b'_'|b'.'|b'~' => (b as char).to_string(), _ => format!("%{b:02X}") }).collect()
}
fn decode_chunked(body: &str) -> String {
    let mut out = String::new(); let mut rest = body;
    loop {
        let Some(nl) = rest.find("\r\n") else { break };
        let Ok(size) = usize::from_str_radix(rest[..nl].trim(), 16) else { return body.to_string() };
        if size == 0 { break; }
        let start = nl + 2; let end = (start + size).min(rest.len());
        out.push_str(&rest[start..end]);
        if end + 2 > rest.len() { break; }
        rest = &rest[end + 2..];
    }
    if out.is_empty() { body.to_string() } else { out }
}

fn decode_chunked_bytes(body: &[u8]) -> Vec<u8> {
    let (mut out, mut rest) = (Vec::new(), body);
    loop {
        let Some(nl) = rest.windows(2).position(|w| w == b"\r\n") else { break };
        let Ok(size) = usize::from_str_radix(String::from_utf8_lossy(&rest[..nl]).trim(), 16) else { return body.to_vec() };
        if size == 0 { break; }
        let start = nl + 2; let end = (start + size).min(rest.len());
        out.extend_from_slice(&rest[start..end]);
        if end + 2 > rest.len() { break; }
        rest = &rest[end + 2..];
    }
    if out.is_empty() { body.to_vec() } else { out }
}
fn http_request_bytes(cfg: &Config, method: &str, path: &str, body: Option<&str>) -> Result<(u16, String, Vec<u8>), String> {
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
    let split = raw.windows(4).position(|w| w == b"\r\n\r\n");
    let (head, resp_body): (String, Vec<u8>) = match split {
        Some(i) => (String::from_utf8_lossy(&raw[..i]).into_owned(), raw[i + 4..].to_vec()),
        None => (String::from_utf8_lossy(&raw).into_owned(), Vec::new()),
    };
    let status = head
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|c| c.parse::<u16>().ok())
        .unwrap_or(500);
    let body = if head.to_ascii_lowercase().contains("transfer-encoding: chunked") {
        decode_chunked_bytes(&resp_body)
    } else { resp_body };
    Ok((status, head, body))
}
fn http_request(cfg: &Config, method: &str, path: &str, body: Option<&str>) -> Result<(u16, String), String> {
    let (status, _head, body) = http_request_bytes(cfg, method, path, body)?;
    Ok((status, String::from_utf8_lossy(&body).into_owned()))
}

fn http_request_api_key(cfg: &Config, path: &str, body: &str) -> Result<(u16, String), String> {
    // Cookie route is gated by AICONTROL_API_KEY, not the access key.
    let saved = cfg.access_key.clone();
    let cfg2 = Config { host: cfg.host.clone(), port: cfg.port, access_key: cfg.api_key.clone(), api_key: cfg.api_key.clone(), cookies_dir: cfg.cookies_dir.clone(), user_id: cfg.user_id.clone(), session_key: cfg.session_key.clone() };
    let _ = saved;
    http_request(&cfg2, "POST", path, Some(body))
}
fn import_cookies(cfg: &Config, line: &str) -> Result<(u16, String), String> {
    if cfg.api_key.is_none() { return Err("AICONTROL_API_KEY is not set. Cookie import is disabled unless both server and host have AICONTROL_API_KEY.".into()); }
    let rel = extract_json_str(line, "cookiesPath").ok_or("missing cookiesPath")?;
    if rel.starts_with('/') || rel.split('/').any(|p| p == "..") { return Err("cookiesPath must be a relative path within the cookies directory".into()); }
    let base = std::fs::canonicalize(&cfg.cookies_dir).map_err(|e| format!("cookies dir: {e}"))?;
    let full = std::fs::canonicalize(base.join(&rel)).map_err(|e| format!("cookies file: {e}"))?;
    if !full.starts_with(&base) || full == base { return Err("cookiesPath resolves outside the cookies directory".into()); }
    let meta = std::fs::metadata(&full).map_err(|e| e.to_string())?;
    if meta.len() > 5 * 1024 * 1024 { return Err("Cookie file too large (max 5MB)".into()); }
    let text = std::fs::read_to_string(&full).map_err(|e| e.to_string())?;
    let suffix = extract_json_str(line, "domainSuffix");
    let mut items = Vec::new();
    for raw in text.lines() {
        let line_t = raw.trim();
        if line_t.is_empty() { continue; }
        let (http_only, work) = if let Some(r) = line_t.strip_prefix("#HttpOnly_") { (true, r) } else if line_t.starts_with('#') { continue; } else { (false, line_t) };
        let parts: Vec<&str> = work.split('\t').collect();
        if parts.len() < 7 { continue; }
        if let Some(suf) = &suffix { if !parts[0].ends_with(suf.as_str()) { continue; } }
        let exp: i64 = parts[4].parse().unwrap_or(0);
        let expires = if exp > 0 { exp } else { -1 };
        items.push(format!("{{\"name\":{},\"value\":{},\"domain\":{},\"path\":{},\"expires\":{},\"httpOnly\":{},\"secure\":{}}}",
            json_escape(parts[5]), json_escape(&parts[6..].join("\t")), json_escape(parts[0]), json_escape(parts[2]), expires, http_only, parts[3].eq_ignore_ascii_case("TRUE")));
    }
    let imported = items.len();
    let body = format!("{{\"cookies\":[{}]}}", items.join(","));
    let (st, resp) = http_request_api_key(cfg, &format!("/sessions/{}/cookies", url_encode(&cfg.user_id)), &body)?;
    Ok((st, format!("{{\"imported\":{imported},\"userId\":{},\"result\":{}}}", json_escape(&cfg.user_id), if resp.trim().starts_with('{') { resp } else { json_escape(&resp) })))
}
fn tools_list_json() -> &'static str {
    r#"{"tools":[{"name":"health","description":"Check aicontrol-browser server health and memory status","inputSchema":{"type":"object","properties":{}}},{"name":"create_tab","description":"Create a new browser tab","inputSchema":{"type":"object","properties":{"url":{"type":"string"}}}},{"name":"navigate","description":"Navigate an existing tab to a URL","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"},"url":{"type":"string"}},"required":["tabId","url"]}},{"name":"snapshot","description":"Capture a compacted accessibility snapshot of a tab","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"}},"required":["tabId"]}},{"name":"click","description":"Click an element by ref or selector","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"},"ref":{"type":"string"},"selector":{"type":"string"}},"required":["tabId"]}},{"name":"type_text","description":"Type text into an element","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"},"ref":{"type":"string"},"selector":{"type":"string"},"text":{"type":"string"}},"required":["tabId","text"]}},{"name":"close_tab","description":"Close a browser tab","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"}},"required":["tabId"]}},{"name":"evaluate","description":"Evaluate JavaScript in a tab","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"},"expression":{"type":"string"}},"required":["tabId","expression"]}},{"name":"scroll","description":"Scroll a tab","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"},"direction":{"type":"string"},"amount":{"type":"number"}},"required":["tabId"]}},{"name":"press","description":"Press a key in a tab","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"},"key":{"type":"string"}},"required":["tabId","key"]}},{"name":"back","description":"Navigate back","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"}},"required":["tabId"]}},{"name":"forward","description":"Navigate forward","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"}},"required":["tabId"]}},{"name":"refresh","description":"Reload a tab","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"}},"required":["tabId"]}},{"name":"links","description":"List links in a tab","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"}},"required":["tabId"]}},{"name":"images","description":"List images in a tab","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"}},"required":["tabId"]}},{"name":"ax","description":"Accessibility tree of a tab","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"}},"required":["tabId"]}},{"name":"actionables","description":"Actionable elements in a tab","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"}},"required":["tabId"]}},{"name":"list_tabs","description":"List open tabs","inputSchema":{"type":"object","properties":{}}},{"name":"screenshot","description":"Screenshot a tab (base64 in response)","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"}},"required":["tabId"]}},{"name":"wait","description":"Wait for page readiness","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"},"timeout":{"type":"number"}},"required":["tabId"]}},{"name":"viewport","description":"Set tab viewport size","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"},"width":{"type":"number"},"height":{"type":"number"}},"required":["tabId","width","height"]}},{"name":"activate","description":"Bring a tab to front","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"}},"required":["tabId"]}},{"name":"upload","description":"Attach files to a file upload control; path inside AICONTROL_UPLOADS_DIR","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"},"path":{"anyOf":[{"type":"string"},{"type":"array","items":{"type":"string"}}]},"ref":{"type":"string"},"selector":{"type":"string"},"timeout":{"type":"number"}},"required":["tabId","path"]}},{"name":"table_rows","description":"Read rows from a table by tableId from snapshot","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"},"tableId":{"type":"string"},"offset":{"type":"number"},"limit":{"type":"number"}},"required":["tabId","tableId"]}},{"name":"mouse_wheel","description":"Mouse wheel over element ref or x/y","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"},"ref":{"type":"string"},"x":{"type":"number"},"y":{"type":"number"},"deltaX":{"type":"number"},"deltaY":{"type":"number"}},"required":["tabId"]}},{"name":"drag","description":"Trusted press-move-release drag start to end","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"},"start":{"type":"object","properties":{"x":{"type":"number"},"y":{"type":"number"}},"required":["x","y"]},"end":{"type":"object","properties":{"x":{"type":"number"},"y":{"type":"number"}},"required":["x","y"]},"steps":{"type":"number"},"button":{"type":"string"}},"required":["tabId","start","end"]}},{"name":"init_script","description":"Register script run before every subsequent navigation","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"},"script":{"type":"string"}},"required":["tabId","script"]}},{"name":"export_storage_state","description":"Export session cookies and storage state","inputSchema":{"type":"object","properties":{}}},{"name":"import_local_storage","description":"Seed localStorage for origins","inputSchema":{"type":"object","properties":{"origins":{"type":"array","items":{"type":"object"}}},"required":["origins"]}},{"name":"select","description":"Choose native select option by value or label","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"},"ref":{"type":"string"},"selector":{"type":"string"},"option":{"type":"string"}},"required":["tabId","option"]}},{"name":"extract","description":"Extract structured data using JSON Schema","inputSchema":{"type":"object","properties":{"tabId":{"type":"string"},"schema":{"type":"object"}},"required":["tabId","schema"]}},{"name":"import_cookies","description":"Import Netscape cookies.txt from cookies directory; requires AICONTROL_API_KEY","inputSchema":{"type":"object","properties":{"cookiesPath":{"type":"string"},"domainSuffix":{"type":"string"}},"required":["cookiesPath"]}}]}"#
}

fn handle_tool_call(cfg: &Config, line: &str) -> Result<String, String> {
    let raw_name = extract_json_str(line, "name").ok_or("missing tool name")?;
    let name_owned = raw_name.strip_prefix("aicontrol_").unwrap_or(&raw_name).to_string();
    let name_owned = if name_owned == "type" { "type_text".to_string() } else { name_owned };
    let name = &name_owned;
    let args_raw = extract_arguments_raw(line);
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
            let _ = u;
            let body = inject_user(&args_raw, &cfg.user_id, Some(&cfg.session_key));
            http_request(cfg, "POST", &format!("/tabs/{tid}/navigate"), Some(&body))?
        }
        "click" | "type_text" | "evaluate" | "scroll" | "press" | "wait" | "viewport" => {
            let tid = tab_id.ok_or("missing tabId")?;
            let route = if name.as_str() == "type_text" { "type" } else { name.as_str() };
            let body = inject_user(&args_raw, &cfg.user_id, None);
            http_request(cfg, "POST", &format!("/tabs/{tid}/{route}"), Some(&body))?
        }
        "snapshot" => {
            let tid = tab_id.ok_or("missing tabId")?;
            let (st, raw) = http_request(
                cfg,
                "GET",
                &format!("/tabs/{tid}/snapshot?userId={}{}", cfg.user_id, extract_json_num(line, "offset").map(|v| format!("&offset={v}")).unwrap_or_default()),
                None,
            )?;
            let (compacted, _) = aicontrol_core::snapshot::compact_snapshot(&raw, 48_000);
            (st, compacted)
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

        "back" | "forward" | "refresh" | "activate" => {
            let tid = tab_id.ok_or("missing tabId")?;
            let body = format!(r#"{{"userId":{}}}"#, json_escape(&cfg.user_id));
            http_request(cfg, "POST", &format!("/tabs/{tid}/{name}"), Some(&body))?
        }
        "links" | "images" | "ax" | "actionables" => {
            let tid = tab_id.ok_or("missing tabId")?;
            let mut q = format!("userId={}", cfg.user_id);
            for k in ["limit", "offset", "maxBytes"] {
                if let Some(v) = extract_json_num(line, k) { q.push_str(&format!("&{k}={v}")); }
            }
            for k in ["fullPage", "includeData"] {
                if line.contains(&format!("\"{k}\":true")) || line.contains(&format!("\"{k}\": true")) { q.push_str(&format!("&{k}=true")); }
            }
            http_request(cfg, "GET", &format!("/tabs/{tid}/{name}?{q}"), None)?
        }
        "screenshot" => {
            let tid = tab_id.ok_or("missing tabId")?;
            let mut q = format!("userId={}", cfg.user_id);
            if line.contains("\"fullPage\":true") || line.contains("\"fullPage\": true") { q.push_str("&fullPage=true"); }
            let (st, head, bytes) = http_request_bytes(cfg, "GET", &format!("/tabs/{tid}/screenshot?{q}"), None)?;
            if st >= 400 {
                (st, String::from_utf8_lossy(&bytes).into_owned())
            } else {
                let mime = head.lines().find_map(|l| {
                    let (k, v) = l.split_once(':')?;
                    if k.trim().eq_ignore_ascii_case("content-type") { Some(v.trim().split(';').next().unwrap_or("image/png").trim().to_string()) } else { None }
                }).unwrap_or_else(|| "image/png".into());
                (st, format!("{{\"screenshot\":{{\"data\":\"{}\",\"mimeType\":{},\"bytes\":{}}}}}", base64_encode(&bytes), json_escape(&mime), bytes.len()))
            }
        }
        "list_tabs" => http_request(cfg, "GET", &format!("/tabs?userId={}", cfg.user_id), None)?,

        "upload" | "mouse_wheel" | "drag" | "init_script" | "select" | "extract" => {
            let tid = tab_id.ok_or("missing tabId")?;
            let route = match name.as_str() { "mouse_wheel" => "mouse-wheel", "init_script" => "init-script", n => n };
            let body = inject_user(&args_raw, &cfg.user_id, None);
            http_request(cfg, "POST", &format!("/tabs/{tid}/{route}"), Some(&body))?
        }
        "table_rows" => {
            let tid = tab_id.ok_or("missing tabId")?;
            let table = extract_json_str(line, "tableId").ok_or("missing tableId")?;
            let mut q = format!("userId={}", cfg.user_id);
            if let Some(v) = extract_json_num(line, "offset") { q.push_str(&format!("&offset={v}")); }
            if let Some(v) = extract_json_num(line, "limit") { q.push_str(&format!("&limit={v}")); }
            http_request(cfg, "GET", &format!("/tabs/{tid}/tables/{}/rows?{q}", url_encode(&table)), None)?
        }
        "export_storage_state" => http_request(cfg, "GET", &format!("/sessions/{}/storage_state", url_encode(&cfg.user_id)), None)?,
        "import_local_storage" => {
            let body = args_raw.clone();
            http_request(cfg, "POST", &format!("/sessions/{}/local-storage", url_encode(&cfg.user_id)), Some(&body))?
        }
        "import_cookies" => import_cookies(cfg, line)?,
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
    fn tools_list_has_31_contract_plus_health() {
        let j = tools_list_json();
        for t in ["upload","table_rows","mouse_wheel","drag","init_script","export_storage_state","import_local_storage","select","extract","import_cookies","health"] {
            assert!(j.contains(&format!("\"name\":\"{t}\"")), "missing {t}");
        }
        assert_eq!(j.matches("\"name\":\"").count(), 32);
    }
    #[test]
    fn raw_arguments_preserve_nested() {
        let req = r#"{"params":{"name":"extract","arguments":{"tabId":"t1","schema":{"type":"object","properties":{"a":{"type":"string"}}}}}}"#;
        let a = extract_arguments_raw(req);
        assert!(a.contains("\"schema\"") && a.ends_with("}}"));
        let inj = inject_user(&a, "u1", None); assert!(inj.contains("\"userId\":\"u1\"") && !inj.contains("tabId") && inj.ends_with("}},\"userId\":\"u1\"}"), "{inj}");
    }
    #[test]
    fn extracts_rpc_fields() {
        let req = r#"{"jsonrpc":"2.0","id":42,"method":"tools/call","params":{"name":"health"}}"#;
        assert_eq!(extract_json_id(req).as_deref(), Some("42"));
        assert_eq!(extract_json_str(req, "method").as_deref(), Some("tools/call"));
        assert_eq!(extract_json_str(req, "name").as_deref(), Some("health"));
    }
}
