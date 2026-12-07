// SPDX-License-Identifier: AGPL-3.0-only
pub fn wait(receiver: std::sync::mpsc::Receiver<()>) {
    loop {
        if receiver.try_recv().is_ok() {
            break;
        }
    }
}
