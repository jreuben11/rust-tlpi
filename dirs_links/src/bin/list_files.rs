/// TLPI §18.8 — opendir/readdir: list directory contents.
use anyhow::{Context, Result};
use rustix::fs::{Dir, Mode, OFlags, open};

fn list_dir(path: &str) -> Result<()> {
    let fd = open(path, OFlags::RDONLY | OFlags::DIRECTORY, Mode::empty())
        .with_context(|| format!("opening directory {path}"))?;
    let dir = Dir::read_from(fd).with_context(|| format!("reading {path}"))?;
    for entry in dir {
        let entry = entry.with_context(|| format!("readdir({path})"))?;
        println!("{}", entry.file_name().to_string_lossy());
    }
    Ok(())
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let paths: Vec<&str> = if args.len() > 1 {
        args[1..].iter().map(String::as_str).collect()
    } else {
        vec!["."]
    };
    for path in paths {
        println!("{path}:");
        list_dir(path)?;
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}
