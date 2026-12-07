// SPDX-License-Identifier: AGPL-3.0-only
pub fn complete() {
    let started = std::time::Instant::now();
    let (sender, receiver) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || sender.send(()).unwrap());
    receiver.recv().unwrap();
    worker.join().unwrap();
    println!("elapsed: {:?}", started.elapsed());
}
