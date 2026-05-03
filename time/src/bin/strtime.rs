/// TLPI §10.3 — `strptime(3)`: parse a formatted time string.
///
/// Usage: `strtime` time-string format
///   Example: `strtime "2024-03-15 14:30:00" "%Y-%m-%d %H:%M:%S"`
use anyhow::{Context, Result};

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() == 3, "Usage: {} time-string format", args[0]);

    let time_str = &args[1];
    let fmt = &args[2];

    let ts_c = std::ffi::CString::new(time_str.as_str()).context("time-string")?;
    let fmt_c = std::ffi::CString::new(fmt.as_str()).context("format")?;

    // SAFETY: CStrings are null-terminated; tm is zero-initialised.
    let (tm, remaining) = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        let end = libc::strptime(ts_c.as_ptr(), fmt_c.as_ptr(), &raw mut tm);
        anyhow::ensure!(
            !end.is_null(),
            "strptime failed to parse {time_str:?} with {fmt:?}"
        );
        let remaining = std::ffi::CStr::from_ptr(end).to_string_lossy().into_owned();
        (tm, remaining)
    };

    println!("Parsed:");
    println!("  Year:  {}", tm.tm_year + 1900);
    println!("  Month: {}", tm.tm_mon + 1);
    println!("  Day:   {}", tm.tm_mday);
    println!("  Hour:  {}", tm.tm_hour);
    println!("  Min:   {}", tm.tm_min);
    println!("  Sec:   {}", tm.tm_sec);
    if !remaining.is_empty() {
        println!("  Remaining unparsed: {remaining:?}");
    }

    Ok(())
}
