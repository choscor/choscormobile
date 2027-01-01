use core::error::Error;
use std::env;
use std::fs;
use std::path::PathBuf;

const PACKED_APP: &str = "CHOSCORMOBILE_PACKED_APP";

fn main() -> Result<(), Box<dyn Error>> {
    let folder = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?);
    let output = PathBuf::from(env::var("OUT_DIR")?);
    let layout = folder.join("link.ld");
    println!("cargo::rerun-if-changed={}", layout.display());
    println!("cargo::rerun-if-env-changed={PACKED_APP}");
    println!("cargo::rustc-link-arg-bins=-T{}", layout.display());
    let app = match env::var(PACKED_APP) {
        Ok(file) => {
            println!("cargo::rerun-if-changed={file}");
            fs::read(file)?
        }
        Err(_) => Vec::new(),
    };
    fs::write(output.join("app.pack"), app)?;
    Ok(())
}
