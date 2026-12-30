//! `soleira-proof <name>`: runs one proof and prints what it measured.
#[allow(non_snake_case)]
mod mirror;
mod bare;
mod cover;
mod region;
mod dock;
mod parts;
mod picture;
mod selfie;
mod shot;
mod veil;
mod watch;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let done = match args.first().map(String::as_str) {
        Some("mirror") => mirror::run(&args[1..]),
        Some("veil") => veil::run(&args[1..], false),
        Some("dock") => veil::run(&args[1..], true),
        Some("bare") => bare::run(&args[1..]),
        Some("parts") => parts::run(),
        Some("undo") => region::watch(&args[1..]),
        Some("selfie") => selfie::run(&args[1..]),
        Some("shot") => shot::run(&args[1..]),
        Some("picture") => picture::run(&args[1..]),
        _ => {
            eprintln!("proofs: mirror, picture, veil, dock, shot");
            return;
        }
    };
    if let Err(e) = done {
        eprintln!("failed: {e}");
        std::process::exit(1);
    }
}
