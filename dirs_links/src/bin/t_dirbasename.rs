/// TLPI §18.7 — `dirname(3)`/`basename(3)` via `std::path::Path`.
use anyhow::Result;

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() >= 2, "Usage: {} path...", args[0]);

    for path_str in &args[1..] {
        let path = std::path::Path::new(path_str);
        let dirname = path.parent().map_or_else(|| ".".into(), |p| p.to_string_lossy());
        let basename = path
            .file_name()
            .map_or_else(|| ".".into(), |n| n.to_string_lossy());
        println!("{path_str}: dirname={dirname:?} basename={basename:?}");
    }

    Ok(())
}

fn main() -> anyhow::Result<()> {
    run()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    #[test]
    fn test_dirname_basename_standard_cases() {
        assert_eq!(
            Path::new("/usr/bin/grep").parent().unwrap(),
            Path::new("/usr/bin")
        );
        assert_eq!(
            Path::new("/usr/bin/grep").file_name().unwrap(),
            "grep"
        );
        assert_eq!(Path::new("/").file_name(), None);
    }
}
