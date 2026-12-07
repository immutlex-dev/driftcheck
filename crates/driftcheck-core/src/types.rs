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

/// Result of a driftcheck operation, carrying both rendered output and finding count.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CheckOutput {
    pub rendered: String,
    pub finding_count: usize,
}

/// Optional per-repository configuration loaded from `.driftcheck.toml`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DriftConfig {
    pub docs: Vec<String>,
    pub extra_docs: Vec<String>,
    pub banned_terms: Vec<String>,
    pub cli_bin: Option<String>,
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
    pub ignore_paths: Vec<String>,
    pub ignore_symbols: Vec<String>,
}
