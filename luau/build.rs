use core::error::Error;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::thread;

const ENGINE: &str = "../third_party/luau";
const RUNNING: &str = "VM";
const COMPILING: [&str; 4] = ["Ast", "Bytecode", "Common", "Compiler"];
const RUNNING_OWN: &str = "src/shim.cpp";
const COMPILING_OWN: &str = "src/compile.cpp";
const OWN_LIBRARY: &str = "../clib/include";
const NOT_ON_PHONE: [&str; 2] = ["lgcdebug", "loslib"];
const NOT_NEEDED: [&str; 6] = [
    "BytecodeDump",
    "BytecodeGraph",
    "PrettyPrinter",
    "Sccp",
    "TimeTrace",
    "lcode",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Machine {
    Phone,
    ThisComputer,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Compiling,
    Running,
}

struct Unit {
    role: Role,
    source: PathBuf,
    object: PathBuf,
}

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-changed=src");
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed={OWN_LIBRARY}");
    println!("cargo::rerun-if-env-changed=CXX");
    println!("cargo::rerun-if-env-changed=CLIPPY_ARGS");
    for part in parts() {
        println!("cargo::rerun-if-changed={ENGINE}/{part}");
    }
    let only_linting = env::var_os("CLIPPY_ARGS").is_some();
    let has_floats = env::var("CARGO_CFG_TARGET_FEATURE")
        .unwrap_or_default()
        .split(',')
        .any(|feature| feature == "neon");
    let is_phone = env::var("CARGO_CFG_TARGET_OS")? == "none";
    if only_linting || (is_phone && !has_floats) {
        return Ok(());
    }
    let machine = if is_phone {
        Machine::Phone
    } else if env::var("HOST")? == env::var("TARGET")? {
        Machine::ThisComputer
    } else {
        return Err("the Luau engine is built for this computer or for the phone".into());
    };
    if !Path::new(ENGINE).join("VM").exists() {
        return Err("Luau is missing: run git submodule update --init --depth 1".into());
    }

    let output = PathBuf::from(env::var("OUT_DIR")?);
    let units = units(&output, machine)?;
    compile_all(&units, machine)?;
    let library = output.join("libchoscormobile_luau_engine.a");
    if library.exists() {
        fs::remove_file(&library)?;
    }
    run(Command::new("ar")
        .arg("crs")
        .arg(&library)
        .args(units.iter().map(|unit| &unit.object)))?;

    println!("cargo::rustc-link-search=native={}", output.display());
    println!("cargo::rustc-link-lib=static=choscormobile_luau_engine");
    if machine == Machine::Phone {
        return Ok(());
    }
    let standard_library = if env::var("CARGO_CFG_TARGET_OS")? == "macos" {
        "c++"
    } else {
        "stdc++"
    };
    println!("cargo::rustc-link-lib={standard_library}");
    Ok(())
}

fn parts() -> impl Iterator<Item = &'static str> {
    COMPILING.into_iter().chain([RUNNING])
}

fn units(output: &Path, machine: Machine) -> Result<Vec<Unit>, Box<dyn Error>> {
    let mut units = vec![
        Unit {
            role: Role::Compiling,
            source: COMPILING_OWN.into(),
            object: output.join("compile.o"),
        },
        Unit {
            role: Role::Running,
            source: RUNNING_OWN.into(),
            object: output.join("shim.o"),
        },
    ];
    for part in parts() {
        let role = if part == RUNNING {
            Role::Running
        } else {
            Role::Compiling
        };
        for entry in fs::read_dir(Path::new(ENGINE).join(part).join("src"))? {
            let source = entry?.path();
            let name = source.file_stem().unwrap_or_default().to_string_lossy();
            let is_left_out = NOT_NEEDED.contains(&name.as_ref())
                || (machine == Machine::Phone && NOT_ON_PHONE.contains(&name.as_ref()));
            if is_left_out || source.extension().is_none_or(|ending| ending != "cpp") {
                continue;
            }
            let object = output.join(format!("{part}-{name}.o"));
            units.push(Unit {
                role,
                source,
                object,
            });
        }
    }
    units.sort_by(|first, second| first.object.cmp(&second.object));
    Ok(units)
}

fn compile_all(units: &[Unit], machine: Machine) -> Result<(), Box<dyn Error>> {
    let waiting = Mutex::new(units.iter());
    let next = || waiting.lock().ok().and_then(|mut units| units.next());
    let work = || -> Result<(), String> {
        while let Some(unit) = next() {
            compile(unit, machine).map_err(|error| error.to_string())?;
        }
        Ok(())
    };
    let workers = thread::available_parallelism()?.get();
    thread::scope(|scope| {
        let workers: Vec<_> = (0..workers).map(|_| scope.spawn(work)).collect();
        workers.into_iter().try_for_each(|worker| {
            worker
                .join()
                .unwrap_or_else(|_| Err("a worker stopped".into()))
        })
    })?;
    Ok(())
}

fn compile(unit: &Unit, machine: Machine) -> Result<(), Box<dyn Error>> {
    let has_own_library = machine == Machine::Phone || unit.role == Role::Compiling;
    let mut command = if has_own_library {
        let mut command = Command::new("clang++");
        command.args(["-nostdinc++", "-nostdlibinc", "-fno-threadsafe-statics"]);
        command.args(["-isystem", OWN_LIBRARY]);
        command
    } else {
        Command::new(env::var("CXX").unwrap_or_else(|_| "c++".into()))
    };
    match machine {
        Machine::Phone => command.args([
            "--target=aarch64-unknown-none-elf",
            "-ffreestanding",
            "-ffunction-sections",
            "-fdata-sections",
        ]),
        Machine::ThisComputer => command.args(["-fPIC", "-fstack-protector-strong"]),
    };
    match unit.role {
        Role::Compiling => command.args([
            "-Os",
            "-fignore-exceptions",
            "-fno-asynchronous-unwind-tables",
            "-fno-c++-static-destructors",
            "-fwrapv",
        ]),
        Role::Running => {
            command.args(["-O2", "-fno-exceptions", "-fno-rtti", "-DLUA_USE_LONGJMP=1"])
        }
    };
    command.args(["-std=c++17", "-fno-math-errno", "-fvisibility=hidden", "-c"]);
    for part in parts() {
        command.arg("-isystem");
        command.arg(format!("{ENGINE}/{part}/include"));
    }
    if unit.source.starts_with("src") {
        command.args(["-Wall", "-Wextra", "-Werror"]);
    }
    run(command.arg(&unit.source).arg("-o").arg(&unit.object))
}

fn run(command: &mut Command) -> Result<(), Box<dyn Error>> {
    let status = command
        .status()
        .map_err(|error| format!("{command:?}: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{command:?}: {status}").into())
    }
}
