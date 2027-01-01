use core::error::Error;
use std::env;
use std::fs;
use std::path::PathBuf;

const PACKED: &str = "CHOSCORMOBILE_PACKED";

fn main() -> Result<(), Box<dyn Error>> {
    let folder = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?);
    let output = PathBuf::from(env::var("OUT_DIR")?);
    let layout = folder.join("../user/link.ld");
    println!("cargo::rerun-if-changed={}", layout.display());
    println!("cargo::rerun-if-env-changed={PACKED}");
    println!("cargo::rustc-link-arg-bins=-T{}", layout.display());
    let packed = match env::var(PACKED) {
        Ok(folder) => {
            let file = PathBuf::from(folder).join("apps.pack");
            println!("cargo::rerun-if-changed={}", file.display());
            fs::read(file)?
        }
        Err(_) => Vec::new(),
    };
    fs::write(output.join("apps.pack"), packed)?;
    Ok(())
}
