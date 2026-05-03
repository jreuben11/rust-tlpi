/// TLPI §16.2 — `listxattr(2)`: display all extended attributes on a file.
use anyhow::{Context, Result};
use rustix::fs::{getxattr, listxattr};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() >= 2, "Usage: {} file...", args[0]);

    for path in &args[1..] {
        println!("{path}:");
        let mut list_buf = vec![0u8; 4096];
        let n = listxattr(path, &mut list_buf)
            .with_context(|| format!("listxattr({path})"))?;

        if n == 0 {
            println!("  (no extended attributes)");
            continue;
        }

        // The kernel returns a NUL-separated list of names.
        for name_bytes in list_buf[..n].split(|&b| b == 0).filter(|s| !s.is_empty()) {
            let name = std::str::from_utf8(name_bytes).unwrap_or("(invalid)");
            let mut val_buf = vec![0u8; 256];
            match getxattr(path, name, &mut val_buf) {
                Ok(vn) => {
                    let val = std::str::from_utf8(&val_buf[..vn]).unwrap_or("(binary)");
                    println!("  {name}={val:?}");
                }
                Err(e) => println!("  {name}=(error: {e})"),
            }
        }
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
