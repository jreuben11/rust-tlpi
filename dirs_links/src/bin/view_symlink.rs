/// TLPI §18.5 — readlink(2), lstat on symlinks.
use anyhow::{Context, Result};
use rustix::fs::lstat;

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() >= 2, "Usage: {} symlink...", args[0]);

    for path in &args[1..] {
        let target = std::fs::read_link(path)
            .with_context(|| format!("readlink({path})"))?;
        let st = lstat(path).with_context(|| format!("lstat({path})"))?;
        println!("{path} -> {} (inode {})", target.display(), st.st_ino);
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
