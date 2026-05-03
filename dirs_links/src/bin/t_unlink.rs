/// TLPI §18.3 — unlink(2) and link count.
///
/// Creates hard links and shows how the link count drops as each is removed.
use anyhow::{Context, Result};
use rustix::fs::{link, stat, unlink};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(
        args.len() >= 3,
        "Usage: {} source link1 [link2...]",
        args[0]
    );

    let src = &args[1];
    for lnk in &args[2..] {
        link(src, lnk).with_context(|| format!("link({src}, {lnk})"))?;
        let st = stat(src).with_context(|| format!("stat({src})"))?;
        println!("Created {lnk}: nlink={}", st.st_nlink);
    }

    for lnk in args[2..].iter().rev() {
        unlink(lnk).with_context(|| format!("unlink({lnk})"))?;
        let st = stat(src).with_context(|| format!("stat({src})"))?;
        println!("Removed {lnk}: nlink={}", st.st_nlink);
    }

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
