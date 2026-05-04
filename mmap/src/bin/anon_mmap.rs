//! TLPI §49.7 — anonymous shared memory with `MAP_ANONYMOUS | MAP_SHARED` across `fork(2)`.
//!
//! `MAP_ANONYMOUS` creates a mapping backed by zero pages (no file fd required).
//! Combined with `MAP_SHARED`, the mapping is shared between the parent and any
//! children created by `fork(2)` — the child inherits the same physical pages.
//! This is the simplest form of IPC shared memory: no `shm_open`, no `shmget`,
//! no file at all. Writes in one process are immediately visible in the other because
//! they share the same page-table entries backed by the same physical RAM.
//!
//! Usage: `anon_mmap`
use anyhow::{Context, Result};
use rustix::mm::{MapFlags, ProtFlags, mmap_anonymous, munmap};
use rustix::runtime::{Fork, kernel_fork};

fn run() -> Result<()> {
    let len = std::mem::size_of::<i32>();

    // `mmap_anonymous` is equivalent to mmap(NULL, len, prot, MAP_SHARED|MAP_ANONYMOUS, -1, 0).
    // Passing NULL as the address lets the kernel choose a suitable page-aligned address.
    // SAFETY: MAP_SHARED | MAP_ANONYMOUS; no fd; length is non-zero.
    let addr = unsafe {
        mmap_anonymous(
            std::ptr::null_mut(),
            len,
            ProtFlags::READ | ProtFlags::WRITE,
            MapFlags::SHARED,
        )
        .context("mmap_anonymous")?
    };

    let shared = addr.cast::<i32>();
    // SAFETY: addr is page-aligned and writable; no other thread is running.
    unsafe { shared.write(42) };

    println!("Parent wrote 42 to shared memory");

    // fork() duplicates the page-table entries pointing at the shared region; both
    // parent and child now map the same physical pages — writes are immediately visible.
    // SAFETY: single-threaded at this point; child runs only async-signal-safe code.
    match unsafe { kernel_fork().context("fork")? } {
        Fork::ParentOf(child_pid) => {
            // waitpid ensures the child's write is complete before the parent reads.
            rustix::process::waitpid(Some(child_pid), rustix::process::WaitOptions::empty())
                .context("waitpid")?;

            // SAFETY: child has exited; we are the sole accessor.
            let val = unsafe { shared.read() };
            println!("Parent reads: {val} (child wrote: {val})");
        }
        Fork::Child(_) => {
            // SAFETY: shared is a valid writable pointer.
            unsafe { shared.write(99) };
            println!("Child wrote 99 to shared memory");
            // _exit skips atexit/destructor calls; critical after fork to avoid double-flushing
            // stdio buffers or running the Rust allocator's cleanup code in both processes.
            // SAFETY: _exit is always safe to call.
            unsafe { libc::_exit(0) };
        }
    }

    // SAFETY: addr was returned by mmap with length `len`.
    unsafe { munmap(addr, len).context("munmap")? };

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
