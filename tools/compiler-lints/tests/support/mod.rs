// SPDX-License-Identifier: AGPL-3.0-only
use std::{
    fs,
    path::{Path, PathBuf},
    process::Output,
};

pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

pub fn target() -> PathBuf {
    let path = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root().join("target"));
    root().join(path)
}

pub fn diagnostics(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

pub fn assert_analyzed(directory: &Path, source: &Path) {
    let source = source.canonicalize().unwrap();
    let reports: Vec<_> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| fs::read_to_string(entry.unwrap().path()).unwrap())
        .collect();
    assert!(
        reports
            .iter()
            .any(|report| report.lines().any(|line| Path::new(line) == source)),
        "the real HIR driver did not record {}",
        source.display()
    );
}
