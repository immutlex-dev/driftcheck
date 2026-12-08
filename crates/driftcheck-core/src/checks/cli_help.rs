use std::{
    collections::BTreeSet,
    path::Path,
    process::{Command, Output, Stdio},
};

use pulldown_cmark::{Event, Parser};
use regex::Regex;

use crate::{
    config::line_for_offset,
    types::{CheckCoverage, DriftConfig, Finding},
};

pub fn check_cli_help(
    repo: &Path,
    cfg: &DriftConfig,
    docs: &[(std::path::PathBuf, String)],
    coverage: &mut CheckCoverage,
) -> Result<Vec<Finding>, String> {
    let Some(cli_bin) = cfg.cli_bin.as_deref() else {
        coverage
            .skipped_checks
            .push("cli_help (cli_bin not configured)".to_string());
        coverage
            .warnings
            .push("skipped cli_help check: cli_bin not configured".to_string());
        return Ok(Vec::new());
    };

    let bin_path = {
        let p = Path::new(cli_bin);
        if p.is_absolute() {
            p.to_path_buf()
        } else {
            repo.join(p)
        }
    };

    let help_text = run_help(&bin_path, &["--help"], cfg.cli_timeout_ms)?;
    let flag_re = Regex::new(r"--[a-zA-Z0-9][a-zA-Z0-9-]*").map_err(|e| e.to_string())?;
    let mut live_flags: BTreeSet<String> = flag_re
        .find_iter(&help_text)
        .map(|m| m.as_str().to_string())
        .collect();

    // Also inspect top-level subcommands listed under `Commands:` in clap help.
    for sub in parse_subcommands(&help_text) {
        if let Ok(sub_help) = run_help(&bin_path, &[&sub, "--help"], cfg.cli_timeout_ms) {
            for m in flag_re.find_iter(&sub_help) {
                live_flags.insert(m.as_str().to_string());
            }
        }
    }

    let mut findings = Vec::new();
    for (abs_doc, doc_display) in docs {
        let content = std::fs::read_to_string(abs_doc)
            .map_err(|e| format!("failed to read {}: {e}", abs_doc.display()))?;
        let parser = Parser::new(&content).into_offset_iter();
        for (event, range) in parser {
            if let Event::Code(code) = event {
                let line = line_for_offset(&content, range.start);
                for m in flag_re.find_iter(code.as_ref()) {
                    let flag = m.as_str();
                    if flag.len() <= 2 || flag == "--" {
                        continue;
                    }
                    if !live_flags.contains(flag) {
                        findings.push(Finding {
                            doc_file: doc_display.clone(),
                            line,
                            check: "cli_flag_drift".to_string(),
                            subject: flag.to_string(),
                            detail: format!(
                                "documented flag `{flag}` not found in `{cli_bin} --help`"
                            ),
                        });
                    }
                }
            }
        }
    }

    Ok(findings)
}

fn run_help(bin: &Path, args: &[&str], timeout_ms: Option<u64>) -> Result<String, String> {
    if let Some(ms) = timeout_ms {
        return run_help_with_timeout(bin, args, ms);
    }
    let output = Command::new(bin)
        .args(args)
        .output()
        .map_err(|e| format!("failed to run {} {}: {e}", bin.display(), args.join(" ")))?;
    format_help_output(bin, args, output)
}

fn run_help_with_timeout(bin: &Path, args: &[&str], timeout_ms: u64) -> Result<String, String> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .map_err(|e| format!("failed to create timeout runtime: {e}"))?;
    let child = Command::new(bin)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("failed to run {} {}: {e}", bin.display(), args.join(" ")))?;
    let pid = child.id();
    let (tx, rx) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        let _ = tx.send(child.wait_with_output());
    });
    let bin_display = bin.display().to_string();
    let args_joined = args.join(" ");
    let output = rt
        .block_on(await_output_with_budget(
            rx,
            serde_json::Value::from(timeout_ms),
        ))
        .map_err(|e| {
            kill_process(pid);
            format!("{bin_display} {args_joined}: {e}")
        })?;
    format_help_output(bin, args, output)
}

/// Terminate a help subprocess that exceeded its budget so it does not outlive the check.
fn kill_process(pid: u32) {
    let pid = pid.to_string();
    let _ = if cfg!(windows) {
        Command::new("taskkill").args(["/F", "/T", "/PID", &pid]).output()
    } else {
        Command::new("kill").args(["-KILL", &pid]).output()
    };
}

async fn await_output_with_budget(
    rx: tokio::sync::oneshot::Receiver<std::io::Result<Output>>,
    budget_json: serde_json::Value,
) -> Result<Output, String> {
    let timeout_ms: u64 =
        serde_json::from_value(budget_json).map_err(|e| format!("invalid timeout budget: {e}"))?;
    let budget = std::time::Duration::from_millis(timeout_ms);
    let deadline = tokio::time::sleep_until(tokio::time::Instant::now() + budget);
    tokio::pin!(deadline);
    tokio::select! {
        res = rx => res
            .map_err(|_| "waiter dropped".to_string())?
            .map_err(|e| format!("failed to run: {e}")),
        _ = &mut deadline => Err(format!("timed out after {timeout_ms}ms")),
    }
}

fn format_help_output(bin: &Path, args: &[&str], output: Output) -> Result<String, String> {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() && stdout.is_empty() {
        return Err(format!(
            "{} {} exited with {}: {}",
            bin.display(),
            args.join(" "),
            output.status,
            stderr.trim()
        ));
    }
    Ok(format!("{stdout}\n{stderr}"))
}

fn parse_subcommands(help: &str) -> Vec<String> {
    let mut subs = Vec::new();
    let mut in_commands = false;
    for line in help.lines() {
        let trimmed = line.trim();
        if trimmed.eq_ignore_ascii_case("Commands:") {
            in_commands = true;
            continue;
        }
        if in_commands {
            if trimmed.is_empty() || !line.starts_with(' ') {
                if !trimmed.is_empty() && !line.starts_with(' ') {
                    in_commands = false;
                }
                continue;
            }
            if let Some(cmd) = trimmed.split_whitespace().next()
                && cmd != "help"
                && cmd
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            {
                subs.push(cmd.to_string());
            }
        }
    }
    subs
}
