use serde::{Deserialize, Serialize};

/// A single deterministic doc-vs-code drift finding.
#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub struct Finding {
    pub doc_file: String,
    pub line: usize,
    pub check: String,
    pub subject: String,
    pub detail: String,
}

/// Coverage and diagnostic summary for a driftcheck run.
#[derive(Debug, Clone, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct CheckCoverage {
    pub docs_scanned: usize,
    pub missing_doc_roots: Vec<String>,
    pub unreadable_files: Vec<String>,
    pub skipped_checks: Vec<String>,
    pub warnings: Vec<String>,
}

impl CheckCoverage {
    /// Format a concise human-readable coverage and warning summary.
    pub fn format_summary(&self) -> String {
        let mut lines = vec![format!("coverage: {} doc(s) scanned", self.docs_scanned)];
        if !self.missing_doc_roots.is_empty() {
            lines.push(format!(
                "missing doc roots: {}",
                self.missing_doc_roots.join(", ")
            ));
        }
        if !self.unreadable_files.is_empty() {
            lines.push(format!(
                "unreadable files: {}",
                self.unreadable_files.join(", ")
            ));
        }
        if !self.skipped_checks.is_empty() {
            lines.push(format!(
                "skipped checks: {}",
                self.skipped_checks.join(", ")
            ));
        }
        for w in &self.warnings {
            lines.push(format!("warning: {w}"));
        }
        lines.join("\n")
    }
}

/// Result of a driftcheck operation, carrying rendered output, finding count, and coverage.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CheckOutput {
    pub rendered: String,
    pub finding_count: usize,
    pub coverage: CheckCoverage,
}

/// Optional per-repository configuration loaded from `.driftcheck.toml`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DriftConfig {
    pub docs: Vec<String>,
    pub extra_docs: Vec<String>,
    pub banned_terms: Vec<String>,
    pub cli_bin: Option<String>,
    pub cli_timeout_ms: Option<u64>,
    pub ignore_paths: Vec<String>,
    pub ignore_symbols: Vec<String>,
}

/// Effective parameters for running a drift check.
#[derive(Debug, Clone, Default)]
pub struct CheckRequest {
    pub repo: std::path::PathBuf,
    pub config_path: Option<std::path::PathBuf>,
    pub docs: Vec<String>,
    pub extra_docs: Vec<std::path::PathBuf>,
    pub banned_terms: Vec<String>,
    pub cli_bin: Option<String>,
    pub cli_timeout_ms: Option<u64>,
    pub ignore_paths: Vec<String>,
    pub ignore_symbols: Vec<String>,
}
