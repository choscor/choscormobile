use std::path::{Path, PathBuf};
use std::{env, fs};

const MAKER: &str = "CHOSCORMOBILE_SYSTEM_MAKER";
const MAKER_BYTES: usize = 32;

fn main() {
    let folder = env::var("CARGO_MANIFEST_DIR").expect("cargo sets the package folder");
    let output = PathBuf::from(env::var_os("OUT_DIR").expect("cargo sets this"));
    let layout = Path::new(&folder).join("../user/link.ld");
    println!("cargo:rerun-if-changed={}", layout.display());
    println!("cargo:rustc-link-arg-bins=-T{}", layout.display());
    println!("cargo:rerun-if-env-changed={MAKER}");
    let maker = env::var_os(MAKER).map_or_else(
        || vec![0; MAKER_BYTES],
        |file| {
            let file = PathBuf::from(file);
            println!("cargo:rerun-if-changed={}", file.display());
            fs::read(&file).unwrap_or_else(|error| panic!("{}: {error}", file.display()))
        },
    );
    fs::write(output.join("maker"), maker).expect("the output folder is writable");
}
