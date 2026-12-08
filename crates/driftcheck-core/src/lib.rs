#![forbid(unsafe_code)]
//! Deterministic doc-vs-code drift checks with shared `*_to_string` handlers.

pub mod checks;
pub mod color;
pub mod config;
pub mod format;
pub mod types;

pub use color::{ColorMode, Painter, effective_color};
use config::{collect_doc_files, resolve_config};
pub use format::OutputFormat;
pub use types::{Cancel, CheckCoverage, CheckOutput, CheckRequest, DriftConfig, Finding};

fn render_findings(
    mut findings: Vec<Finding>,
    coverage: CheckCoverage,
    format: OutputFormat,
    color: ColorMode,
) -> Result<CheckOutput, String> {
    findings.sort();
    findings.dedup();
    let finding_count = findings.len();
    let columns = vec![
        "doc_file".to_string(),
        "line".to_string(),
        "check".to_string(),
        "subject".to_string(),
        "detail".to_string(),
    ];
    let rows: Vec<Vec<String>> = findings
        .iter()
        .map(|f| {
            vec![
                f.doc_file.clone(),
                f.line.to_string(),
                f.check.clone(),
                f.subject.clone(),
                f.detail.clone(),
            ]
        })
        .collect();
    let json_val = serde_json::to_value(&findings).map_err(|e| e.to_string())?;
    let painter = Painter::new(effective_color(color));
    let rendered = format::render_table_painted(&columns, &rows, format, &json_val, painter)?;
    Ok(CheckOutput {
        rendered,
        finding_count,
        coverage,
    })
}

pub fn check_paths_to_string(
    req: &CheckRequest,
    format: OutputFormat,
) -> Result<CheckOutput, String> {
    check_paths_to_string_with_color(req, format, ColorMode::Never)
}

pub fn check_paths_to_string_with_color(
    req: &CheckRequest,
    format: OutputFormat,
    color: ColorMode,
) -> Result<CheckOutput, String> {
    let (repo, cfg) = resolve_config(req)?;
    let mut coverage = CheckCoverage::default();
    let docs = collect_doc_files(&repo, &cfg, &mut coverage);
    let findings = checks::paths::check_paths(&repo, &cfg, &docs)?;
    render_findings(findings, coverage, format, color)
}

pub fn check_terms_to_string(
    req: &CheckRequest,
    format: OutputFormat,
) -> Result<CheckOutput, String> {
    check_terms_to_string_with_color(req, format, ColorMode::Never)
}

pub fn check_terms_to_string_with_color(
    req: &CheckRequest,
    format: OutputFormat,
    color: ColorMode,
) -> Result<CheckOutput, String> {
    let (repo, cfg) = resolve_config(req)?;
    let mut coverage = CheckCoverage::default();
    let docs = collect_doc_files(&repo, &cfg, &mut coverage);
    let findings = checks::terms::check_terms(&repo, &cfg, &docs)?;
    render_findings(findings, coverage, format, color)
}

pub fn check_cli_help_to_string(
    req: &CheckRequest,
    format: OutputFormat,
) -> Result<CheckOutput, String> {
    check_cli_help_to_string_with_color(req, format, ColorMode::Never)
}

pub fn check_cli_help_to_string_with_color(
    req: &CheckRequest,
    format: OutputFormat,
    color: ColorMode,
) -> Result<CheckOutput, String> {
    let (repo, cfg) = resolve_config(req)?;
    let mut coverage = CheckCoverage::default();
    let docs = collect_doc_files(&repo, &cfg, &mut coverage);
    let findings =
        checks::cli_help::check_cli_help(&repo, &cfg, &docs, &mut coverage, req.cancel.as_ref())?;
    render_findings(findings, coverage, format, color)
}

pub fn check_symbols_to_string(
    req: &CheckRequest,
    format: OutputFormat,
) -> Result<CheckOutput, String> {
    check_symbols_to_string_with_color(req, format, ColorMode::Never)
}

pub fn check_symbols_to_string_with_color(
    req: &CheckRequest,
    format: OutputFormat,
    color: ColorMode,
) -> Result<CheckOutput, String> {
    let (repo, cfg) = resolve_config(req)?;
    let mut coverage = CheckCoverage::default();
    let docs = collect_doc_files(&repo, &cfg, &mut coverage);
    let findings = checks::symbols::check_symbols(&repo, &cfg, &docs, &mut coverage)?;
    render_findings(findings, coverage, format, color)
}

pub fn check_all_to_string(
    req: &CheckRequest,
    format: OutputFormat,
) -> Result<CheckOutput, String> {
    check_all_to_string_with_color(req, format, ColorMode::Never)
}

pub fn check_all_to_string_with_color(
    req: &CheckRequest,
    format: OutputFormat,
    color: ColorMode,
) -> Result<CheckOutput, String> {
    let (repo, cfg) = resolve_config(req)?;
    let mut coverage = CheckCoverage::default();
    let docs = collect_doc_files(&repo, &cfg, &mut coverage);
    let mut findings = Vec::new();
    findings.extend(checks::paths::check_paths(&repo, &cfg, &docs)?);
    findings.extend(checks::terms::check_terms(&repo, &cfg, &docs)?);
    findings.extend(checks::cli_help::check_cli_help(
        &repo,
        &cfg,
        &docs,
        &mut coverage,
        req.cancel.as_ref(),
    )?);
    findings.extend(checks::symbols::check_symbols(
        &repo,
        &cfg,
        &docs,
        &mut coverage,
    )?);
    render_findings(findings, coverage, format, color)
}
