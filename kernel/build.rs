use core::fmt::Write as _;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const SERVICES: [&str; 7] = [
    "button-driver",
    "console",
    "disk-driver",
    "display",
    "network-driver",
    "speaker",
    "touch-driver",
];
const CHECKS: [&str; 3] = ["attacker", "echo", "referee"];
const APP: [&str; 20] = [
    "appbox",
    "hoarder",
    "installer",
    "intruder",
    "keeper",
    "modembox",
    "mutinous-button",
    "mutinous-disk",
    "mutinous-display",
    "mutinous-touch",
    "rogue",
    "netbox",
    "raider",
    "shell-service",
    "storebox",
    "textbox",
    "tlsbox",
    "turncoat",
    "updater",
    "webbox",
];
const STORAGE: [&str; 2] = ["storebox", "store-checks"];
const INTERNET: [&str; 2] = ["netbox", "net-checks"];
const ENCRYPTION: [&str; 3] = ["netbox", "tlsbox-on-trial", "tls-checks"];
const ONLINE: [&str; 21] = [
    "appbox",
    "hoarder",
    "installer",
    "intruder",
    "keeper",
    "modembox",
    "mutinous-button",
    "mutinous-disk",
    "mutinous-display",
    "mutinous-touch",
    "rogue",
    "netbox",
    "raider",
    "shell-service",
    "storebox",
    "textbox",
    "tlsbox",
    "turncoat",
    "tlsbox-on-trial",
    "updater",
    "webbox",
];
const SOURCES: [&str; 9] = [
    "user",
    "disk/src",
    "heap/src",
    "kcore/src",
    "netcard/src",
    "shell/src",
    "sound/src",
    "store-api/src",
    "touch/src",
];
const STORM: [&str; 2] = ["watcher", "wild"];
const SOURCES_OF_APP: [&str; 31] = [
    "app",
    "appbox",
    "apphost/src",
    "catalog/src",
    "clib",
    "internet/src",
    "keeper",
    "luau",
    "modem/src",
    "netbox",
    "package/src",
    "page/src",
    "sdk",
    "signature/src",
    "slots/src",
    "sms/src",
    "startup/src",
    "store",
    "storebox",
    "system",
    "textbox",
    "third_party/luau",
    "tls/src",
    "tlsbox",
    "ui",
    "unpack/src",
    "updater",
    "web/src",
    "webbox",
    "webdesk/src",
    "Cargo.lock",
];
const SOURCES_OF_STORAGE: [&str; 3] = ["store", "storebox", "Cargo.lock"];
const SOURCES_OF_INTERNET: [&str; 3] = ["internet/src", "netbox", "Cargo.lock"];
const SOURCES_OF_ENCRYPTION: [&str; 5] =
    ["internet/src", "netbox", "tls/src", "tlsbox", "Cargo.lock"];
const MAKER: &str = "CHOSCORMOBILE_SYSTEM_MAKER";
const USER_TARGET: &str = "aarch64-unknown-none";
const LOADABLE: u32 = 1;
const EXECUTABLE: u32 = 1;
const WRITABLE: u32 = 2;
const PROGRAM_HEADER_SIZE: usize = 56;
const PAGE_SIZE: usize = 4096;

fn main() {
    let kernel_folder = PathBuf::from(variable("CARGO_MANIFEST_DIR"));
    let workspace = kernel_folder
        .parent()
        .expect("the kernel package is inside the workspace");
    let output = PathBuf::from(variable("OUT_DIR"));
    let layout = kernel_folder.join("link.ld");

    println!("cargo:rustc-link-arg-bins=-T{}", layout.display());
    println!("cargo:rerun-if-changed={}", layout.display());
    let runs_app = env::var_os("CARGO_FEATURE_APP").is_some();
    let trusts_test_authority = ["CARGO_FEATURE_ENCRYPTION", "CARGO_FEATURE_ONLINE"]
        .map(|name| env::var_os(name).is_some());
    if trusts_test_authority.contains(&true) {
        println!("cargo:rerun-if-env-changed=CHOSCORMOBILE_TEST_AUTHORITY");
    }
    let (own, packages, sources): (&[&str], &[&str], &[&str]) = if runs_app {
        (
            if env::var_os("CARGO_FEATURE_ONLINE").is_some() {
                &ONLINE
            } else {
                &APP
            },
            &[
                "user", "appbox", "keeper", "netbox", "storebox", "textbox", "tlsbox", "updater",
                "webbox",
            ],
            &SOURCES_OF_APP,
        )
    } else if env::var_os("CARGO_FEATURE_STORAGE").is_some() {
        (&STORAGE, &["user", "storebox"], &SOURCES_OF_STORAGE)
    } else if env::var_os("CARGO_FEATURE_INTERNET").is_some() {
        (&INTERNET, &["user", "netbox"], &SOURCES_OF_INTERNET)
    } else if env::var_os("CARGO_FEATURE_ENCRYPTION").is_some() {
        (
            &ENCRYPTION,
            &["user", "netbox", "tlsbox"],
            &SOURCES_OF_ENCRYPTION,
        )
    } else if env::var_os("CARGO_FEATURE_STORM").is_some() {
        (&STORM, &["user"], &[])
    } else {
        (&CHECKS, &["user"], &[])
    };
    for source in SOURCES.iter().chain(sources) {
        println!(
            "cargo:rerun-if-changed={}",
            workspace.join(source).display()
        );
    }

    println!("cargo:rerun-if-env-changed=CLIPPY_ARGS");
    if runs_app {
        println!("cargo:rerun-if-env-changed=CHOSCORMOBILE_UPDATES");
        println!("cargo:rerun-if-env-changed={MAKER}");
        if let Some(maker) = env::var_os(MAKER) {
            println!("cargo:rerun-if-changed={}", maker.display());
        }
    }
    let only_linting = env::var_os("CLIPPY_ARGS").is_some();
    let programs = if only_linting {
        PathBuf::new()
    } else {
        let packed = output.join("packed");
        if runs_app {
            fs::create_dir_all(&packed).expect("the output folder is writable");
            pack_app(workspace, &packed);
        }
        build_programs(workspace, packages, &packed)
    };
    let mut source = if only_linting {
        String::new()
    } else {
        format!(
            "#[repr(C, align({PAGE_SIZE}))]\nstruct PageAligned<const BYTES: usize>([u8; BYTES]);\n"
        )
    };
    for &name in SERVICES.iter().chain(own) {
        if only_linting {
            let name = constant_name(name);
            writeln!(
                source,
                "pub static {name}: Program = Program {{ entry: 0, segments: &[] }};"
            )
            .expect("writing to a string works");
            continue;
        }
        let file = fs::read(programs.join(format!("choscormobile-{name}")))
            .expect("cargo built the program");
        describe_program(name, &file, &output, &mut source);
    }
    let every: Vec<String> = SERVICES
        .iter()
        .chain(own)
        .map(|name| format!("&{}", constant_name(name)))
        .collect();
    writeln!(
        source,
        "pub static PROGRAMS: &[&Program] = &[{}];",
        every.join(", ")
    )
    .expect("writing to a string works");
    fs::write(output.join("programs.rs"), source).expect("the output folder is writable");
}

fn variable(name: &str) -> String {
    env::var(name).unwrap_or_else(|_| panic!("cargo sets {name}"))
}

fn cargo(workspace: &Path) -> Command {
    let mut cargo = Command::new(variable("CARGO"));
    cargo
        .current_dir(workspace)
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .env_remove("RUSTC_WORKSPACE_WRAPPER")
        .env_remove("CLIPPY_ARGS");
    cargo
}

fn reused_by_every_feature(workspace: &Path, part: &str) -> PathBuf {
    let target = env::var_os("CARGO_TARGET_DIR").unwrap_or_else(|| "target".into());
    workspace.join(target).join("inside-kernel").join(part)
}

fn pack_app(workspace: &Path, packed: &Path) {
    let status = cargo(workspace)
        .args(["run", "--locked", "--package=choscormobile-apphost"])
        .arg(format!("--target={}", variable("HOST")))
        .arg("--target-dir")
        .arg(reused_by_every_feature(workspace, "host"))
        .args(["--", "--phone", "--pack"])
        .arg(packed)
        .status()
        .expect("cargo can start");
    assert!(status.success(), "the apps were not packed");
}

fn build_programs(workspace: &Path, packages: &[&str], packed: &Path) -> PathBuf {
    let folder = reused_by_every_feature(workspace, "user");
    let status = cargo(workspace)
        .env("CHOSCORMOBILE_PACKED", packed)
        .args(["build", "--release", "--locked", "--bins"])
        .args(
            packages
                .iter()
                .map(|name| format!("--package=choscormobile-{name}")),
        )
        .args(["--target", USER_TARGET])
        .arg("--target-dir")
        .arg(&folder)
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
        let mut pages = file[start..start + stored].to_vec();
        pages.resize(stored.next_multiple_of(PAGE_SIZE), 0);
        fs::write(&contents, &pages).expect("the output folder is writable");
        write!(
            segments,
            "Segment {{ address: {address}, size: {size}, access: UserAccess::{access}, \
             stored: &PageAligned(*include_bytes!(\"{}\")).0 }}, ",
            contents.display()
        )
        .expect("writing to a string works");
    }
    writeln!(
        source,
        "pub static {}: Program = Program {{ entry: {entry}, segments: &[{segments}] }};",
        constant_name(name)
    )
    .expect("writing to a string works");
}

fn constant_name(name: &str) -> String {
    name.to_uppercase().replace('-', "_")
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
