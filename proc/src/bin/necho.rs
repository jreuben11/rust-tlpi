/// TLPI §6.1 — Echo argv without trailing newline.
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    print!("{}", args.join(" "));
}
