//! TLPI §21.1 — Reentrancy hazard in signal handlers (`nonreentrant`).
//!
//! Demonstrates that modifying global state from both a signal handler and the
//! main thread without synchronisation is unsafe.  Raw pointer operations are used
//! to avoid Rust 2024 `static_mut_refs` errors while preserving the hazard demo.
//!
//! In production Rust code, use `Mutex<[u8; 64]>` to eliminate the race.
//!
//! Usage: `nonreentrant`
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::Result;
use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, raise, sigaction};

static HANDLER_CALLED: AtomicBool = AtomicBool::new(false);

// Non-reentrant shared buffer — no synchronisation, intentional hazard demo.
static mut SHARED_BUF: [u8; 64] = [b'M'; 64];

extern "C" fn sigusr1_handler(_sig: i32) {
    HANDLER_CALLED.store(true, Ordering::Relaxed);
    // SAFETY: write_bytes avoids a &mut reference (Rust 2024 static_mut_refs).
    // This is the intentional reentrancy hazard being demonstrated.
    unsafe {
        std::ptr::write_bytes(std::ptr::addr_of_mut!(SHARED_BUF).cast::<u8>(), b'H', 64);
    }
}

fn run() -> Result<()> {
    let sa = SigAction::new(
        SigHandler::Handler(sigusr1_handler),
        SaFlags::SA_RESTART,
        SigSet::empty(),
    );
    // SAFETY: handler uses only async-signal-safe ops (atomic store, ptr::write_bytes).
    unsafe { sigaction(Signal::SIGUSR1, &sa) }.map_err(|e| anyhow::anyhow!("sigaction: {e}"))?;

    // Fill with 'M'; handler may fire and overwrite with 'H' concurrently.
    // SAFETY: write_bytes avoids a &mut reference per Rust 2024 rules.
    unsafe {
        std::ptr::write_bytes(std::ptr::addr_of_mut!(SHARED_BUF).cast::<u8>(), b'M', 64);
    }

    raise(Signal::SIGUSR1).map_err(|e| anyhow::anyhow!("raise: {e}"))?;

    // SAFETY: no concurrent writes once raise() returns.
    let content: [u8; 64] = unsafe { std::ptr::read(std::ptr::addr_of!(SHARED_BUF)) };
    let all_h = content.iter().all(|&b| b == b'H');
    let mixed = content.contains(&b'M') && content.contains(&b'H');

    println!("handler_called={}", HANDLER_CALLED.load(Ordering::Relaxed));
    println!(
        "buffer={}",
        if all_h {
            "all 'H' (handler won)"
        } else if mixed {
            "mixed (reentrancy hazard!)"
        } else {
            "all 'M' (main won)"
        }
    );
    println!("Use Mutex<[u8;64]> in production to eliminate this race.");
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
