// SPDX-License-Identifier: AGPL-3.0-only
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::Read,
    path::Path,
    process::Command,
};

use flate2::read::GzDecoder;

mod support;
use support::{assert_analyzed, diagnostics, root, target};

fn contents(path: &Path, prefix: &str) -> BTreeMap<String, Vec<u8>> {
    let mut archive = tar::Archive::new(GzDecoder::new(File::open(path).unwrap()));
    archive
        .entries()
        .unwrap()
        .map(|entry| {
            let mut entry = entry.unwrap();
            let path = entry
                .path()
                .unwrap()
                .strip_prefix(prefix)
                .unwrap()
                .to_str()
                .unwrap()
                .to_owned();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            (path, bytes)
        })
        .collect()
}

#[test]
fn product_archives_are_verified_by_hir_and_exclude_compiler_tooling() {
    let coverage = tempfile::tempdir_in(target()).unwrap();
    let output = Command::new(env!("CARGO"))
        .current_dir(root())
        .args([
            "package",
            "--workspace",
            "--exclude",
            "driftcheck-compiler-tests",
            "--locked",
            "--allow-dirty",
        ])
        .env("CARGO_TARGET_DIR", target())
        .env("DRIFTCHECK_LINT_COVERAGE_DIR", coverage.path())
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", diagnostics(&output));
    let workspace: toml::Value =
        toml::from_str(&fs::read_to_string(root().join("Cargo.toml")).unwrap()).unwrap();
    let workspace_lock: toml::Value =
        toml::from_str(&fs::read_to_string(root().join("Cargo.lock")).unwrap()).unwrap();
    let version = workspace["workspace"]["package"]["version"]
        .as_str()
        .unwrap();
    for name in ["driftcheck-core", "driftcheck", "driftcheck-mcp"] {
        let prefix = format!("{name}-{version}");
        let directory = target().join("package").join(&prefix);
        let files = contents(
            &target().join("package").join(format!("{prefix}.crate")),
            &prefix,
        );
        for path in files.keys() {
            assert!(
                path.starts_with("src/")
                    || path.starts_with("tests/")
                    || [
                        ".cargo_vcs_info.json",
                        "Cargo.toml",
                        "Cargo.toml.orig",
                        "Cargo.lock",
                        "README.md",
                        "LICENSE-MIT",
                        "LICENSE-APACHE",
                    ]
                    .contains(&path.as_str()),
                "{name} contains unexpected archive member {path}"
            );
        }
        for license in ["LICENSE-MIT", "LICENSE-APACHE"] {
            assert_eq!(files[license], fs::read(root().join(license)).unwrap());
        }
        let manifest: toml::Value =
            toml::from_str(std::str::from_utf8(&files["Cargo.toml"]).unwrap()).unwrap();
        assert_eq!(
            manifest["package"]["license"].as_str(),
            Some("MIT OR Apache-2.0")
        );
        for table in ["dependencies", "dev-dependencies", "build-dependencies"] {
            if let Some(dependencies) = manifest.get(table).and_then(toml::Value::as_table) {
                for (dependency, specification) in dependencies {
                    let resolved = workspace_lock["package"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|package| package["name"].as_str() == Some(dependency.as_str()))
                        .unwrap()["version"]
                        .as_str()
                        .unwrap();
                    let lower_bound = format!(">={}", resolved.split('+').next().unwrap());
                    assert_eq!(
                        specification["version"].as_str(),
                        Some(lower_bound.as_str()),
                        "{name}: {dependency} lost its unbounded lower-bound requirement"
                    );
                    assert!(
                        specification.get("path").is_none(),
                        "{name}: {dependency} has no registry resolution"
                    );
                    assert_ne!(dependency, "driftcheck-compiler-tests");
                }
            }
        }
        assert!(files.contains_key("Cargo.lock"), "{name} has no lockfile");
        let lock: toml::Value =
            toml::from_str(std::str::from_utf8(&files["Cargo.lock"]).unwrap()).unwrap();
        for package in lock["package"].as_array().unwrap() {
            assert_ne!(
                package["name"].as_str().unwrap(),
                "driftcheck-compiler-tests",
                "{name} includes compiler tooling in its dependency resolution"
            );
        }
        for entry in ["src/lib.rs", "src/main.rs"] {
            if files.contains_key(entry) {
                assert_analyzed(coverage.path(), &directory.join(entry));
            }
        }
        eprintln!(
            "{name}: {} archive files, dual licenses and HIR coverage verified",
            files.len()
        );
    }
}

#[test]
fn cargo_install_registers_the_driftcheck_binary() {
    let installation = tempfile::tempdir_in(target()).unwrap();
    let output = Command::new(env!("CARGO"))
        .current_dir(root())
        .args(["install", "--locked", "--offline", "--debug", "--path"])
        .arg(root().join("crates/driftcheck-cli"))
        .arg("--root")
        .arg(installation.path())
        .env("CARGO_TARGET_DIR", target())
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", diagnostics(&output));
    let output = Command::new(
        installation
            .path()
            .join("bin")
            .join(format!("driftcheck{}", std::env::consts::EXE_SUFFIX)),
    )
    .arg("--help")
    .output()
    .unwrap();
    assert!(output.status.success(), "{}", diagnostics(&output));
    assert!(
        String::from_utf8(output.stdout)
            .unwrap()
            .contains("Usage: driftcheck <COMMAND>")
    );
}
