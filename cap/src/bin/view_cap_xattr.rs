//! TLPI §39.9 — Read and decode the `security.capability` xattr directly.
//!
//! File capabilities are stored in the `security.capability` extended attribute
//! as a `vfs_cap_data` structure defined in `<linux/capability.h>`.  This
//! binary reads that attribute from a file path, parses the magic-number header
//! to determine the version (v1/v2/v3), and displays the Permitted, Inheritable,
//! and Effective bits in human-readable form.
//!
//! This demonstrates the raw kernel storage format without going through the
//! libcap `cap_get_file(3)` wrapper.  The `security.capability` xattr is only
//! present on files that have file capabilities set (via `setcap(8)`).
//!
//! Usage: `view_cap_xattr <file>`
use anyhow::{Context, Result, bail};
// From <linux/capability.h>
const VFS_CAP_REVISION_1: u32 = 0x0101_0000;
const VFS_CAP_REVISION_2: u32 = 0x0201_0000;
const VFS_CAP_REVISION_3: u32 = 0x0301_0000;
const VFS_CAP_REVISION_MASK: u32 = 0xFF00_0000;

/// Decode a 64-bit capability bitmask into a sorted list of capability names.
fn decode_caps(lo: u32, hi: u32) -> Vec<String> {
    let bits: u64 = u64::from(lo) | (u64::from(hi) << 32);
    let mut names: Vec<String> = caps::all()
        .into_iter()
        .filter(|cap| bits & (1u64 << cap.index()) != 0)
        .map(|cap| cap.to_string())
        .collect();
    names.sort();
    names
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        bail!("Usage: {} <file>", args[0]);
    }
    let path = &args[1];

    // Read security.capability xattr.
    // rustix::fs::getxattr takes (path, name, buf).
    let attr_name = rustix::cstr!("security.capability");
    let mut buf = vec![0u8; 256];
    let n = rustix::fs::getxattr(path.as_str(), attr_name, &mut buf)
        .with_context(|| format!("getxattr {path} security.capability"))?;
    buf.truncate(n);

    if buf.len() < 8 {
        bail!("security.capability xattr too short ({} bytes)", buf.len());
    }

    // Parse the 4-byte magic/version header (little-endian u32).
    let magic = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]);
    let revision = magic & VFS_CAP_REVISION_MASK;
    let version = match revision {
        VFS_CAP_REVISION_1 => "v1",
        VFS_CAP_REVISION_2 => "v2",
        VFS_CAP_REVISION_3 => "v3",
        other => bail!("unknown vfs_cap revision 0x{other:08x}"),
    };

    println!("File: {path}");
    println!("Version: {version}  (magic=0x{magic:08x})");

    // v2/v3 layout: [magic(4)] [data[0]: {perm_lo, inh_lo}(8)] [data[1]: {perm_hi, inh_hi}(8)]
    // v1 only has one data entry (low 32 bits).
    let perm_lo = u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]);
    let inh_lo = if buf.len() >= 12 {
        u32::from_le_bytes([buf[8], buf[9], buf[10], buf[11]])
    } else {
        0
    };
    let (perm_hi, inh_hi) = if revision != VFS_CAP_REVISION_1 && buf.len() >= 20 {
        let ph = u32::from_le_bytes([buf[12], buf[13], buf[14], buf[15]]);
        let ih = u32::from_le_bytes([buf[16], buf[17], buf[18], buf[19]]);
        (ph, ih)
    } else {
        (0, 0)
    };

    // effective_bit is the lowest bit of magic in v2/v3.
    let effective = (magic & 1) != 0;

    let permitted = decode_caps(perm_lo, perm_hi);
    let inheritable = decode_caps(inh_lo, inh_hi);

    println!(
        "Permitted:   {}",
        if permitted.is_empty() {
            "(none)".to_string()
        } else {
            permitted.join(", ")
        }
    );
    println!(
        "Inheritable: {}",
        if inheritable.is_empty() {
            "(none)".to_string()
        } else {
            inheritable.join(", ")
        }
    );
    println!(
        "Effective:   {}",
        if effective { "all-permitted" } else { "none" }
    );

    // Show raw bytes for debugging.
    let hex: Vec<String> = buf.iter().map(|b| format!("{b:02x}")).collect();
    println!("Raw ({n} bytes): {}", hex.join(" "));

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
    use caps::Capability;

    #[test]
    fn test_decode_caps_empty() {
        // No caps set → empty list.
        let result = super::decode_caps(0, 0);
        assert!(result.is_empty());
    }

    #[test]
    fn test_decode_caps_chown() {
        // CAP_CHOWN is bit 0, so lo=1, hi=0.
        let chown_bit = 1u32 << Capability::CAP_CHOWN.index();
        let result = super::decode_caps(chown_bit, 0);
        assert!(
            result
                .iter()
                .any(|s| s.to_ascii_lowercase().contains("chown"))
        );
    }
}
