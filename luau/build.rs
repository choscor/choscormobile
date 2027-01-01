use core::error::Error;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::thread;

const PARTS: [&str; 5] = ["Ast", "Bytecode", "Common", "Compiler", "VM"];
const ENGINE: &str = "../third_party/luau";
const OWN: [&str; 2] = ["compile", "shim"];
const PHONE_LIBRARY: &str = "../clib/include";
const PHONE_PARTS: [&str; 1] = ["VM"];
const PHONE_OWN: [&str; 1] = ["shim"];
const NOT_ON_PHONE: [&str; 2] = ["lgcdebug", "loslib"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Machine {
    Phone,
    ThisComputer,
}

struct Unit {
    source: PathBuf,
    object: PathBuf,
}

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-changed=src");
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed={PHONE_LIBRARY}");
    println!("cargo::rerun-if-env-changed=CXX");
    println!("cargo::rerun-if-env-changed=CLIPPY_ARGS");
    for part in PARTS {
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

fn units(output: &Path, machine: Machine) -> Result<Vec<Unit>, Box<dyn Error>> {
    let (own, parts): (&[&str], &[&str]) = match machine {
        Machine::Phone => (&PHONE_OWN, &PHONE_PARTS),
        Machine::ThisComputer => (&OWN, &PARTS),
    };
    let mut units: Vec<Unit> = own
        .iter()
        .map(|name| Unit {
            source: format!("src/{name}.cpp").into(),
            object: output.join(format!("{name}.o")),
        })
        .collect();
    for part in parts {
        for entry in fs::read_dir(Path::new(ENGINE).join(part).join("src"))? {
            let source = entry?.path();
            if source
                .extension()
                .is_some_and(|extension| extension == "cpp")
            {
                let name = source.file_stem().unwrap_or_default().to_string_lossy();
                if machine == Machine::Phone && NOT_ON_PHONE.contains(&name.as_ref()) {
                    continue;
                }
                let object = output.join(format!("{part}-{name}.o"));
                units.push(Unit { source, object });
            }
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
    let mut command = match machine {
        Machine::Phone => {
            let mut command = Command::new("clang++");
            command.args(["--target=aarch64-unknown-none-elf", "-ffreestanding"]);
            command.args(["-nostdinc++", "-nostdlibinc", "-fno-threadsafe-statics"]);
            command.args(["-ffunction-sections", "-fdata-sections"]);
            command.arg(format!("-I{PHONE_LIBRARY}"));
            command
        }
        Machine::ThisComputer => {
            let compiler = env::var("CXX").unwrap_or_else(|_| "c++".into());
            let mut command = Command::new(compiler);
            command.args(["-fPIC", "-fstack-protector-strong"]);
            command
        }
    };
    command.args([
        "-std=c++17",
        "-O2",
        "-fno-math-errno",
        "-fvisibility=hidden",
    ]);
    command.args(["-DLUA_USE_LONGJMP=1", "-c"]);
    for part in PARTS {
        command.arg(format!("-I{ENGINE}/{part}/include"));
    }
    if unit.source.starts_with(Path::new(ENGINE).join("VM")) {
        command.args(["-fno-exceptions", "-fno-rtti"]);
    }
    if unit.source.starts_with("src") {
        command.args([
            "-Wall",
            "-Wextra",
            "-Werror",
            "-fno-exceptions",
            "-fno-rtti",
        ]);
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
