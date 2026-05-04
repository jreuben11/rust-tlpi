//! TLPI §29.1 — Create a POSIX thread and join with it.
//!
//! Demonstrates the basic thread lifecycle: `thread::spawn` creates a new
//! thread of execution that receives a string, prints it, and returns the
//! string length as its result. The main thread prints its own message,
//! then joins the spawned thread to collect the return value.
//!
//! Key functions: `thread::spawn`, `JoinHandle::join`.
//!
//! Usage: `simple_thread`
fn main() {
    let handle = std::thread::spawn(|| {
        let s = "Hello world\n";
        print!("{s}");
        s.len()
    });
    println!("Message from main()");
    let res = handle.join().expect("thread panicked");
    println!("Thread returned {res}");
}
