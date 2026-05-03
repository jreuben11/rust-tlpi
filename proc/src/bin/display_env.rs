/// TLPI §6.3 — Iterate environment variables.
fn main() {
    for (key, val) in std::env::vars() {
        println!("{key}={val}");
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_env_contains_path() {
        assert!(std::env::vars().any(|(k, _)| k == "PATH"));
    }
}
