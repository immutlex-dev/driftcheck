use std::path::Path;

use pulldown_cmark::{Event, Parser, Tag};

use crate::{
    config::{is_ignored, line_for_offset},
    types::{DriftConfig, Finding},
};

const MIME_PREFIXES: &[&str] = &[
    "application/",
    "text/",
    "image/",
    "audio/",
    "video/",
    "multipart/",
    "font/",
];

pub fn check_paths(
    repo: &Path,
    cfg: &DriftConfig,
    docs: &[(std::path::PathBuf, String)],
) -> Result<Vec<Finding>, String> {
    let mut findings = Vec::new();

    for (abs_doc, doc_display) in docs {
        let content = std::fs::read_to_string(abs_doc)
            .map_err(|e| format!("failed to read {}: {e}", abs_doc.display()))?;
        let doc_dir = abs_doc.parent().unwrap_or(repo);

        // Filesystem observations are a single pass over a finite document snapshot.
        let events: Vec<_> = Parser::new(&content).into_offset_iter().collect();
        for (event, range) in events {
            let line = line_for_offset(&content, range.start);
            match event {
                Event::Start(Tag::Link { dest_url, .. }) => {
                    let target = dest_url.as_ref().trim();
                    if let Some(clean) = normalize_link_target(target)
                        && !is_ignored(repo, &repo.join(&clean), &cfg.ignore_paths)
                        && !target_exists(repo, doc_dir, &clean)
                    {
                        findings.push(Finding {
                            doc_file: doc_display.clone(),
                            line,
                            check: "broken_path".to_string(),
                            subject: target.to_string(),
                            detail: format!("referenced link target `{clean}` does not exist"),
                        });
                    }
                }
                Event::Code(code) => {
                    let text = code.as_ref().trim();
                    let normalized = text.replace('\\', "/");
                    if looks_like_repo_path(&normalized)
                        && !is_ignored(repo, &repo.join(&normalized), &cfg.ignore_paths)
                        && !target_exists(repo, doc_dir, &normalized)
                    {
                        findings.push(Finding {
                            doc_file: doc_display.clone(),
                            line,
                            check: "broken_path".to_string(),
                            subject: text.to_string(),
                            detail: format!("backticked path `{text}` does not exist"),
                        });
                    }
                }
                _ => {}
            }
        }
    }

    Ok(findings)
}

fn normalize_link_target(target: &str) -> Option<String> {
    if target.is_empty()
        || target.starts_with('#')
        || target.starts_with('/')
        || target.starts_with("http://")
        || target.starts_with("https://")
        || target.starts_with("mailto:")
        || target.starts_with("file://")
        || target.contains("://")
    {
        return None;
    }
    let without_fragment = target.split('#').next().unwrap_or(target);
    let without_query = without_fragment
        .split('?')
        .next()
        .unwrap_or(without_fragment)
        .trim();
    if without_query.is_empty() || contains_template_markers(without_query) {
        return None;
    }
    Some(without_query.to_string())
}

fn looks_like_repo_path(text: &str) -> bool {
    if text.is_empty()
        || text.len() > 160
        || text.contains(char::is_whitespace)
        || text.contains('*')
        || text.contains("://")
        || text.contains("::")
        || text.starts_with('/')
        || text.starts_with('-')
        || text.starts_with('~')
        || contains_template_markers(text)
    {
        return false;
    }
    let base = strip_line_suffix(text);
    if MIME_PREFIXES.iter().any(|p| base.starts_with(p)) {
        return false;
    }
    if base.starts_with("./") || base.starts_with("../") {
        return true;
    }
    if !base.contains('/') {
        return false;
    }
    let first_seg = base.split('/').next().unwrap_or("");
    if first_seg.is_empty()
        || !first_seg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-')
    {
        return false;
    }
    // Avoid matching two-segment `owner/repo` GitHub slugs without an extension or trailing slash.
    let slash_count = base.bytes().filter(|&b| b == b'/').count();
    let last_seg = base.rsplit('/').next().unwrap_or("");
    base.ends_with('/') || slash_count >= 2 || last_seg.contains('.')
}

fn strip_line_suffix(s: &str) -> &str {
    // Handles `src/lib.rs:42` or `src/lib.rs:42:10`
    let mut parts = s.rsplitn(3, ':');
    let last = parts.next().unwrap_or("");
    if !last.is_empty()
        && last.chars().all(|c| c.is_ascii_digit())
        && let Some(mid) = parts.next()
    {
        if !mid.is_empty() && mid.chars().all(|c| c.is_ascii_digit()) {
            return parts.next().unwrap_or(s);
        }
        return s.rsplit_once(':').map_or(s, |(head, _)| head);
    }
    s
}

fn contains_template_markers(s: &str) -> bool {
    s.contains('<') || s.contains('>') || s.contains('{') || s.contains('}') || s.contains('$')
}

fn target_exists(repo: &Path, doc_dir: &Path, raw: &str) -> bool {
    let normalized = strip_line_suffix(raw).replace('\\', "/");
    let clean = normalized.trim_end_matches('/');
    if clean.is_empty() {
        return true;
    }
    doc_dir.join(clean).exists() || repo.join(clean).exists()
}
