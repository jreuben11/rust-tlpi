//! TLPI §10.6 — Process CPU times: `times(2)`.
//!
//! Reads user and system CPU time accumulated by this process.
//! Runs a small CPU burn then measures the difference.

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
    let mut buf: libc::tms = unsafe { std::mem::zeroed() };
    unsafe { libc::times(&raw mut buf) };
    buf
}

fn main() {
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
