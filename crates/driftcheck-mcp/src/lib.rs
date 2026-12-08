#![forbid(unsafe_code)]
//! MCP adapter over shared `driftcheck-core` handlers.

use std::{borrow::Cow, net::SocketAddr, path::PathBuf, sync::Arc};

use driftcheck_core::{
    Cancel, CheckOutput, CheckRequest, OutputFormat, check_all_to_string, check_cli_help_to_string,
    check_paths_to_string, check_symbols_to_string, check_terms_to_string,
};
use rmcp::{
    ErrorData as McpError, RoleServer, ServerHandler, ServiceExt,
    handler::server::{tool::ToolRouter, wrapper::Parameters},
    model::{
        CallToolResult, ContentBlock, Implementation, ProtocolVersion, ServerCapabilities,
        ServerConfig,
    },
    service::RequestContext,
    tool, tool_handler, tool_router,
    transport::{
        stdio,
        streamable_http_server::{
            StreamableHttpServerConfig, StreamableHttpService, session::never::NeverSessionManager,
        },
    },
};
use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Clone, Copy, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ToolOutputFormat {
    #[default]
    Text,
    Json,
    Csv,
}

impl From<ToolOutputFormat> for OutputFormat {
    fn from(value: ToolOutputFormat) -> Self {
        match value {
            ToolOutputFormat::Text => Self::Text,
            ToolOutputFormat::Json => Self::Json,
            ToolOutputFormat::Csv => Self::Csv,
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CheckParams {
    pub repo: Option<String>,
    pub config: Option<String>,
    #[serde(default)]
    pub docs: Vec<String>,
    #[serde(default)]
    pub extra_docs: Vec<String>,
    #[serde(default)]
    pub banned_terms: Vec<String>,
    pub cli_bin: Option<String>,
    #[serde(default)]
    pub ignore_paths: Vec<String>,
    #[serde(default)]
    pub ignore_symbols: Vec<String>,
    #[serde(default)]
    pub format: ToolOutputFormat,
}

impl CheckParams {
    pub fn into_request(self) -> (CheckRequest, OutputFormat) {
        (
            CheckRequest {
                repo: PathBuf::from(self.repo.unwrap_or_else(|| ".".to_string())),
                config_path: self.config.map(PathBuf::from),
                docs: self.docs,
                extra_docs: self.extra_docs.into_iter().map(PathBuf::from).collect(),
                banned_terms: self.banned_terms,
                cli_bin: self.cli_bin,
                ignore_paths: self.ignore_paths,
                ignore_symbols: self.ignore_symbols,
                cancel: None,
            },
            self.format.into(),
        )
    }
}

fn tool_result(res: Result<CheckOutput, String>) -> Result<CallToolResult, McpError> {
    match res {
        Ok(out) => Ok(CallToolResult::success(vec![
            ContentBlock::text(out.rendered),
            ContentBlock::text(out.coverage.format_summary()),
        ])),
        Err(err) => Ok(CallToolResult::error(vec![ContentBlock::text(err)])),
    }
}

/// Run a blocking check off the async runtime and kill its help child when the MCP client
/// cancels the request (or disconnects), an event rather than a deadline.
pub async fn run_check(
    cancelled: impl std::future::Future<Output = ()>,
    mut req: CheckRequest,
    check: fn(&CheckRequest, OutputFormat) -> Result<CheckOutput, String>,
    fmt: OutputFormat,
) -> Result<CallToolResult, McpError> {
    let cancel = Cancel::new();
    req.cancel = Some(cancel.clone());
    let mut task = tokio::task::spawn_blocking(move || check(&req, fmt));
    let joined = tokio::select! {
        done = &mut task => done,
        () = cancelled => {
            cancel.cancel();
            task.await
        }
    };
    tool_result(joined.unwrap_or_else(|e| Err(format!("check task failed: {e}"))))
}

#[derive(Clone)]
pub struct DriftcheckMcpServer {
    tool_router: ToolRouter<Self>,
}

impl Default for DriftcheckMcpServer {
    fn default() -> Self {
        Self::new()
    }
}

#[tool_router]
impl DriftcheckMcpServer {
    pub fn new() -> Self {
        Self {
            tool_router: Self::tool_router(),
        }
    }

    #[tool(description = "Run all configured deterministic doc-vs-code drift checks.")]
    pub async fn check(
        &self,
        params: Parameters<CheckParams>,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let (req, fmt) = params.0.into_request();
        run_check(ctx.ct.cancelled(), req, check_all_to_string, fmt).await
    }

    #[tool(description = "Check Markdown links and backticked file paths.")]
    pub async fn paths(
        &self,
        params: Parameters<CheckParams>,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let (req, fmt) = params.0.into_request();
        run_check(ctx.ct.cancelled(), req, check_paths_to_string, fmt).await
    }

    #[tool(description = "Check for banned or stale legacy terms.")]
    pub async fn terms(
        &self,
        params: Parameters<CheckParams>,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let (req, fmt) = params.0.into_request();
        run_check(ctx.ct.cancelled(), req, check_terms_to_string, fmt).await
    }

    #[tool(description = "Compare documented --flags against `<cli-bin> --help`.")]
    pub async fn cli_help(
        &self,
        params: Parameters<CheckParams>,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let (req, fmt) = params.0.into_request();
        run_check(ctx.ct.cancelled(), req, check_cli_help_to_string, fmt).await
    }

    #[tool(description = "Check backticked code identifiers against source files.")]
    pub async fn symbols(
        &self,
        params: Parameters<CheckParams>,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let (req, fmt) = params.0.into_request();
        run_check(ctx.ct.cancelled(), req, check_symbols_to_string, fmt).await
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for DriftcheckMcpServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_protocol_version(ProtocolVersion::V_2026_07_28)
            .with_server_info(Implementation::new(
                "driftcheck-mcp",
                env!("CARGO_PKG_VERSION"),
            ))
            .with_instructions(
                "Deterministic doc-vs-code drift checks sharing *_to_string handlers with driftcheck CLI.",
            )
    }

    fn supported_protocol_versions(&self) -> Cow<'static, [ProtocolVersion]> {
        Cow::Borrowed(&[ProtocolVersion::V_2026_07_28])
    }
}

pub fn build_http_router() -> axum::Router {
    let server_config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_stateless_protocol_metadata_required(true)
        .with_json_response(true)
        .with_sse_keep_alive(None)
        .with_sse_retry(None);
    let mcp_service: StreamableHttpService<DriftcheckMcpServer, NeverSessionManager> =
        StreamableHttpService::new(
            || Ok(DriftcheckMcpServer::new()),
            Arc::new(NeverSessionManager::default()),
            server_config,
        );
    axum::Router::new()
        .nest_service("/mcp", mcp_service)
        .route("/health", axum::routing::get(|| async { "ok" }))
}

pub async fn run_stdio() -> anyhow::Result<()> {
    DriftcheckMcpServer::new()
        .serve(stdio())
        .await?
        .waiting()
        .await?;
    Ok(())
}

pub async fn run_http(bind: SocketAddr) -> anyhow::Result<()> {
    let listener = tokio::net::TcpListener::bind(bind).await?;
    axum::serve(listener, build_http_router()).await?;
    Ok(())
}
