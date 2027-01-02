use std::env;
use std::fs;
use std::path::Path;

const TEST_AUTHORITY: &str = "CHOSCORMOBILE_TEST_AUTHORITY";

fn main() {
    let folder = env::var("CARGO_MANIFEST_DIR").expect("cargo sets the package folder");
    let layout = Path::new(&folder).join("../user/link.ld");
    println!("cargo:rerun-if-changed={}", layout.display());
    println!("cargo:rustc-link-arg-bins=-T{}", layout.display());
    println!("cargo:rerun-if-env-changed={TEST_AUTHORITY}");
    let certificate = env::var_os(TEST_AUTHORITY).map_or_else(Vec::new, |file| {
        println!("cargo:rerun-if-changed={}", Path::new(&file).display());
        fs::read(file).expect("the certificate of the test authority is there")
    });
    let output = env::var("OUT_DIR").expect("cargo sets the output folder");
    fs::write(Path::new(&output).join("test-authority.der"), certificate)
        .expect("the output folder is writable");
}
