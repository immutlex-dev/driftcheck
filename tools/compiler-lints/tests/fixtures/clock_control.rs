// SPDX-License-Identifier: AGPL-3.0-only
pub fn complete(started: std::time::Instant) {
    if started.elapsed() > std::time::Duration::from_secs(1) {
        return;
    }
    println!("working");
}
