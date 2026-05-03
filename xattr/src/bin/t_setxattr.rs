/// TLPI §16.1 — `setxattr(2)`, `getxattr(2)`.
///
/// Usage: `t_setxattr` file name value
///   Sets the user extended attribute `name` to `value`, then reads it back.
use anyhow::{Context, Result};
use rustix::fs::{XattrFlags, getxattr, setxattr};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() == 4, "Usage: {} file name value", args[0]);

    let path = &args[1];
    let name = &args[2];
    let value = args[3].as_bytes();

    setxattr(path, name, value, XattrFlags::empty())
        .with_context(|| format!("setxattr({path}, {name})"))?;
    println!("Set {name}={:?} on {path:?}", args[3]);

    let mut buf = vec![0u8; 256];
    let n = getxattr(path, name, &mut buf).with_context(|| format!("getxattr({path}, {name})"))?;
    println!(
        "Got {name}={:?}",
        std::str::from_utf8(&buf[..n]).unwrap_or("(invalid utf8)")
    );

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
