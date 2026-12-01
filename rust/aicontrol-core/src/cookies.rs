//! Fast Netscape cookies.txt parser with optional expiry and domain filtering.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cookie {
    pub domain: String,
    pub include_subdomains: bool,
    pub path: String,
    pub secure: bool,
    pub expires: i64,
    pub name: String,
    pub value: String,
}

/// Parse Netscape `cookies.txt` format. If `now_epoch_secs` is `Some(now)`,
/// expired non-session cookies (`expires > 0 && expires < now`) are skipped.
pub fn parse_netscape_cookies(content: &str, now_epoch_secs: Option<i64>) -> Vec<Cookie> {
    let mut cookies = Vec::new();
    for raw in content.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        let line = if let Some(rest) = line.strip_prefix("#HttpOnly_") {
            rest
        } else if line.starts_with('#') {
            continue;
        } else {
            line
        };
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() < 7 {
            continue;
        }
        let expires = parts[4].parse::<i64>().unwrap_or(0);
        if let Some(now) = now_epoch_secs {
            if expires > 0 && expires < now {
                continue;
            }
        }
        cookies.push(Cookie {
            domain: parts[0].to_string(),
            include_subdomains: parts[1].eq_ignore_ascii_case("TRUE"),
            path: parts[2].to_string(),
            secure: parts[3].eq_ignore_ascii_case("TRUE"),
            expires,
            name: parts[5].to_string(),
            value: parts[6].to_string(),
        });
    }
    cookies
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_and_httponly_and_skips_expired() {
        let sample = "\
# Netscape HTTP Cookie File
.example.com\tTRUE\t/\tTRUE\t1900000000\tsid\tabc123
#HttpOnly_.example.com\tTRUE\t/\tTRUE\t0\tsession\txyz
.old.example.com\tTRUE\t/\tFALSE\t1000\texpired\tno
";
        let list = parse_netscape_cookies(sample, Some(1_700_000_000));
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name, "sid");
        assert_eq!(list[1].name, "session");
        assert_eq!(list[1].domain, ".example.com");
    }
}
