// SPDX-License-Identifier: AGPL-3.0-only
pub fn inspect(paths: &[std::path::PathBuf]) -> Vec<bool> {
    let mut present = Vec::new();
    for path in paths {
        present.push(path.exists());
    }
    present
}
