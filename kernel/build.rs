use core::fmt::Write as _;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const PROGRAMS: [&str; 6] = [
    "attacker",
    "console",
    "display",
    "echo",
    "referee",
    "touch-driver",
];
const USER_TARGET: &str = "aarch64-unknown-none";
const LOADABLE: u32 = 1;
const EXECUTABLE: u32 = 1;
const WRITABLE: u32 = 2;
const PROGRAM_HEADER_SIZE: usize = 56;

fn main() {
    let kernel_folder = PathBuf::from(variable("CARGO_MANIFEST_DIR"));
    let workspace = kernel_folder
        .parent()
        .expect("the kernel package is inside the workspace");
    let output = PathBuf::from(variable("OUT_DIR"));
    let layout = kernel_folder.join("link.ld");

    println!("cargo:rustc-link-arg-bins=-T{}", layout.display());
    println!("cargo:rerun-if-changed={}", layout.display());
    println!(
        "cargo:rerun-if-changed={}",
        workspace.join("user").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        workspace.join("kcore/src").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        workspace.join("touch/src").display()
    );

    let programs = build_programs(workspace, &output);
    let mut source = String::new();
    for name in PROGRAMS {
        let file = fs::read(programs.join(format!("choscormobile-{name}")))
            .expect("cargo built the program");
        describe_program(name, &file, &output, &mut source);
    }
    fs::write(output.join("programs.rs"), source).expect("the output folder is writable");
}

fn variable(name: &str) -> String {
    env::var(name).unwrap_or_else(|_| panic!("cargo sets {name}"))
}

fn build_programs(workspace: &Path, output: &Path) -> PathBuf {
    let folder = output.join("user");
    let status = Command::new(variable("CARGO"))
        .current_dir(workspace)
        .args([
            "build",
            "--release",
            "--locked",
            "--package",
            "choscormobile-user",
            "--bins",
        ])
        .args(["--target", USER_TARGET])
        .arg("--target-dir")
        .arg(&folder)
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .env_remove("RUSTC_WORKSPACE_WRAPPER")
        .status()
        .expect("cargo can start");
    assert!(status.success(), "the user programs did not build");
    folder.join(USER_TARGET).join("release")
}

fn describe_program(name: &str, file: &[u8], output: &Path, source: &mut String) {
    assert_eq!(
        file.get(..5),
        Some(&b"\x7fELF\x02"[..]),
        "{name} is not ELF64"
    );
    let entry = literal(number(file, 24, 8));
    let first_header = index(number(file, 32, 8));
    let header_count = index(number(file, 56, 2));
    let mut segments = String::new();
    for position in 0..header_count {
        let header = &file[first_header + position * PROGRAM_HEADER_SIZE..][..PROGRAM_HEADER_SIZE];
        let size = number(header, 40, 8);
        if number(header, 0, 4) != u64::from(LOADABLE) || size == 0 {
            continue;
        }
        let start = index(number(header, 8, 8));
        let stored = index(number(header, 32, 8));
        let address = literal(number(header, 16, 8));
        let access = access_name(name, number(header, 4, 4));
        let contents = output.join(format!("{name}-{position}.bin"));
        fs::write(&contents, &file[start..start + stored]).expect("the output folder is writable");
        write!(
            segments,
            "Segment {{ address: {address}, size: {size}, access: UserAccess::{access}, \
             contents: include_bytes!(\"{}\") }}, ",
            contents.display()
        )
        .expect("writing to a string works");
    }
    writeln!(
        source,
        "pub static {}: Program = Program {{ entry: {entry}, segments: &[{segments}] }};",
        name.to_uppercase().replace('-', "_")
    )
    .expect("writing to a string works");
}

fn access_name(program: &str, flags: u64) -> &'static str {
    let executable = flags & u64::from(EXECUTABLE) != 0;
    let writable = flags & u64::from(WRITABLE) != 0;
    match (executable, writable) {
        (true, true) => panic!("{program} has a segment that is writable and executable"),
        (true, false) => "Execute",
        (false, true) => "ReadWrite",
        (false, false) => "ReadOnly",
    }
}

fn number(bytes: &[u8], offset: usize, length: usize) -> u64 {
    bytes[offset..offset + length]
        .iter()
        .rev()
        .fold(0, |value, byte| value << 8 | u64::from(*byte))
}

fn literal(value: u64) -> String {
    let groups = [48, 32, 16, 0].map(|shift| format!("{:04x}", (value >> shift) & 0xFFFF));
    format!("0x{}", groups.join("_"))
}

fn index(value: u64) -> usize {
    usize::try_from(value).expect("the program fits in memory")
}
