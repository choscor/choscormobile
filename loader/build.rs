use std::path::PathBuf;
use std::{env, fs};

const MAKER: &str = "CHOSCORMOBILE_SYSTEM_MAKER";
const MAKER_BYTES: usize = 32;

fn main() {
    let folder = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets this"));
    let output = PathBuf::from(env::var_os("OUT_DIR").expect("cargo sets this"));
    let layout = folder.join("link.ld");
    println!("cargo:rustc-link-arg-bins=-T{}", layout.display());
    for option in ["-pie", "--no-dynamic-linker", "-znotext", "-znorelro"] {
        println!("cargo:rustc-link-arg-bins={option}");
    }
    println!("cargo:rustc-link-arg-bins=--oformat=binary");
    println!("cargo:rerun-if-changed={}", layout.display());
    println!("cargo:rerun-if-env-changed={MAKER}");
    println!("cargo:rerun-if-env-changed=CLIPPY_ARGS");
    let maker = match env::var_os(MAKER).map(PathBuf::from) {
        Some(file) => {
            println!("cargo:rerun-if-changed={}", file.display());
            fs::read(&file).unwrap_or_else(|error| panic!("{}: {error}", file.display()))
        }
        None if env::var_os("CLIPPY_ARGS").is_some() => vec![0; MAKER_BYTES],
        None => panic!("set {MAKER} to the public key of whoever signs the system"),
    };
    fs::write(output.join("maker"), maker).expect("the output folder is writable");
}
