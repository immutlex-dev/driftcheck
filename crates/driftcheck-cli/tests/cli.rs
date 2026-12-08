use std::{fs, process::Command};

#[test]
fn binary_reports_version_and_retains_the_existing_commands() {
    let output = Command::new(env!("CARGO_BIN_EXE_driftcheck"))
        .arg("--help")
        .output()
        .unwrap();
    assert!(output.status.success());
    let help = String::from_utf8(output.stdout).unwrap();
    assert!(
        help.contains("Usage: driftcheck <COMMAND>")
            || help.contains("Usage: driftcheck.exe <COMMAND>")
    );
    for command in ["check", "paths", "terms", "cli-help", "symbols"] {
        assert!(help.contains(command));
    }
    let output = Command::new(env!("CARGO_BIN_EXE_driftcheck"))
        .arg("--version")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("driftcheck {}\n", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn cli_preserves_clean_and_finding_exits_across_formats() {
    let repo = tempfile::tempdir().unwrap();
    let document = repo.path().join("README.md");
    for format in ["text", "json", "csv"] {
        for (contents, expected_code) in
            [("# Example\n", 0), ("See [missing](docs/missing.md).\n", 1)]
        {
            fs::write(&document, contents).unwrap();
            let output = Command::new(env!("CARGO_BIN_EXE_driftcheck"))
                .args(["check", "--repo"])
                .arg(repo.path())
                .args(["--format", format, "--color", "never"])
                .output()
                .unwrap();
            assert_eq!(output.status.code(), Some(expected_code));
            assert!(output.stderr.is_empty());
            let stdout = String::from_utf8(output.stdout).unwrap();
            assert!(!stdout.contains('\x1b'));
            if expected_code == 1 {
                assert!(stdout.contains("docs/missing.md"));
                assert!(stdout.contains("broken_path"));
            } else if format == "json" {
                assert_eq!(stdout.trim(), "[]");
            } else {
                assert!(stdout.is_empty());
            }
        }
    }
}

#[test]
fn invalid_configuration_is_an_error_not_a_clean_result() {
    let repo = tempfile::tempdir().unwrap();
    fs::write(repo.path().join(".driftcheck.toml"), "docs = [").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_driftcheck"))
        .args(["check", "--repo"])
        .arg(repo.path())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .starts_with("error: invalid TOML")
    );
}
