//! Direct Linux cgroup v2 memory & PSI monitor with zero subprocess spawns.

use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct CgroupMemory {
    pub used_mb: u64,
    pub cap_mb: Option<u64>,
    pub stalled_pct: f64,
    pub near_cap: bool,
    pub at_cap: bool,
}

fn parse_bytes_to_mb(raw: &str) -> Option<u64> {
    let s = raw.trim();
    if s.is_empty() || s == "max" {
        return None;
    }
    s.parse::<u64>().ok().map(|b| b / (1024 * 1024))
}

/// Parse `some avg10=12.34 ...` from Linux `memory.pressure`.
pub fn parse_psi_avg10(raw: &str) -> f64 {
    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix("some ") {
            for tok in rest.split_whitespace() {
                if let Some(val) = tok.strip_prefix("avg10=") {
                    if let Ok(v) = val.parse::<f64>() {
                        return v;
                    }
                }
            }
        }
    }
    0.0
}

/// Read cgroup v2 memory stats from `cgroup_dir` (usually `/sys/fs/cgroup`).
pub fn read_cgroup_memory(cgroup_dir: &Path) -> Option<CgroupMemory> {
    let used_mb = parse_bytes_to_mb(&fs::read_to_string(cgroup_dir.join("memory.current")).ok()?)?;
    let cap_mb = fs::read_to_string(cgroup_dir.join("memory.high"))
        .ok()
        .and_then(|s| parse_bytes_to_mb(&s))
        .or_else(|| {
            fs::read_to_string(cgroup_dir.join("memory.max"))
                .ok()
                .and_then(|s| parse_bytes_to_mb(&s))
        });
    let stalled_pct = fs::read_to_string(cgroup_dir.join("memory.pressure"))
        .ok()
        .map(|s| parse_psi_avg10(&s))
        .unwrap_or(0.0);

    let (near_cap, at_cap) = match cap_mb {
        Some(cap) if cap > 0 => {
            let ratio = used_mb as f64 / cap as f64;
            (ratio >= 0.85, ratio >= 0.95 && stalled_pct >= 5.0)
        }
        _ => (false, false),
    };

    Some(CgroupMemory {
        used_mb,
        cap_mb,
        stalled_pct,
        near_cap,
        at_cap,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_psi_avg10_correctly() {
        let psi = "some avg10=14.25 avg60=3.10 avg300=1.00 total=12345\nfull avg10=0.00\n";
        assert!((parse_psi_avg10(psi) - 14.25).abs() < 1e-6);
    }

    #[test]
    fn parses_bytes_and_max() {
        assert_eq!(parse_bytes_to_mb("max\n"), None);
        assert_eq!(parse_bytes_to_mb("536870912\n"), Some(512));
    }
}
