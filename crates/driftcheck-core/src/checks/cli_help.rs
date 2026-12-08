use std::{
    collections::BTreeSet,
    path::Path,
    process::{Command, Output, Stdio},
    sync::mpsc,
};

use pulldown_cmark::{Event, Parser};
use regex::Regex;

use crate::{
    config::line_for_offset,
    types::{Cancel, CheckCoverage, DriftConfig, Finding},
};

pub fn check_cli_help(
    repo: &Path,
    cfg: &DriftConfig,
    docs: &[(std::path::PathBuf, String)],
    coverage: &mut CheckCoverage,
    cancel: Option<&Cancel>,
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

    let help_text = run_help(&bin_path, &["--help"], cancel)?;
    let flag_re = Regex::new(r"--[a-zA-Z0-9][a-zA-Z0-9-]*").map_err(|e| e.to_string())?;
    let mut live_flags: BTreeSet<String> = flag_re
        .find_iter(&help_text)
        .map(|m| m.as_str().to_string())
        .collect();

    // Also inspect top-level subcommands listed under `Commands:` in clap help.
    for sub in parse_subcommands(&help_text) {
        match run_help(&bin_path, &[&sub, "--help"], cancel) {
            Ok(sub_help) => {
                for m in flag_re.find_iter(&sub_help) {
                    live_flags.insert(m.as_str().to_string());
                }
            }
            Err(e) if cancel.is_some_and(Cancel::is_cancelled) => return Err(e),
            Err(_) => {}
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

enum HelpEvent {
    Exited(std::io::Result<Output>),
    Cancelled,
}

/// Run `<bin> <args>` with stdin closed (EOF), so a binary waiting for input cannot hang. Block
/// on the first event, either the child exiting or the explicit cancel signal; on cancel, kill
/// the whole child process tree.
fn run_help(bin: &Path, args: &[&str], cancel: Option<&Cancel>) -> Result<String, String> {
    let label = format!("{} {}", bin.display(), args.join(" "));
    if cancel.is_some_and(Cancel::is_cancelled) {
        return Err(format!("{label}: cancelled"));
    }
    let mut command = Command::new(bin);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // Own process group on Unix so cancel can kill grandchildren too.
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let child = command
        .spawn()
        .map_err(|e| format!("failed to run {label}: {e}"))?;
    let pid = child.id();
    let (tx, rx) = mpsc::channel();
    if let Some(cancel) = cancel {
        let tx = tx.clone();
        cancel.on_cancel(move || {
            let _ = tx.send(HelpEvent::Cancelled);
        });
    }
    std::thread::spawn(move || {
        let _ = tx.send(HelpEvent::Exited(child.wait_with_output()));
    });
    match rx.recv() {
        Ok(HelpEvent::Exited(output)) => {
            let output = output.map_err(|e| format!("failed to run {label}: {e}"))?;
            format_help_output(bin, args, output)
        }
        Ok(HelpEvent::Cancelled) => {
            kill_process_tree(pid);
            Err(format!("{label}: cancelled"))
        }
        Err(_) => Err(format!("{label}: help runner stopped unexpectedly")),
    }
}

/// Terminate a cancelled help subprocess and its descendants so none outlives the check.
fn kill_process_tree(pid: u32) {
    let pid = pid.to_string();
    let _ = if cfg!(windows) {
        Command::new("taskkill")
            .args(["/F", "/T", "/PID", &pid])
            .output()
    } else {
        Command::new("kill")
            .args(["-KILL", "--", &format!("-{pid}")])
            .output()
    };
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
