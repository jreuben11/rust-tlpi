/// TLPI §18.9 — nftw(3) recursive tree walk via walkdir crate.
use anyhow::{Context, Result};
use walkdir::WalkDir;

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let root = args.get(1).map_or(".", String::as_str);

    for entry in WalkDir::new(root) {
        let entry = entry.with_context(|| format!("walking {root}"))?;
        let depth = entry.depth();
        let ft = entry.file_type();
        let indicator = if ft.is_dir() {
            "d"
        } else if ft.is_symlink() {
            "l"
        } else {
            "f"
        };
        println!(
            "{}{} {}",
            "  ".repeat(depth),
            indicator,
            entry.path().display()
        );
    }

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
