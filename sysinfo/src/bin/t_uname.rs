/// TLPI §11.1 — `uname(2)` via `rustix::system::uname()`.
use rustix::system::uname;

fn main() {
    let info = uname();
    println!("sysname:  {}", info.sysname().to_string_lossy());
    println!("nodename: {}", info.nodename().to_string_lossy());
    println!("release:  {}", info.release().to_string_lossy());
    println!("version:  {}", info.version().to_string_lossy());
    println!("machine:  {}", info.machine().to_string_lossy());
}

#[cfg(test)]
mod tests {
    use rustix::system::uname;

    #[test]
    fn test_uname_sysname_is_linux() {
        let info = uname();
        assert_eq!(info.sysname().to_string_lossy(), "Linux");
    }
}
