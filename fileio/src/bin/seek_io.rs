/// TLPI §4.7 — lseek, file holes, and sparse files.
///
/// Usage: `seek_io` file `{r<length>|R<length>|w<string>|s<offset>}`...
///   r<length>  Read  length bytes from current position, display as hex
///   R<length>  Read  length bytes from current position, display raw
///   w<string>  Write string at current position
///   s<offset>  Seek to offset (positive=from start, negative=from end)
use std::os::fd::AsFd as _;

use anyhow::{Context, Result, bail};
use rustix::fs::{Mode, OFlags, open, seek};
use rustix::io::{read, write};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(
        args.len() >= 3,
        "Usage: {} file {{r<length>|R<length>|w<string>|s<offset>}}...",
        args[0]
    );

    let fd = open(
        &args[1],
        OFlags::RDWR | OFlags::CREATE,
        Mode::from_bits_retain(0o644),
    )
    .with_context(|| format!("opening {}", args[1]))?;

    for cmd in &args[2..] {
        let (op, arg) = cmd.split_at(1);
        match op {
            "r" | "R" => {
                let len: usize = arg
                    .parse()
                    .with_context(|| format!("bad length in {cmd}"))?;
                let mut buf = vec![0u8; len];
                let n = read(fd.as_fd(), &mut buf).context("read")?;
                buf.truncate(n);
                if op == "r" {
                    let hex: String = buf.iter().fold(String::new(), |mut s, b| {
                        use std::fmt::Write as _;
                        let _ = write!(s, "{b:02x} ");
                        s
                    });
                    println!("Read {n} bytes: {hex}");
                } else {
                    print!("Read {n} bytes: ");
                    for b in &buf {
                        print!(
                            "{}",
                            if b.is_ascii_graphic() {
                                *b as char
                            } else {
                                '.'
                            }
                        );
                    }
                    println!();
                }
            }
            "w" => {
                let data = arg.as_bytes();
                let mut written = 0;
                while written < data.len() {
                    let w = write(fd.as_fd(), &data[written..]).context("write")?;
                    written += w;
                }
                println!("Wrote {written} bytes");
            }
            "s" => {
                let offset: i64 = arg
                    .parse()
                    .with_context(|| format!("bad offset in {cmd}"))?;
                let (whence, off) = if offset >= 0 {
                    (rustix::fs::SeekFrom::Start(offset.cast_unsigned()), offset)
                } else {
                    (rustix::fs::SeekFrom::End(offset), offset)
                };
                let pos = seek(fd.as_fd(), whence).context("lseek")?;
                println!("Seek to offset {off}; position = {pos}");
            }
            _ => bail!("unknown command {cmd:?}"),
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
