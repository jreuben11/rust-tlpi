//! TLPI §21.3 — Alternate signal stack (`t_sigaltstack`).
//!
//! Allocates an alternate stack, installs it with `sigaltstack(2)`, then installs
//! a `SIGUSR1` handler with `SA_ONSTACK`.  The handler prints the stack pointer
//! to confirm it is running on the alternate stack.
//!
//! Neither nix nor rustix provide a clean `sigaltstack` wrapper; libc is the escape hatch.
//!
//! Usage: `t_sigaltstack`
use anyhow::Result;
use nix::sys::signal::{SaFlags, SigAction, SigHandler, SigSet, Signal, raise, sigaction};

static mut ALT_STACK_BASE: usize = 0;

extern "C" fn sigusr1_handler(_sig: i32) {
    let sp: usize;
    // SAFETY: reading the stack pointer for demonstration; volatile prevents optimisation.
    unsafe {
        std::arch::asm!("mov {}, rsp", out(reg) sp, options(nomem, nostack));
    }
    // SAFETY: ALT_STACK_BASE is written once before the handler can fire.
    let base = unsafe { ALT_STACK_BASE };
    let on_alt = sp.abs_diff(base) < 65_536;
    let msg = if on_alt {
        b"Handler is running on the alternate stack\n" as &[u8]
    } else {
        b"Handler NOT on alternate stack (unexpected)\n" as &[u8]
    };
    // SAFETY: write to stdout is async-signal-safe.
    unsafe { libc::write(1, msg.as_ptr().cast(), msg.len()) };
}

fn run() -> Result<()> {
    const SIGSTKSZ: usize = 65_536;
    let mut alt_mem = vec![0u8; SIGSTKSZ];

    // SAFETY: ALT_STACK_BASE written before any signal handler can fire.
    unsafe { ALT_STACK_BASE = alt_mem.as_ptr() as usize };

    // sigaltstack(2): neither nix nor rustix expose a clean wrapper; libc is the escape hatch.
    let stack = libc::stack_t {
        ss_sp: alt_mem.as_mut_ptr().cast(),
        ss_flags: 0,
        ss_size: SIGSTKSZ,
    };
    // SAFETY: stack points to valid memory of the given size; flags=0 means activate.
    let ret = unsafe { libc::sigaltstack(&raw const stack, std::ptr::null_mut()) };
    if ret != 0 {
        return Err(anyhow::anyhow!(
            "sigaltstack: {}",
            std::io::Error::last_os_error()
        ));
    }

    let sa = SigAction::new(
        SigHandler::Handler(sigusr1_handler),
        SaFlags::SA_ONSTACK | SaFlags::SA_RESTART,
        SigSet::empty(),
    );
    // SAFETY: handler uses only async-signal-safe operations.
    unsafe { sigaction(Signal::SIGUSR1, &sa) }.map_err(|e| anyhow::anyhow!("sigaction: {e}"))?;

    println!("Raising SIGUSR1 with SA_ONSTACK...");
    raise(Signal::SIGUSR1).map_err(|e| anyhow::anyhow!("raise: {e}"))?;
    println!("Handler returned; back on normal stack.");

    drop(alt_mem);
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
