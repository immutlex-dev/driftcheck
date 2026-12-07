#![forbid(unsafe_code)]

use std::net::SocketAddr;

use anyhow::Result;
use clap::Parser;
use tracing_subscriber::EnvFilter;

#[derive(Debug, Parser)]
#[command(version, about = "driftcheck MCP server over stdio or Streamable HTTP")]
struct Args {
    #[arg(long, conflicts_with = "http")]
    stdio: bool,
    #[arg(
        long,
        value_name = "ADDR",
        num_args = 0..=1,
        default_missing_value = "127.0.0.1:8781"
    )]
    http: Option<SocketAddr>,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("warn")),
        )
        .with_ansi(false)
        .with_writer(std::io::stderr)
        .without_time()
        .init();
    let args = Args::parse();
    if args.stdio {
        return driftcheck_mcp::run_stdio().await;
    }
    match args.http {
        Some(bind) => driftcheck_mcp::run_http(bind).await,
        None => driftcheck_mcp::run_stdio().await,
    }
}
