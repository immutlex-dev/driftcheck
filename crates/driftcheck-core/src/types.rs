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

/// Explicit cancellation signal. Calling [`Cancel::cancel`] wakes every registered waiter;
/// there is no clock involved.
#[derive(Clone, Default)]
pub struct Cancel(std::sync::Arc<std::sync::Mutex<CancelState>>);

#[derive(Default)]
struct CancelState {
    cancelled: bool,
    waiters: Vec<Box<dyn FnOnce() + Send>>,
}

impl std::fmt::Debug for Cancel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Cancel")
            .field("cancelled", &self.is_cancelled())
            .finish()
    }
}

impl Cancel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.lock().map(|s| s.cancelled).unwrap_or(true)
    }

    /// Fire the signal once; later calls are no-ops.
    pub fn cancel(&self) {
        let waiters = match self.0.lock() {
            Ok(mut s) if !s.cancelled => {
                s.cancelled = true;
                std::mem::take(&mut s.waiters)
            }
            _ => return,
        };
        for w in waiters {
            w();
        }
    }

    /// Run `f` when the signal fires, or immediately if it already has.
    pub fn on_cancel(&self, f: impl FnOnce() + Send + 'static) {
        let run_now = match self.0.lock() {
            Ok(mut s) if !s.cancelled => {
                s.waiters.push(Box::new(f));
                return;
            }
            _ => f,
        };
        run_now();
    }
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
    pub cancel: Option<Cancel>,
}
