// SPDX-License-Identifier: AGPL-3.0-only
unsafe extern "C" {
    fn poll(fds: *mut std::ffi::c_void, nfds: usize, timeout: i32) -> i32;
}

pub fn wait() {
    // This fixture is compiled to metadata, never linked or executed.
    unsafe {
        poll(std::ptr::null_mut(), 0, 10);
    }
}
