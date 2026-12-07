use std::path::Path;

use crate::types::{DriftConfig, Finding};

pub fn check_terms(
    _repo: &Path,
    cfg: &DriftConfig,
    docs: &[(std::path::PathBuf, String)],
) -> Result<Vec<Finding>, String> {
    if cfg.banned_terms.is_empty() {
        return Ok(Vec::new());
    }

    let lowered_terms: Vec<(&str, String)> = cfg
        .banned_terms
        .iter()
        .map(|t| (t.as_str(), t.to_ascii_lowercase()))
        .collect();

    let mut findings = Vec::new();
    for (abs_doc, doc_display) in docs {
        let content = std::fs::read_to_string(abs_doc)
            .map_err(|e| format!("failed to read {}: {e}", abs_doc.display()))?;
        for (idx, line_str) in content.lines().enumerate() {
            let line_lower = line_str.to_ascii_lowercase();
            for (orig, needle) in &lowered_terms {
                if line_lower.contains(needle) {
                    findings.push(Finding {
                        doc_file: doc_display.clone(),
                        line: idx + 1,
                        check: "banned_term".to_string(),
                        subject: (*orig).to_string(),
                        detail: format!("stale/banned term `{orig}` found"),
                    });
                }
            }
        }
    }

    Ok(findings)
}
