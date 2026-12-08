use driftcheck_core::{
    Cancel, CheckRequest, OutputFormat, check_all_to_string, check_cli_help_to_string,
    check_paths_to_string, check_symbols_to_string, check_terms_to_string,
};
use tempfile::TempDir;

fn setup_fixture_repo() -> TempDir {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(
        root.join("src/lib.rs"),
        "pub fn live_handler() {}\npub struct ActiveClient;\n",
    )
    .unwrap();
    std::fs::write(
        root.join("README.md"),
        "\
# Demo
See [missing](docs/missing.md) and `src/deleted.rs`.
Call `live_handler()` or `deleted_helper()` on `ActiveClient`.
Legacy host: legacy_host.
Flag `--nonexistent-flag` is documented here.
",
    )
    .unwrap();
    std::fs::write(
        root.join(".driftcheck.toml"),
        "banned_terms = [\"legacy_host\"]\n",
    )
    .unwrap();
    dir
}

#[test]
fn detects_broken_paths_terms_and_orphaned_symbols() {
    let dir = setup_fixture_repo();
    let req = CheckRequest {
        repo: dir.path().to_path_buf(),
        ..Default::default()
    };

    let paths = check_paths_to_string(&req, OutputFormat::Json).unwrap();
    assert_eq!(paths.finding_count, 2);
    assert!(paths.rendered.contains("docs/missing.md"));
    assert!(paths.rendered.contains("src/deleted.rs"));

    let terms = check_terms_to_string(&req, OutputFormat::Json).unwrap();
    assert_eq!(terms.finding_count, 1);
    assert!(terms.rendered.contains("legacy_host"));

    let symbols = check_symbols_to_string(&req, OutputFormat::Json).unwrap();
    assert_eq!(symbols.finding_count, 1);
    assert!(symbols.rendered.contains("deleted_helper()"));
    assert!(!symbols.rendered.contains("live_handler"));

    let all = check_all_to_string(&req, OutputFormat::Text).unwrap();
    assert_eq!(all.finding_count, 4);
}

#[test]
fn clean_repo_returns_empty_text_and_csv() {
    let dir = TempDir::new().unwrap();
    std::fs::create_dir_all(dir.path().join("src")).unwrap();
    std::fs::write(dir.path().join("src/main.rs"), "fn main() {}\n").unwrap();
    std::fs::write(dir.path().join("README.md"), "See `src/main.rs`.\n").unwrap();

    let req = CheckRequest {
        repo: dir.path().to_path_buf(),
        ..Default::default()
    };

    let text = check_all_to_string(&req, OutputFormat::Text).unwrap();
    assert_eq!(text.finding_count, 0);
    assert!(text.rendered.is_empty());

    let csv = check_all_to_string(&req, OutputFormat::Csv).unwrap();
    assert_eq!(csv.finding_count, 0);
    assert!(csv.rendered.is_empty());
}

#[test]
fn cli_help_detects_missing_documented_flag() {
    let dir = setup_fixture_repo();
    #[cfg(unix)]
    let bin = {
        use std::os::unix::fs::PermissionsExt;
        let p = dir.path().join("fake_cli.sh");
        std::fs::write(&p, "#!/bin/sh\necho 'Usage: fake [--real-flag]'\n").unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p
    };
    #[cfg(windows)]
    let bin = {
        let p = dir.path().join("fake_cli.cmd");
        std::fs::write(&p, "@echo off\r\necho Usage: fake [--real-flag]\r\n").unwrap();
        p
    };

    let req = CheckRequest {
        repo: dir.path().to_path_buf(),
        cli_bin: Some(bin.display().to_string()),
        ..Default::default()
    };
    let out = check_cli_help_to_string(&req, OutputFormat::Json).unwrap();
    assert_eq!(out.finding_count, 1);
    assert!(out.rendered.contains("--nonexistent-flag"));
}

#[test]
fn paths_skips_bare_backticks_site_routes_mime_and_repo_slugs() {
    let dir = TempDir::new().unwrap();
    std::fs::write(
        dir.path().join("README.md"),
        "\
Mention `SKILL.md`, `application/wasm`, `google/elephant-goldfish-model`, and [route](/skills/egm-draft).
Real broken link: [missing](missing.md) and `docs/missing.md`.
",
    )
    .unwrap();

    let req = CheckRequest {
        repo: dir.path().to_path_buf(),
        ..Default::default()
    };
    let out = check_paths_to_string(&req, OutputFormat::Json).unwrap();
    assert_eq!(out.finding_count, 2);
    assert!(out.rendered.contains("missing.md"));
    assert!(out.rendered.contains("docs/missing.md"));
    assert!(!out.rendered.contains("SKILL.md"));
    assert!(!out.rendered.contains("application/wasm"));
    assert!(!out.rendered.contains("google/elephant-goldfish-model"));
    assert!(!out.rendered.contains("/skills/egm-draft"));
}

#[test]
fn symbols_indexes_all_supported_source_extensions() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("src")).unwrap();

    let files = [
        ("src/mod.rs", "pub fn rust_sym() {}"),
        ("src/app.py", "def py_sym(): pass"),
        ("src/a.ts", "export function ts_sym() {}"),
        ("src/b.tsx", "export const tsx_sym = () => null;"),
        ("src/c.js", "function js_sym() {}"),
        ("src/d.jsx", "const jsx_sym = () => null;"),
        ("src/e.go", "func go_sym() {}"),
        ("src/f.toml", "toml_sym = true"),
        ("src/g.json", "{\"json_sym\": 1}"),
        ("src/h.yaml", "yaml_sym: 1"),
        ("src/i.yml", "yml_sym: 1"),
        ("src/j.sql", "CREATE TABLE sql_sym (id INT);"),
    ];
    for (rel, body) in files {
        std::fs::write(root.join(rel), body).unwrap();
    }

    std::fs::write(
        root.join("README.md"),
        "\
Live: `rust_sym`, `py_sym`, `ts_sym`, `tsx_sym`, `js_sym`, `jsx_sym`,
`go_sym`, `toml_sym`, `json_sym`, `yaml_sym`, `yml_sym`, `sql_sym`.
Missing: `ghost_sym`.
",
    )
    .unwrap();

    let req = CheckRequest {
        repo: root.to_path_buf(),
        ..Default::default()
    };
    let out = check_symbols_to_string(&req, OutputFormat::Json).unwrap();
    assert_eq!(out.finding_count, 1);
    assert!(out.rendered.contains("ghost_sym"));
}

#[test]
fn paths_checks_windows_backslash_references() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("scripts")).unwrap();
    std::fs::write(root.join("scripts/live.js"), "console.log('ok');\n").unwrap();
    std::fs::write(
        root.join("README.md"),
        "Live: `scripts\\live.js`.\nMissing: `scripts\\missing.js` and `.\\scripts\\missing2.js`.\n",
    )
    .unwrap();

    let req = CheckRequest {
        repo: root.to_path_buf(),
        ..Default::default()
    };
    let out = check_paths_to_string(&req, OutputFormat::Json).unwrap();
    assert_eq!(out.finding_count, 2);
    assert!(!out.rendered.contains("live.js"));
    assert!(out.rendered.contains("missing.js"));
    assert!(out.rendered.contains("missing2.js"));
}

#[test]
fn coverage_reports_scanned_docs_missing_roots_and_skipped_checks() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    std::fs::write(root.join("README.md"), "# Clean\n").unwrap();
    std::fs::write(
        root.join(".driftcheck.toml"),
        "docs = [\"README.md\", \"docs/missing-dir\"]\n",
    )
    .unwrap();

    let req = CheckRequest {
        repo: root.to_path_buf(),
        ..Default::default()
    };
    let out = check_all_to_string(&req, OutputFormat::Text).unwrap();
    assert_eq!(out.finding_count, 0);
    assert!(out.rendered.is_empty());
    assert_eq!(out.coverage.docs_scanned, 1);
    assert!(
        out.coverage
            .missing_doc_roots
            .iter()
            .any(|r| r.contains("docs/missing-dir"))
    );
    assert!(
        out.coverage
            .skipped_checks
            .iter()
            .any(|s| s.contains("symbols"))
    );
    assert!(
        out.coverage
            .skipped_checks
            .iter()
            .any(|s| s.contains("cli_help"))
    );
    assert!(!out.coverage.warnings.is_empty());
}

fn write_cli(root: &std::path::Path, unix_body: &str, windows_body: &str) -> std::path::PathBuf {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = windows_body;
        let p = root.join("fake_cli.sh");
        std::fs::write(&p, format!("#!/bin/sh\n{unix_body}\n")).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p
    }
    #[cfg(windows)]
    {
        let _ = unix_body;
        let p = root.join("fake_cli.cmd");
        std::fs::write(&p, format!("@echo off\r\n{windows_body}\r\n")).unwrap();
        p
    }
}

#[test]
fn cli_help_child_sees_closed_stdin() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    std::fs::write(root.join("README.md"), "# Demo\n`--ok`\n").unwrap();
    // Reads stdin to EOF before printing help; it would hang if stdin stayed open.
    let bin = write_cli(
        root,
        "cat > /dev/null\necho '--ok'",
        "more > nul\r\necho --ok",
    );
    let req = CheckRequest {
        repo: root.to_path_buf(),
        cli_bin: Some(bin.display().to_string()),
        ..Default::default()
    };
    let out = check_cli_help_to_string(&req, OutputFormat::Json).unwrap();
    assert_eq!(out.finding_count, 0, "{}", out.rendered);
}

#[test]
fn cli_help_cancel_before_run_stops_without_spawning() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    std::fs::write(root.join("README.md"), "# Demo\n`--help`\n").unwrap();
    let bin = write_cli(root, "sleep 30", "ping -n 31 127.0.0.1 > nul");
    let cancel = Cancel::new();
    cancel.cancel();
    let req = CheckRequest {
        repo: root.to_path_buf(),
        cli_bin: Some(bin.display().to_string()),
        cancel: Some(cancel),
        ..Default::default()
    };
    let err = check_cli_help_to_string(&req, OutputFormat::Json).unwrap_err();
    assert!(err.contains("cancelled"), "unexpected error: {err}");
}

#[test]
fn cli_help_cancel_kills_a_running_child() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    std::fs::write(root.join("README.md"), "# Demo\n`--help`\n").unwrap();
    let bin = write_cli(root, "sleep 30", "ping -n 31 127.0.0.1 > nul");
    let cancel = Cancel::new();
    let req = CheckRequest {
        repo: root.to_path_buf(),
        cli_bin: Some(bin.display().to_string()),
        cancel: Some(cancel.clone()),
        ..Default::default()
    };
    let canceller = std::thread::spawn(move || cancel.cancel());
    let err = check_cli_help_to_string(&req, OutputFormat::Json).unwrap_err();
    canceller.join().unwrap();
    assert!(err.contains("cancelled"), "unexpected error: {err}");
}
