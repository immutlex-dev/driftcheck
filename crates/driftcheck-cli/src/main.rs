#![forbid(unsafe_code)]

use std::{path::PathBuf, process::ExitCode};

use clap::{Args, Parser, Subcommand};
use driftcheck_core::{
    Cancel, CheckOutput, CheckRequest, ColorMode, OutputFormat, check_all_to_string_with_color,
    check_cli_help_to_string_with_color, check_paths_to_string_with_color,
    check_symbols_to_string_with_color, check_terms_to_string_with_color,
};

#[derive(Debug, Parser)]
#[command(
    name = "driftcheck",
    version,
    about = "Deterministic doc-vs-code drift checker"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Run all configured drift checks.
    Check(CommonArgs),
    /// Check Markdown links and backticked paths.
    Paths(CommonArgs),
    /// Check for banned or stale legacy terms.
    Terms(CommonArgs),
    /// Compare documented --flags against `<cli-bin> --help`.
    CliHelp(CommonArgs),
    /// Check backticked code identifiers against source files.
    Symbols(CommonArgs),
}

#[derive(Debug, Args)]
struct CommonArgs {
    #[arg(long, default_value = ".")]
    repo: PathBuf,
    #[arg(long)]
    config: Option<PathBuf>,
    #[arg(long = "doc")]
    docs: Vec<String>,
    #[arg(long = "extra-doc")]
    extra_docs: Vec<PathBuf>,
    #[arg(long = "ban")]
    banned_terms: Vec<String>,
    #[arg(long)]
    cli_bin: Option<String>,
    #[arg(long = "ignore-path")]
    ignore_paths: Vec<String>,
    #[arg(long = "ignore-symbol")]
    ignore_symbols: Vec<String>,
    #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
    format: OutputFormat,
    #[arg(long, value_enum, default_value_t = ColorMode::Auto)]
    color: ColorMode,
    #[arg(long)]
    coverage: bool,
}

impl From<CommonArgs> for (CheckRequest, OutputFormat, ColorMode, bool) {
    fn from(a: CommonArgs) -> Self {
        (
            CheckRequest {
                repo: a.repo,
                config_path: a.config,
                docs: a.docs,
                extra_docs: a.extra_docs,
                banned_terms: a.banned_terms,
                cli_bin: a.cli_bin,
                ignore_paths: a.ignore_paths,
                ignore_symbols: a.ignore_symbols,
                cancel: None,
            },
            a.format,
            a.color,
            a.coverage,
        )
    }
}

fn emit(res: Result<CheckOutput, String>, show_coverage: bool) -> ExitCode {
    match res {
        Ok(out) => {
            if !out.rendered.is_empty() {
                println!("{}", out.rendered);
            }
            if show_coverage {
                eprintln!("{}", out.coverage.format_summary());
            }
            if out.finding_count > 0 {
                ExitCode::from(1)
            } else {
                ExitCode::SUCCESS
            }
        }
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::from(2)
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    // Ctrl-C / SIGTERM is the cancel event: it kills a running help child and ends the check.
    let cancel = Cancel::new();
    let on_signal = cancel.clone();
    if let Err(e) = ctrlc::set_handler(move || on_signal.cancel()) {
        eprintln!("error: failed to install interrupt handler: {e}");
        return ExitCode::from(2);
    }
    let (res, show_coverage) = match cli.command {
        Command::Check(args) => {
            let (mut req, fmt, color, cov): (CheckRequest, _, _, _) = args.into();
            req.cancel = Some(cancel.clone());
            (check_all_to_string_with_color(&req, fmt, color), cov)
        }
        Command::Paths(args) => {
            let (mut req, fmt, color, cov): (CheckRequest, _, _, _) = args.into();
            req.cancel = Some(cancel.clone());
            (check_paths_to_string_with_color(&req, fmt, color), cov)
        }
        Command::Terms(args) => {
            let (mut req, fmt, color, cov): (CheckRequest, _, _, _) = args.into();
            req.cancel = Some(cancel.clone());
            (check_terms_to_string_with_color(&req, fmt, color), cov)
        }
        Command::CliHelp(args) => {
            let (mut req, fmt, color, cov): (CheckRequest, _, _, _) = args.into();
            req.cancel = Some(cancel.clone());
            (check_cli_help_to_string_with_color(&req, fmt, color), cov)
        }
        Command::Symbols(args) => {
            let (mut req, fmt, color, cov): (CheckRequest, _, _, _) = args.into();
            req.cancel = Some(cancel.clone());
            (check_symbols_to_string_with_color(&req, fmt, color), cov)
        }
    };
    emit(res, show_coverage)
}
