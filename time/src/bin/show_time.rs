/// TLPI §10.2 — `strftime(3)` formatted time output.
///
/// Usage: `show_time` [format]   (default: `%Y-%m-%d %H:%M:%S %Z`)
use anyhow::Result;
use rustix::time::{ClockId, clock_gettime};

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let fmt = args.get(1).map_or("%Y-%m-%d %H:%M:%S %Z", String::as_str);
    let fmt_c = std::ffi::CString::new(fmt).map_err(|e| anyhow::anyhow!("bad format: {e}"))?;

    let ts = clock_gettime(ClockId::Realtime);
    let t: libc::time_t = ts.tv_sec;

    // SAFETY: t is valid; localtime_r writes to tm exclusively.
    let tm = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        anyhow::ensure!(
            !libc::localtime_r(&raw const t, &raw mut tm).is_null(),
            "localtime_r failed"
        );
        tm
    };

    let mut buf = vec![0u8; 512];
    // SAFETY: buf.len() > 0; fmt_c and tm are valid.
    let n = unsafe {
        libc::strftime(
            buf.as_mut_ptr().cast(),
            buf.len(),
            fmt_c.as_ptr(),
            &raw const tm,
        )
    };
    let s = String::from_utf8_lossy(&buf[..n]);
    println!("{s}");

    Ok(())
}
