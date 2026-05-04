//! TLPI §10.6 — Process CPU times: `times(2)`.
//!
//! `times(2)` returns the CPU time consumed by this process and its children,
//! expressed in clock ticks.  There are four independent counters:
//! - `tms_utime`: user-mode CPU time for this process.
//! - `tms_stime`: kernel-mode (system call) CPU time for this process.
//! - `tms_cutime`: user-mode CPU time for all waited-for children.
//! - `tms_cstime`: kernel-mode CPU time for all waited-for children.
//!
//! Divide by `CLK_TCK` (typically 100 on Linux) to get seconds.
//! This is different from wall-clock time — on a multi-core system user-mode
//! CPU time can exceed wall-clock time (parallel threads each accumulate time).
//!
//! Key syscall: `times(2)`. Key constant: `_SC_CLK_TCK` via `sysconf(3)`.

fn cpu_burn(n: u64) {
    let mut x = 0u64;
    for i in 0..n {
        x = x.wrapping_add(i.wrapping_mul(i));
    }
    if x == 0 {
        println!("(coincidence)");
    }
}

fn read_times() -> libc::tms {
    // SAFETY: tms is a POD type; times() fills it.
    // times(2) also returns a "clock tick" count since arbitrary epoch as its
    // return value, but we use the struct fields for user/system split.
    let mut buf: libc::tms = unsafe { std::mem::zeroed() };
    unsafe { libc::times(&raw mut buf) };
    buf
}

fn main() {
    // CLK_TCK is the number of clock ticks per second used by times(2).
    // Dividing tick counts by this value gives seconds.
    // SAFETY: _SC_CLK_TCK is always valid.
    #[allow(clippy::cast_precision_loss)] // sysconf returns long; precision irrelevant for display
    let clk_tck = unsafe { libc::sysconf(libc::_SC_CLK_TCK) } as f64;

    let before = read_times();
    cpu_burn(50_000_000);
    let after = read_times();

    #[allow(clippy::cast_precision_loss)] // clock ticks are small; precision loss irrelevant
    let utime = (after.tms_utime - before.tms_utime) as f64 / clk_tck;
    #[allow(clippy::cast_precision_loss)]
    let stime = (after.tms_stime - before.tms_stime) as f64 / clk_tck;

    println!("CPU time after burn:");
    println!("  User:   {utime:.3}s");
    println!("  System: {stime:.3}s");
    println!("  Total:  {:.3}s", utime + stime);
}
