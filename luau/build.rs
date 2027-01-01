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

struct Unit {
    source: PathBuf,
    object: PathBuf,
}

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-changed=src");
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-env-changed=CXX");
    println!("cargo::rerun-if-env-changed=CLIPPY_ARGS");
    for part in PARTS {
        println!("cargo::rerun-if-changed={ENGINE}/{part}");
    }
    let only_linting = env::var_os("CLIPPY_ARGS").is_some();
    if only_linting || env::var("CARGO_CFG_TARGET_OS")? == "none" {
        return Ok(());
    }
    if env::var("HOST")? != env::var("TARGET")? {
        return Err("the Luau engine can only be built for this computer".into());
    }
    if !Path::new(ENGINE).join("VM").exists() {
        return Err("Luau is missing: run git submodule update --init --depth 1".into());
    }

    let output = PathBuf::from(env::var("OUT_DIR")?);
    let units = units(&output)?;
    compile_all(&units)?;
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
    let standard_library = if env::var("CARGO_CFG_TARGET_OS")? == "macos" {
        "c++"
    } else {
        "stdc++"
    };
    println!("cargo::rustc-link-lib={standard_library}");
    Ok(())
}

fn units(output: &Path) -> Result<Vec<Unit>, Box<dyn Error>> {
    let mut units: Vec<Unit> = OWN
        .iter()
        .map(|name| Unit {
            source: format!("src/{name}.cpp").into(),
            object: output.join(format!("{name}.o")),
        })
        .collect();
    for part in PARTS {
        for entry in fs::read_dir(Path::new(ENGINE).join(part).join("src"))? {
            let source = entry?.path();
            if source
                .extension()
                .is_some_and(|extension| extension == "cpp")
            {
                let name = source.file_stem().unwrap_or_default().to_string_lossy();
                let object = output.join(format!("{part}-{name}.o"));
                units.push(Unit { source, object });
            }
        }
    }
    units.sort_by(|first, second| first.object.cmp(&second.object));
    Ok(units)
}

fn compile_all(units: &[Unit]) -> Result<(), Box<dyn Error>> {
    let waiting = Mutex::new(units.iter());
    let next = || waiting.lock().ok().and_then(|mut units| units.next());
    let work = || -> Result<(), String> {
        while let Some(unit) = next() {
            compile(unit).map_err(|error| error.to_string())?;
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

fn compile(unit: &Unit) -> Result<(), Box<dyn Error>> {
    let compiler = env::var("CXX").unwrap_or_else(|_| "c++".into());
    let mut command = Command::new(compiler);
    command.args([
        "-std=c++17",
        "-O2",
        "-fPIC",
        "-fno-math-errno",
        "-fvisibility=hidden",
    ]);
    command.args(["-fstack-protector-strong", "-DLUA_USE_LONGJMP=1", "-c"]);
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
