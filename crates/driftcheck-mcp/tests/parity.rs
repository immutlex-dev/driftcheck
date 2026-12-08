use driftcheck_core::{
    CheckRequest, OutputFormat, check_all_to_string, check_paths_to_string,
    check_symbols_to_string, check_terms_to_string,
};
use driftcheck_mcp::{CheckParams, ToolOutputFormat, run_check};
use tempfile::TempDir;

#[tokio::test]
async fn mcp_and_core_produce_identical_bytes_across_formats() {
    let dir = TempDir::new().unwrap();
    std::fs::create_dir_all(dir.path().join("src")).unwrap();
    std::fs::write(dir.path().join("src/lib.rs"), "pub fn ok_fn() {}\n").unwrap();
    std::fs::write(
        dir.path().join("README.md"),
        "Broken [doc](docs/gone.md), old term legacy_host, dead `old_fn()`.\n",
    )
    .unwrap();
    let repo_str = dir.path().display().to_string();

    for (tool_fmt, core_fmt) in [
        (ToolOutputFormat::Text, OutputFormat::Text),
        (ToolOutputFormat::Json, OutputFormat::Json),
        (ToolOutputFormat::Csv, OutputFormat::Csv),
    ] {
        let req = CheckRequest {
            repo: dir.path().to_path_buf(),
            banned_terms: vec!["legacy_host".to_string()],
            ..Default::default()
        };
        let params = CheckParams {
            repo: Some(repo_str.clone()),
            banned_terms: vec!["legacy_host".to_string()],
            format: tool_fmt,
            ..Default::default()
        };

        let mcp_all = run_check_for(&params, check_all_to_string).await.unwrap();
        let core_all = check_all_to_string(&req, core_fmt).unwrap();
        assert_eq!(mcp_all.is_error, Some(false));
        assert_eq!(
            mcp_all.content[0].as_text().unwrap().text,
            core_all.rendered
        );

        let mcp_paths = run_check_for(&params, check_paths_to_string).await.unwrap();
        let core_paths = check_paths_to_string(&req, core_fmt).unwrap();
        assert_eq!(
            mcp_paths.content[0].as_text().unwrap().text,
            core_paths.rendered
        );

        let mcp_terms = run_check_for(&params, check_terms_to_string).await.unwrap();
        let core_terms = check_terms_to_string(&req, core_fmt).unwrap();
        assert_eq!(
            mcp_terms.content[0].as_text().unwrap().text,
            core_terms.rendered
        );

        let mcp_syms = run_check_for(&params, check_symbols_to_string)
            .await
            .unwrap();
        let core_syms = check_symbols_to_string(&req, core_fmt).unwrap();
        assert_eq!(
            mcp_syms.content[0].as_text().unwrap().text,
            core_syms.rendered
        );
    }
}

async fn run_check_for(
    params: &CheckParams,
    check: fn(&CheckRequest, OutputFormat) -> Result<driftcheck_core::CheckOutput, String>,
) -> Result<rmcp::model::CallToolResult, rmcp::ErrorData> {
    let (req, fmt) = params.clone().into_request();
    run_check(std::future::pending(), req, check, fmt).await
}
