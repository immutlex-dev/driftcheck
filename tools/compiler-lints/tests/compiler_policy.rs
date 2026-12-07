// SPDX-License-Identifier: AGPL-3.0-only
use std::{fs, path::Path, process::Command};

mod support;
use support::{assert_analyzed, diagnostics, root, target};

fn fixture(name: &str, rule: Option<&str>, arguments: &[&str]) {
    let output_dir = tempfile::tempdir_in(target()).unwrap();
    let coverage = output_dir.path().join("coverage");
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(format!("{name}.rs"));
    let metadata = output_dir.path().join(format!("{name}.rmeta"));
    let wrapper = root()
        .join("tools/compiler-lints/bin")
        .join(format!("driftcheck-rustc{}", std::env::consts::EXE_SUFFIX));
    let output = Command::new(wrapper)
        .current_dir(root())
        .args([
            "--edition=2024",
            "--crate-type=lib",
            "--emit=metadata",
            "-Dwarnings",
            "--crate-name",
            name,
        ])
        .args(arguments)
        .arg(&source)
        .arg("-o")
        .arg(&metadata)
        .env("DRIFTCHECK_LINT_COVERAGE_DIR", &coverage)
        .output()
        .unwrap();
    let diagnostics = diagnostics(&output);
    assert_analyzed(&coverage, &source);
    if let Some(rule) = rule {
        assert!(!output.status.success(), "{name} was accepted");
        assert!(
            diagnostics.contains(&format!("driftcheck::{rule}:")),
            "{name} failed for the wrong reason:\n{diagnostics}"
        );
        assert!(!metadata.exists(), "{name} emitted rejected metadata");
    } else {
        assert!(output.status.success(), "{name}:\n{diagnostics}");
        assert!(metadata.is_file(), "{name} did not emit metadata");
    }
}

#[test]
fn accepts_event_waits_and_elapsed_reporting() {
    fixture("event_wait", None, &[]);
}

#[test]
fn accepts_finite_snapshots() {
    fixture("snapshot", None, &[]);
}

#[test]
fn rejects_timed_function_pointers_even_with_lint_caps() {
    fixture("timed_wait", Some("timed_wait"), &["--cap-lints=allow"]);
}

#[test]
fn rejects_native_finite_waits() {
    fixture("native_wait", Some("native_timed_wait"), &[]);
}

#[test]
fn rejects_clock_driven_completion() {
    fixture("clock_control", Some("timing_control"), &[]);
}

#[test]
fn rejects_readiness_polling() {
    fixture("readiness_poll", Some("readiness_poll"), &[]);
}

#[test]
fn rejects_internal_contract_fields() {
    fixture("contract_field", Some("schema_generation"), &[]);
}

#[test]
fn rejects_internal_route_generations() {
    fixture("contract_route", Some("contract_generation"), &[]);
}

#[test]
fn rejects_compatibility_surfaces() {
    fixture("compatibility", Some("compatibility_surface"), &[]);
}

#[test]
fn normal_cargo_build_and_clippy_enforce_primary_packages() {
    // Cargo also extracts package-verification sources outside the checkout.
    let project = tempfile::tempdir_in(target()).unwrap();
    let coverage = project.path().join("coverage");
    let manifest = project.path().join("Cargo.toml");
    let source = project.path().join("src/lib.rs");
    fs::create_dir(project.path().join("src")).unwrap();
    fs::write(
        &manifest,
        "[package]\nname = \"policy-cargo-fixture\"\nversion = \"0.0.0\"\nedition = \"2024\"\n[workspace]\n",
    )
    .unwrap();
    for (name, accepted) in [("event_wait", true), ("timed_wait", false)] {
        fs::copy(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures")
                .join(format!("{name}.rs")),
            &source,
        )
        .unwrap();
        for operation in ["build", "clippy"] {
            let mut command = Command::new(env!("CARGO"));
            command
                .current_dir(if operation == "clippy" {
                    root().join("crates")
                } else {
                    root()
                })
                .args([operation, "--offline", "--manifest-path"])
                .arg(&manifest)
                .env("CARGO_TARGET_DIR", target())
                .env("DRIFTCHECK_LINT_COVERAGE_DIR", &coverage);
            if operation == "clippy" {
                command.args(["--", "-Dwarnings"]);
            }
            let output = command.output().unwrap();
            let diagnostics = diagnostics(&output);
            assert_eq!(
                output.status.success(),
                accepted,
                "cargo {operation} {name}:\n{diagnostics}"
            );
            if !accepted {
                assert!(
                    diagnostics.contains("driftcheck::timed_wait:"),
                    "cargo {operation} failed without the HIR diagnostic:\n{diagnostics}"
                );
            }
        }
        assert_analyzed(&coverage, &source);
    }
}
