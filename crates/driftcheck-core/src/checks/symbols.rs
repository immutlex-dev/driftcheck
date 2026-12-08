use std::{collections::HashSet, path::Path};

use ignore::WalkBuilder;
use pulldown_cmark::{Event, Parser};
use regex::Regex;

use crate::{
    config::{display_path, is_ignored, line_for_offset},
    types::{CheckCoverage, DriftConfig, Finding},
};

const SOURCE_EXTENSIONS: &[&str] = &[
    "rs", "py", "ts", "tsx", "js", "jsx", "go", "toml", "json", "yaml", "yml", "sql",
];

pub fn check_symbols(
    repo: &Path,
    cfg: &DriftConfig,
    docs: &[(std::path::PathBuf, String)],
    coverage: &mut CheckCoverage,
) -> Result<Vec<Finding>, String> {
    let corpus_tokens = collect_source_tokens(repo, &cfg.ignore_paths, coverage)?;
    if corpus_tokens.is_empty() {
        coverage
            .skipped_checks
            .push("symbols (no supported source files found)".to_string());
        coverage
            .warnings
            .push("skipped symbols check: no supported source files found".to_string());
        return Ok(Vec::new());
    }

    let ignore_set: HashSet<&str> = cfg.ignore_symbols.iter().map(String::as_str).collect();
    let ident_re = Regex::new(r"^[A-Za-z_][A-Za-z0-9_]*(?:::[A-Za-z_][A-Za-z0-9_]*)*(?:\(\))?$")
        .map_err(|e| e.to_string())?;

    let mut findings = Vec::new();
    for (abs_doc, doc_display) in docs {
        let content = std::fs::read_to_string(abs_doc)
            .map_err(|e| format!("failed to read {}: {e}", abs_doc.display()))?;
        let parser = Parser::new(&content).into_offset_iter();
        for (event, range) in parser {
            if let Event::Code(code) = event {
                let raw = code.as_ref().trim();
                if !ident_re.is_match(raw) {
                    continue;
                }
                let sym = raw.trim_end_matches("()");
                if ignore_set.contains(raw) || ignore_set.contains(sym) || !is_checkable_symbol(sym)
                {
                    continue;
                }
                let leaf = sym.rsplit("::").next().unwrap_or(sym);
                if !corpus_tokens.contains(leaf) {
                    let line = line_for_offset(&content, range.start);
                    findings.push(Finding {
                        doc_file: doc_display.clone(),
                        line,
                        check: "orphaned_symbol".to_string(),
                        subject: raw.to_string(),
                        detail: format!("symbol `{raw}` not found in repository source"),
                    });
                }
            }
        }
    }

    Ok(findings)
}

fn is_checkable_symbol(sym: &str) -> bool {
    if sym.len() < 4 {
        return false;
    }
    // Check snake_case / SCREAMING_SNAKE_CASE / qualified :: paths / CamelCase types.
    let has_underscore = sym.contains('_');
    let has_path = sym.contains("::");
    let is_camel = sym.starts_with(|c: char| c.is_ascii_uppercase())
        && sym.chars().any(|c| c.is_ascii_lowercase())
        && sym.chars().filter(|c| c.is_ascii_uppercase()).count() >= 2;
    has_underscore || has_path || is_camel
}

fn collect_source_tokens(
    repo: &Path,
    ignore_paths: &[String],
    coverage: &mut CheckCoverage,
) -> Result<HashSet<String>, String> {
    let token_re = Regex::new(r"[A-Za-z_][A-Za-z0-9_]*").map_err(|e| e.to_string())?;
    let mut tokens = HashSet::new();

    for entry in WalkBuilder::new(repo)
        .standard_filters(true)
        .build()
        .flatten()
    {
        let path = entry.path();
        if !path.is_file() || is_ignored(repo, path, ignore_paths) {
            continue;
        }
        let is_src = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| {
                SOURCE_EXTENSIONS
                    .iter()
                    .any(|s| ext.eq_ignore_ascii_case(s))
            });
        if !is_src {
            continue;
        }
        match std::fs::read_to_string(path) {
            Ok(text) => {
                for m in token_re.find_iter(&text) {
                    tokens.insert(m.as_str().to_string());
                }
            }
            Err(err) => {
                let rel = display_path(repo, path);
                coverage
                    .warnings
                    .push(format!("unreadable source file `{rel}`: {err}"));
                coverage.unreadable_files.push(rel);
            }
        }
    }

    Ok(tokens)
}
