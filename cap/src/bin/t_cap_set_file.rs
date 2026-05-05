//! TLPI §39.9 — Set file capabilities via `security.capability` xattr `[A]`.
//!
//! Writes a `vfs_cap_data` v2 structure into the `security.capability` xattr
//! of the target file, granting the specified capability in the Permitted set
//! (with effective flag set).  This is the raw equivalent of `setcap(8)` and
//! requires `CAP_SETFCAP` capability (or root privileges).
//!
//! This binary tags `[A]` because it requires `CAP_SETFCAP` — typically only
//! available as root or in a container with elevated permissions.
//!
//! Usage: `t_cap_set_file <file> <cap_name>`
//! Example: `t_cap_set_file /usr/local/bin/myprog CAP_NET_BIND_SERVICE`
use anyhow::{Context, Result, bail};
use caps::Capability;

// vfs_cap_data v2 layout (from <linux/capability.h>):
//   u32 magic_etc  — 0x02000000 | effective_bit
//   u32 perm_lo
//   u32 inh_lo
//   u32 perm_hi
//   u32 inh_hi
// Total: 20 bytes
fn build_vfs_cap_v2(cap: Capability, effective: bool) -> [u8; 20] {
    let mut buf = [0u8; 20];
    let magic: u32 = 0x0200_0000 | u32::from(effective);
    let cap_bit = if cap.index() < 32 {
        1u32 << cap.index()
    } else {
        0
    };
    let cap_bit_hi = if cap.index() >= 32 {
        1u32 << (cap.index() - 32)
    } else {
        0
    };
    buf[0..4].copy_from_slice(&magic.to_le_bytes());
    buf[4..8].copy_from_slice(&cap_bit.to_le_bytes()); // perm_lo
    // inh_lo stays 0
    buf[12..16].copy_from_slice(&cap_bit_hi.to_le_bytes()); // perm_hi
    // inh_hi stays 0
    buf
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        bail!("Usage: {} <file> <cap_name>", args[0]);
    }
    let path = &args[1];
    let cap_name = args[2].to_ascii_uppercase();

    // Parse capability name.
    let cap = caps::all()
        .into_iter()
        .find(|c| c.to_string().to_ascii_uppercase() == cap_name)
        .with_context(|| format!("unknown capability: {cap_name}"))?;

    let vfs_cap = build_vfs_cap_v2(cap, true);
    let attr = rustix::cstr!("security.capability");

    rustix::fs::setxattr(
        path.as_str(),
        attr,
        &vfs_cap,
        rustix::fs::XattrFlags::empty(),
    )
    .with_context(|| format!("setxattr {path} security.capability (need CAP_SETFCAP/root)"))?;

    println!("Set file capability {cap} on {path}");
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{}: {e}", std::env::args().next().unwrap_or_default());
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_vfs_cap_chown_lo() {
        let buf = build_vfs_cap_v2(Capability::CAP_CHOWN, true);
        // Magic: 0x02000001 (v2 + effective)
        let magic = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]);
        assert_eq!(magic, 0x0200_0001);
        // perm_lo: bit 0 set (CAP_CHOWN = 0)
        let perm_lo = u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]);
        assert_eq!(perm_lo, 1);
    }

    #[test]
    fn test_build_vfs_cap_hi_cap() {
        // CAP_CHECKPOINT_RESTORE = 40, which is >= 32, goes into perm_hi.
        let cap = caps::all()
            .into_iter()
            .find(|c| c.index() >= 32)
            .expect("should have caps >= 32");
        let buf = build_vfs_cap_v2(cap, false);
        let perm_lo = u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]);
        let perm_hi = u32::from_le_bytes([buf[12], buf[13], buf[14], buf[15]]);
        assert_eq!(perm_lo, 0, "lo should be 0 for cap.index()={}", cap.index());
        assert_ne!(
            perm_hi,
            0,
            "hi should be nonzero for cap.index()={}",
            cap.index()
        );
    }

    #[test]
    #[ignore = "requires CAP_SETFCAP/root — set TLPI_ALLOW_DESTRUCTIVE=1 and run privileged"]
    fn test_set_file_caps_on_tmpfile() {
        assert!(
            std::env::var("TLPI_ALLOW_DESTRUCTIVE").is_ok(),
            "set TLPI_ALLOW_DESTRUCTIVE=1"
        );
        let f = tempfile::NamedTempFile::new().expect("tempfile");
        let vfs = build_vfs_cap_v2(Capability::CAP_NET_BIND_SERVICE, true);
        let attr = rustix::cstr!("security.capability");
        let result = rustix::fs::setxattr(f.path(), attr, &vfs, rustix::fs::XattrFlags::empty());
        assert!(result.is_ok(), "setxattr: {result:?}");
    }
}
