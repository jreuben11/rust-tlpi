/// TLPI §10.1 — Calendar time: `time(2)`, `gmtime_r`, `localtime_r`, `mktime`.
use rustix::time::{ClockId, clock_gettime};

fn strftime_buf(fmt: &str, tm: &libc::tm) -> String {
    let mut buf = vec![0u8; 256];
    let fmt_c = std::ffi::CString::new(fmt).unwrap_or_default();
    // SAFETY: buf is large enough; fmt_c and tm are valid.
    let n = unsafe {
        libc::strftime(
            buf.as_mut_ptr().cast(),
            buf.len(),
            fmt_c.as_ptr(),
            &raw const *tm,
        )
    };
    String::from_utf8_lossy(&buf[..n]).into_owned()
}

fn main() {
    let ts = clock_gettime(ClockId::Realtime);
    let t: libc::time_t = ts.tv_sec;

    // SAFETY: t is a valid Unix timestamp; we use the reentrant _r variant.
    let gmt = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        libc::gmtime_r(&raw const t, &raw mut tm);
        tm
    };
    let local = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&raw const t, &raw mut tm);
        tm
    };

    println!("Seconds since epoch: {t}");
    println!("UTC:   {}", strftime_buf("%Y-%m-%d %H:%M:%S", &gmt));
    println!("Local: {}", strftime_buf("%Y-%m-%d %H:%M:%S %Z", &local));

    // SAFETY: local is a valid tm structure.
    let roundtrip = unsafe {
        let mut tm = local;
        libc::mktime(&raw mut tm)
    };
    println!(
        "mktime(localtime) = {roundtrip} (original = {t}, delta = {})",
        roundtrip - t
    );
}
