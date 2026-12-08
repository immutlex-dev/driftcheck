use std::path::{Path, PathBuf};

use ignore::WalkBuilder;

use crate::types::{CheckCoverage, CheckRequest, DriftConfig};

/// Load `.driftcheck.toml` (explicit path or `<repo>/.driftcheck.toml`) and merge request overrides.
pub fn resolve_config(req: &CheckRequest) -> Result<(PathBuf, DriftConfig), String> {
    let repo = req
        .repo
        .canonicalize()
        .map_err(|e| format!("invalid repo path {}: {e}", req.repo.display()))?;

    let cfg_path = req
        .config_path
        .clone()
        .unwrap_or_else(|| repo.join(".driftcheck.toml"));

    let mut cfg = if cfg_path.exists() {
        let raw = std::fs::read_to_string(&cfg_path)
            .map_err(|e| format!("failed to read {}: {e}", cfg_path.display()))?;
        toml::from_str::<DriftConfig>(&raw)
            .map_err(|e| format!("invalid TOML in {}: {e}", cfg_path.display()))?
    } else {
        DriftConfig::default()
    };

    if !req.docs.is_empty() {
        cfg.docs = req.docs.clone();
    }
    if cfg.docs.is_empty() {
        cfg.docs = vec!["README.md".to_string(), "docs".to_string()];
    }

    for extra in &req.extra_docs {
        cfg.extra_docs.push(extra.display().to_string());
    }
    for term in &req.banned_terms {
        if !cfg.banned_terms.iter().any(|t| t == term) {
            cfg.banned_terms.push(term.clone());
        }
    }
    if let Some(bin) = &req.cli_bin {
        cfg.cli_bin = Some(bin.clone());
    }
    if let Some(timeout_ms) = req.cli_timeout_ms {
        cfg.cli_timeout_ms = Some(timeout_ms);
    }
    for p in &req.ignore_paths {
        cfg.ignore_paths.push(p.clone());
    }
    for s in &req.ignore_symbols {
        cfg.ignore_symbols.push(s.clone());
    }

    Ok((repo, cfg))
}

/// Discover all Markdown documentation files from configured `docs` and `extra_docs` entries,
/// recording missing roots and scanned document count in `coverage`.
pub fn collect_doc_files(
    repo: &Path,
    cfg: &DriftConfig,
    coverage: &mut CheckCoverage,
) -> Vec<(PathBuf, String)> {
    let mut files = Vec::new();
    let mut seen = std::collections::BTreeSet::new();

    let mut roots: Vec<(String, PathBuf)> = cfg
        .docs
        .iter()
        .map(|entry| {
            let p = Path::new(entry);
            let abs = if p.is_absolute() {
                p.to_path_buf()
            } else {
                repo.join(p)
            };
            (entry.clone(), abs)
        })
        .collect();

    for extra in &cfg.extra_docs {
        let p = Path::new(extra);
        let abs = if p.is_absolute() {
            p.to_path_buf()
        } else {
            repo.join(p)
        };
        roots.push((extra.clone(), abs));
    }

    for (raw_entry, root) in roots {
        if !root.exists() {
            let label = display_path(repo, &root);
            let missing = if label.is_empty() { raw_entry } else { label };
            coverage
                .warnings
                .push(format!("missing documentation root `{missing}`"));
            coverage.missing_doc_roots.push(missing);
            continue;
        }
        if root.is_file() {
            if is_markdown(&root) && seen.insert(root.clone()) {
                let display = display_path(repo, &root);
                files.push((root, display));
            }
            continue;
        }
        for entry in WalkBuilder::new(&root)
            .standard_filters(true)
            .build()
            .flatten()
        {
            let path = entry.path();
            if path.is_file() && is_markdown(path) && !is_ignored(repo, path, &cfg.ignore_paths) {
                let canon = path.to_path_buf();
                if seen.insert(canon.clone()) {
                    let display = display_path(repo, &canon);
                    files.push((canon, display));
                }
            }
        }
    }

    files.sort_by(|a, b| a.1.cmp(&b.1));
    coverage.docs_scanned = files.len();
    files
}

fn is_markdown(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("md") || ext.eq_ignore_ascii_case("mdx"))
}

pub fn is_ignored(repo: &Path, path: &Path, ignore_paths: &[String]) -> bool {
    let rel = path
        .strip_prefix(repo)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/");
    ignore_paths.iter().any(|pat| {
        let pat = pat.trim_end_matches('/');
        rel == pat || rel.starts_with(&format!("{pat}/")) || rel.contains(pat)
    })
}

pub fn display_path(repo: &Path, path: &Path) -> String {
    path.strip_prefix(repo)
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|_| path.to_string_lossy().replace('\\', "/"))
}

/// Convert a byte offset in `text` to a 1-based line number.
pub fn line_for_offset(text: &str, offset: usize) -> usize {
    let clamped = offset.min(text.len());
    text[..clamped].bytes().filter(|&b| b == b'\n').count() + 1
}
