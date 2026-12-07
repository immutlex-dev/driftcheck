// SPDX-License-Identifier: AGPL-3.0-only
pub fn wait() {
    let operation: fn(std::time::Duration) = std::thread::sleep;
    operation(std::time::Duration::ZERO);
}
