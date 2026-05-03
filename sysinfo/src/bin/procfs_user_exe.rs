/// TLPI §11.3 — Read /proc/<pid>/exe symlink to find a process's executable.
use anyhow::{Context, Result};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let pid: u32 = if args.len() == 2 {
        args[1].parse().context("pid must be a positive integer")?
    } else {
        std::process::id()
    };

    let link = format!("/proc/{pid}/exe");
    let target = std::fs::read_link(&link).with_context(|| format!("readlink {link}"))?;
    println!("PID {pid}: exe -> {}", target.display());
    Ok(())
}

fn main() -> anyhow::Result<()> {
    run()
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_self_exe_is_absolute() {
        let link = format!("/proc/{}/exe", std::process::id());
        let target = std::fs::read_link(&link).unwrap();
        assert!(
            target.is_absolute(),
            "exe link should be absolute: {target:?}"
        );
    }
}
