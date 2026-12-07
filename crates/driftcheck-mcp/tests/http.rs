use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode},
    response::Response,
};
use driftcheck_mcp::build_http_router;
use rmcp::model::{
    CallToolRequest, CallToolRequestParams, CallToolResult, ClientCapabilities, ClientRequest,
    DiscoverRequest, DiscoverRequestParams, DiscoverResult, GetMeta, Implementation, JsonObject,
    JsonRpcRequest, ListToolsRequest, ListToolsResult, ProtocolVersion, RequestId,
    RequestMetaObject,
};
use serde_json::Value;
use tower::ServiceExt;

fn client_context(revision: ProtocolVersion) -> RequestMetaObject {
    RequestMetaObject::with_client_context(
        revision,
        Implementation::new("driftcheck-test", env!("CARGO_PKG_VERSION")),
        ClientCapabilities::default(),
    )
}

fn request(mut rpc: ClientRequest, meta: RequestMetaObject) -> Request<Body> {
    let revision = meta.protocol_version().unwrap();
    let mut request = Request::post("/mcp")
        .header("Host", "127.0.0.1")
        .header("Content-Type", "application/json")
        .header("Accept", "application/json, text/event-stream")
        .header("MCP-Protocol-Version", revision.as_str())
        .header("Mcp-Method", rpc.method());
    if let ClientRequest::CallToolRequest(call) = &rpc {
        request = request.header("Mcp-Name", call.params.name.as_ref());
    }
    *rpc.get_meta_mut() = meta;
    request
        .body(Body::from(
            serde_json::to_vec(&JsonRpcRequest::new(RequestId::Number(1), rpc)).unwrap(),
        ))
        .unwrap()
}

async fn json(response: Response) -> Value {
    assert_eq!(response.headers()["content-type"], "application/json");
    let body = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
    serde_json::from_slice(&body).unwrap()
}

#[tokio::test]
async fn health_discovery_and_tool_listing_need_no_session() {
    let router = build_http_router();
    let health = router
        .clone()
        .oneshot(Request::get("/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(health.status(), StatusCode::OK);
    assert_eq!(to_bytes(health.into_body(), 16).await.unwrap(), "ok");

    let discovery = router
        .clone()
        .oneshot(request(
            ClientRequest::DiscoverRequest(DiscoverRequest::new(DiscoverRequestParams {})),
            client_context(ProtocolVersion::V_2026_07_28),
        ))
        .await
        .unwrap();
    assert_eq!(discovery.status(), StatusCode::OK);
    assert!(!discovery.headers().contains_key("Mcp-Session-Id"));
    let discovery: DiscoverResult =
        serde_json::from_value(json(discovery).await["result"].clone()).unwrap();
    assert_eq!(
        discovery.supported_versions,
        [ProtocolVersion::V_2026_07_28]
    );
    assert!(discovery.capabilities.tools.is_some());

    let listing = router
        .oneshot(request(
            ClientRequest::ListToolsRequest(ListToolsRequest::default()),
            client_context(ProtocolVersion::V_2026_07_28),
        ))
        .await
        .unwrap();
    assert_eq!(listing.status(), StatusCode::OK);
    assert!(!listing.headers().contains_key("Mcp-Session-Id"));
    let listing: ListToolsResult =
        serde_json::from_value(json(listing).await["result"].clone()).unwrap();
    let mut names: Vec<_> = listing.tools.into_iter().map(|tool| tool.name).collect();
    names.sort();
    assert_eq!(names, ["check", "cli_help", "paths", "symbols", "terms"]);
}

#[tokio::test]
async fn stateless_http_tool_call_returns_real_findings() {
    let repo = tempfile::tempdir().unwrap();
    std::fs::write(
        repo.path().join("README.md"),
        "See [missing](docs/missing.md).\n",
    )
    .unwrap();
    let arguments = JsonObject::from_iter([
        (
            "repo".to_owned(),
            Value::String(repo.path().display().to_string()),
        ),
        ("format".to_owned(), Value::String("json".to_owned())),
    ]);
    let response = build_http_router()
        .oneshot(request(
            ClientRequest::CallToolRequest(CallToolRequest::new(
                CallToolRequestParams::new("paths").with_arguments(arguments),
            )),
            client_context(ProtocolVersion::V_2026_07_28),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert!(!response.headers().contains_key("Mcp-Session-Id"));
    let result: CallToolResult =
        serde_json::from_value(json(response).await["result"].clone()).unwrap();
    assert_eq!(result.is_error, Some(false));
    let findings: Vec<driftcheck_core::Finding> =
        serde_json::from_str(&result.content[0].as_text().unwrap().text).unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].subject, "docs/missing.md");
    assert_eq!(findings[0].line, 1);
}

#[tokio::test]
async fn http_requires_external_protocol_header_and_client_capabilities() {
    let router = build_http_router();
    let mut missing_header = request(
        ClientRequest::ListToolsRequest(ListToolsRequest::default()),
        client_context(ProtocolVersion::V_2026_07_28),
    );
    missing_header.headers_mut().remove("MCP-Protocol-Version");
    let response = router.clone().oneshot(missing_header).await.unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);

    let mut incomplete = RequestMetaObject::new();
    incomplete.set_protocol_version(ProtocolVersion::V_2026_07_28);
    let response = router
        .oneshot(request(
            ClientRequest::ListToolsRequest(ListToolsRequest::default()),
            incomplete,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn http_rejects_an_unsupported_external_revision() {
    let response = build_http_router()
        .oneshot(request(
            ClientRequest::DiscoverRequest(DiscoverRequest::new(DiscoverRequestParams {})),
            client_context(ProtocolVersion::V_2025_11_25),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert_eq!(json(response).await["error"]["code"], -32022);
}
