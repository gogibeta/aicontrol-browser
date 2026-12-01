//! Fast zero-copy ARIA/YAML snapshot compactor and budget truncator.

/// Compacts an ARIA snapshot string by trimming trailing whitespace, collapsing
/// consecutive blank lines, dropping purely decorative empty nodes, and
/// truncating cleanly to `max_chars` with a truncation notice.
pub fn compact_snapshot(input: &str, max_chars: usize) -> (String, bool) {
    let mut out = String::with_capacity(input.len().min(max_chars.saturating_add(64)));
    let mut prev_blank = false;
    let mut truncated = false;

    for raw_line in input.lines() {
        let line = raw_line.trim_end();
        let trimmed = line.trim();
        if trimmed.is_empty() {
            if prev_blank || out.is_empty() {
                continue;
            }
            prev_blank = true;
            if out.len() + 1 > max_chars {
                truncated = true;
                break;
            }
            out.push('\n');
            continue;
        }
        // Skip empty generic/none wrapper lines with no text or ref
        if trimmed == "- generic" || trimmed == "- none" || trimmed == "- presentation" {
            continue;
        }
        prev_blank = false;
        let needed = line.len() + usize::from(!out.is_empty());
        if out.len() + needed > max_chars {
            truncated = true;
            break;
        }
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(line);
    }

    if truncated {
        out.push_str("\n... [truncated]");
    }
    (out, truncated)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compacts_blank_and_decorative_lines() {
        let raw = "\n\n- main\n  - generic\n  - button \"Sign in\" [ref=e1]\n\n\n  - none\n  - link \"Docs\" [ref=e2]   \n";
        let (compact, trunc) = compact_snapshot(raw, 1024);
        assert!(!trunc);
        assert!(!compact.contains("- generic"));
        assert!(!compact.contains("- none"));
        assert!(compact.contains("button \"Sign in\" [ref=e1]"));
        assert!(compact.contains("link \"Docs\" [ref=e2]"));
    }

    #[test]
    fn truncates_cleanly_at_budget() {
        let raw = "- item 1\n- item 2\n- item 3\n- item 4\n";
        let (compact, trunc) = compact_snapshot(raw, 18);
        assert!(trunc);
        assert!(compact.ends_with("... [truncated]"));
    }
}
