//! TLPI §42.7 — GNU symbol version requirements (`SHT_GNU_VERNEED`).
//!
//! ELF objects that were linked against versioned symbols carry a
//! `.gnu.version_r` section (`SHT_GNU_VERNEED`) that lists each required
//! version tag and which library provides it.  The runtime linker verifies
//! these at load time; if the library in memory does not export the required
//! version, the load fails with "version lookup error".
//!
//! This binary walks all `VERNEED` entries in a shared library or executable
//! using the `elf` crate's `SymbolVersionTable`, reproducing a subset of
//! `readelf --version-info` output.
//!
//! Usage: `sym_versions <elf-file>`
//! Example: `sym_versions /bin/ls`
use anyhow::{Context, Result, bail};
use elf::ElfBytes;
use elf::endian::AnyEndian;

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        bail!("Usage: {} <elf-file>", args[0]);
    }
    let path = &args[1];
    let data = std::fs::read(path).with_context(|| format!("read {path}"))?;
    let elf =
        ElfBytes::<AnyEndian>::minimal_parse(&data).with_context(|| format!("parse ELF {path}"))?;

    // symbol_version_table returns Ok(None) if no versioning sections exist.
    let Some(ver_table) = elf.symbol_version_table().context("symbol_version_table")? else {
        println!("{path}: no GNU symbol version sections found");
        return Ok(());
    };

    let Some((dynsyms, strtab)) = elf.dynamic_symbol_table().context("dynamic_symbol_table")?
    else {
        println!("{path}: no .dynsym section");
        return Ok(());
    };

    println!("=== Symbol version requirements: {path} ===");
    println!(
        "{:<6}  {:<40}  {:<20}  Library",
        "Index", "Symbol", "Version"
    );
    println!("{}", "-".repeat(90));

    let mut count = 0usize;
    for (idx, sym) in dynsyms.into_iter().enumerate() {
        // Imported symbols (st_value == 0) are the ones with VERNEED entries.
        let name = strtab.get(sym.st_name as usize).unwrap_or("?");
        if let Some(req) = ver_table.get_requirement(idx).context("get_requirement")? {
            println!("{:<6}  {:<40}  {:<20}  {}", idx, name, req.name, req.file);
            count += 1;
        }
        if count >= 40 {
            println!("... (truncated at 40 versioned symbols)");
            break;
        }
    }

    if count == 0 {
        println!("(no versioned symbol requirements found)");
    }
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
    use elf::ElfBytes;
    use elf::endian::AnyEndian;

    fn find_versioned_binary() -> Option<String> {
        for p in &["/bin/ls", "/usr/bin/ls"] {
            if std::path::Path::new(p).exists() {
                return Some((*p).to_string());
            }
        }
        None
    }

    #[test]
    fn test_sym_versions_parses_ls() {
        let Some(path) = find_versioned_binary() else {
            eprintln!("ls not found, skipping");
            return;
        };
        let data = std::fs::read(&path).expect("read ls");
        let elf = ElfBytes::<AnyEndian>::minimal_parse(&data).expect("parse");
        // ls is always dynamically linked; if it parses without error, the test passes.
        let _ver = elf.symbol_version_table().expect("symbol_version_table");
    }

    #[test]
    fn test_sym_versions_ls_has_requirements() {
        let Some(path) = find_versioned_binary() else {
            eprintln!("ls not found, skipping");
            return;
        };
        let data = std::fs::read(&path).expect("read ls");
        let elf = ElfBytes::<AnyEndian>::minimal_parse(&data).expect("parse");
        let Some(ver_table) = elf.symbol_version_table().expect("ver_table") else {
            return; // no versioning — test passes trivially
        };
        let Some((dynsyms, _strtab)) = elf.dynamic_symbol_table().expect("dynsyms") else {
            return;
        };
        // Find at least one symbol with a GLIBC_* version requirement.
        // Imported symbols (undefined, st_value == 0) carry the version requirements.
        let found = dynsyms
            .into_iter()
            .enumerate()
            .filter_map(|(i, _sym)| ver_table.get_requirement(i).ok().flatten())
            .any(|req| req.file.starts_with("libc"));
        assert!(found, "ls should have versioned requirements from libc");
    }
}
