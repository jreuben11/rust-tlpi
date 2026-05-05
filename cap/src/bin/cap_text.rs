//! TLPI §39.4 — Display process capabilities in human-readable text form.
//!
//! The Linux kernel stores capabilities as bitmasks; `cap_to_text(3)` (from
//! libcap) formats them as strings like `cap_net_bind_service+eip`.  This
//! binary reproduces that format using the `caps` crate, enumerating all five
//! capability sets and emitting a compact textual representation.
//!
//! Output format: for each capability held in at least one set, print
//! `<name>+<letters>` where letters are e (effective), i (inheritable),
//! p (permitted), b (bounding), a (ambient).
//!
//! Usage: `cap_text`
use caps::{CapSet, Capability, CapsHashSet};

fn read_set(cset: CapSet) -> CapsHashSet {
    caps::read(None, cset).unwrap_or_default()
}

fn run() {
    let effective = read_set(CapSet::Effective);
    let inheritable = read_set(CapSet::Inheritable);
    let permitted = read_set(CapSet::Permitted);
    let bounding = read_set(CapSet::Bounding);
    let ambient = if caps::runtime::ambient_set_supported().is_ok() {
        read_set(CapSet::Ambient)
    } else {
        CapsHashSet::new()
    };

    // Union of all held capabilities.
    let all_held: CapsHashSet = effective
        .union(&inheritable)
        .chain(permitted.iter())
        .chain(bounding.iter())
        .chain(ambient.iter())
        .copied()
        .collect();

    if all_held.is_empty() {
        println!("(no capabilities)");
        return;
    }

    let mut caps_sorted: Vec<Capability> = all_held.into_iter().collect();
    caps_sorted.sort_by_key(Capability::index);

    for cap in caps_sorted {
        let mut letters = String::new();
        if effective.contains(&cap) {
            letters.push('e');
        }
        if inheritable.contains(&cap) {
            letters.push('i');
        }
        if permitted.contains(&cap) {
            letters.push('p');
        }
        if bounding.contains(&cap) {
            letters.push('b');
        }
        if ambient.contains(&cap) {
            letters.push('a');
        }
        println!("{cap}+{letters}");
    }
}

fn main() {
    run();
}

#[cfg(test)]
mod tests {
    use caps::{CapSet, Capability};

    #[test]
    fn test_cap_text_reads_sets_without_error() {
        let perm = caps::read(None, CapSet::Permitted);
        let eff = caps::read(None, CapSet::Effective);
        let inh = caps::read(None, CapSet::Inheritable);
        assert!(perm.is_ok());
        assert!(eff.is_ok());
        assert!(inh.is_ok());
    }

    #[test]
    fn test_capability_display() {
        // Display impl produces lowercase with CAP_ prefix.
        let s = Capability::CAP_NET_BIND_SERVICE.to_string();
        assert!(
            s.to_ascii_lowercase().contains("net_bind_service"),
            "unexpected: {s}"
        );
    }

    #[test]
    fn test_read_sets_union_is_superset() {
        let permitted = caps::read(None, CapSet::Permitted).expect("permitted");
        let effective = caps::read(None, CapSet::Effective).expect("effective");
        // Effective is always a subset of Permitted per POSIX.
        for cap in &effective {
            assert!(
                permitted.contains(cap),
                "{cap} in effective but not in permitted"
            );
        }
    }
}
