/// TLPI §49.7 — `MAP_ANONYMOUS` shared between parent and child via `fork`.
use anyhow::{Context, Result};
use rustix::mm::{MapFlags, ProtFlags, mmap_anonymous, munmap};
use rustix::runtime::{Fork, kernel_fork};

fn run() -> Result<()> {
    let len = std::mem::size_of::<i32>();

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

    // SAFETY: single-threaded at this point; child runs only async-signal-safe code.
    match unsafe { kernel_fork().context("fork")? } {
        Fork::ParentOf(child_pid) => {
            // Wait for child.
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
            // Use _exit to avoid running Rust destructors in the child.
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
