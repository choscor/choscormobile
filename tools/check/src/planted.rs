use crate::files::Repository;
use crate::{CHECKS, downloads};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{self, Command};
use std::thread;

struct Plant {
    check: &'static str,
    edit: Edit,
    expected: &'static str,
}

enum Edit {
    Write(&'static str, &'static str),
    Append(&'static str, &'static str),
    Crate(&'static str),
}

use Edit::{Append, Crate, Write};

const COMMENTS: &str = "comments and documents";
const LICENCE: &str = "our own licence";
const OUTSIDE: &str = "outside crates";
const WORKFLOWS: &str = "workflow safety";
const LINTS: &str = "lints";
const DENY: &str = "vulnerabilities, licences, sources";
const KERNEL: &str = "kernel/src/main.rs";

const PLANTS: [Plant; 47] = [
    plant(COMMENTS, Append(KERNEL, "// note\n"), "main.rs:"),
    plant(COMMENTS, Append(KERNEL, "/// note\nfn a() {}\n"), "comment"),
    plant(
        COMMENTS,
        Append(KERNEL, "#[doc = \"note\"]\nfn a() {}\n"),
        "explanation",
    ),
    plant(
        COMMENTS,
        Append(KERNEL, "fn a() { unsafe { asm!(\"nop // note\") } }\n"),
        "inline assembly",
    ),
    plant(
        COMMENTS,
        Append("kernel/src/boot.s", "    nop // note\n"),
        "boot.s:",
    ),
    plant(
        COMMENTS,
        Append("kernel/link.ld", "/* note */\n"),
        "link.ld:",
    ),
    plant(
        COMMENTS,
        Append("clib/include/cstddef", "// note\n"),
        "cstddef:",
    ),
    plant(COMMENTS, Append("sim.sh", "true # note\n"), "sim.sh:"),
    plant(COMMENTS, Append("Cargo.toml", "# note\n"), "Cargo.toml:"),
    plant(COMMENTS, Append("Cargo.lock", "# note\n"), "Cargo.lock:"),
    plant(COMMENTS, Append(".gitignore", "# note\n"), ".gitignore:"),
    plant(
        COMMENTS,
        Append("README.md", "<!-- note -->\n"),
        "README.md:",
    ),
    plant(
        COMMENTS,
        Write(".github/workflows/a.yml", "on: push # note\n"),
        "a.yml:1",
    ),
    plant(
        COMMENTS,
        Write("apps/a.luau", "local a = 1 -- note\n"),
        "a.luau:1",
    ),
    plant(
        COMMENTS,
        Write("a/src/a.cpp", "int a; // note\n"),
        "a.cpp:1",
    ),
    plant(
        COMMENTS,
        Write("docs/design.md", "# Design\n"),
        "document not allowed",
    ),
    plant(
        COMMENTS,
        Write("kernel/README.md", "# Kernel\n"),
        "document not allowed",
    ),
    plant(
        COMMENTS,
        Write("notes", "plain words\n"),
        "unknown kind of file",
    ),
    plant(
        COMMENTS,
        Write(".github/images/icon.svg", "<svg><!-- note --></svg>\n"),
        "icon.svg:1: comment",
    ),
    plant(
        COMMENTS,
        Write(".github/images/icon.svg", "<svg><script/></svg>\n"),
        "not a plain shape",
    ),
    plant(
        COMMENTS,
        Write(".github/images/icon.svg", "<svg><image/></svg>\n"),
        "not a plain shape",
    ),
    plant(
        COMMENTS,
        Write(".github/images/icon.svg", "<svg onload='a()'/>\n"),
        "script in a picture",
    ),
    plant(
        COMMENTS,
        Write(
            ".github/images/icon.svg",
            "<svg fill='url(https://a.b/c)'/>\n",
        ),
        "link out of a picture",
    ),
    plant(
        COMMENTS,
        Write(".github/images/other.svg", "<svg/>\n"),
        "picture not allowed",
    ),
    plant(
        COMMENTS,
        Write(
            ".github/images/icon.svg",
            "<svg><metadata>note</metadata></svg>\n",
        ),
        "not a plain shape",
    ),
    plant(
        COMMENTS,
        Write(
            ".github/images/icon.svg",
            "<svg><metadata><c2pa:manifest>a note</c2pa:manifest></metadata></svg>\n",
        ),
        "not a plain shape",
    ),
    plant(
        OUTSIDE,
        Append(
            "Cargo.lock",
            "\n[[package]]\nname = \"itoa\"\nversion = \"0.2.0\"\nsource = \"registry+x\"\n",
        ),
        "not an approved outside crate",
    ),
    plant(
        OUTSIDE,
        Crate("getrandom = \"0.2\""),
        "getrandom is built, but",
    ),
    plant(
        WORKFLOWS,
        Write(
            ".github/workflows/a.yml",
            "on: push\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@v7\n",
        ),
        "pinned",
    ),
    plant("formatting", Append(KERNEL, "fn  a( ) { }\n"), "Diff in"),
    plant(LINTS, Append(KERNEL, "fn unused() {}\n"), "never used"),
    plant(
        LINTS,
        Append(
            KERNEL,
            "pub fn a(b: Option<u8>) -> u8 {\n    b.unwrap()\n}\n",
        ),
        "unwrap",
    ),
    plant(
        LINTS,
        Append(KERNEL, "pub fn a(b: f32) -> f32 {\n    b * b\n}\n"),
        "floating-point arithmetic",
    ),
    plant(
        LINTS,
        Append(KERNEL, "pub const fn a(b: u64) -> u8 {\n    b as u8\n}\n"),
        "may truncate",
    ),
    plant(
        LINTS,
        Append(KERNEL, "#[allow(dead_code)]\nfn a() {}\n"),
        "#[allow] attribute found",
    ),
    plant(
        LINTS,
        Append(
            KERNEL,
            "pub unsafe fn a(b: *const u8) -> u8 {\n    b.read()\n}\n",
        ),
        "call to unsafe function",
    ),
    plant(
        "shell scripts",
        Append("sim.sh", "rm $UNQUOTED\n"),
        "SC2086",
    ),
    plant(
        LICENCE,
        Write("extra/Cargo.toml", "[package]\nname = \"extra\"\n"),
        "extra/Cargo.toml: must contain the line",
    ),
    plant(
        LICENCE,
        Write("extra/Cargo.toml", "[package]\nlicense = \"MIT\"\n"),
        "extra/Cargo.toml: must contain the line",
    ),
    plant(DENY, Crate("gmp-mpfr-sys = \"=1.6.4\""), "LGPL-3.0"),
    plant(DENY, Crate("time = \"=0.1.42\""), "RUSTSEC-2020-0071"),
    plant(
        DENY,
        Crate("option-ext = \"=0.2.0\""),
        "license is not explicitly allowed",
    ),
    plant(
        DENY,
        Crate("itoa = \"=1.0.14\"\nitoa-old = { package = \"itoa\", version = \"=0.4.8\" }"),
        "duplicate entries",
    ),
    plant(DENY, Crate("itoa = \"*\""), "wildcard"),
    plant(
        DENY,
        Crate("itoa = { git = \"https://github.com/dtolnay/itoa\", tag = \"1.0.14\" }"),
        "source-not-allowed",
    ),
    plant(
        "unused dependencies",
        Crate("itoa = \"=1.0.14\""),
        "unused dependency",
    ),
    plant(
        "checker's own tests",
        Append(
            "tools/check/src/shell.rs",
            "\n#[test]\nfn fails() {\n    unreachable!();\n}\n",
        ),
        "FAILED",
    ),
];

const fn plant(check: &'static str, edit: Edit, expected: &'static str) -> Plant {
    Plant {
        check,
        edit,
        expected,
    }
}

const WORKERS: usize = 4;

pub fn run() -> bool {
    match run_in(&std::env::temp_dir().join(format!("planted-{}", process::id()))) {
        Ok(passed) => passed,
        Err(problem) => {
            println!("{problem}");
            false
        }
    }
}

fn run_in(scratch: &Path) -> Result<bool, String> {
    let original = Repository::open(Path::new("."))?;
    let clean = copy(&original, &scratch.join("clean"))?;
    for (name, check) in CHECKS {
        check(&clean)
            .map_err(|problems| format!("{name} fails before anything is planted:\n{problems}"))?;
    }
    let numbered: Vec<(usize, &Plant)> = PLANTS.iter().enumerate().collect();
    let missed: Vec<String> = thread::scope(|scope| {
        let workers: Vec<_> = numbered
            .chunks(PLANTS.len().div_ceil(WORKERS))
            .map(|chunk| {
                let original = &original;
                scope.spawn(move || {
                    chunk
                        .iter()
                        .filter_map(|(number, plant)| {
                            notice(original, &scratch.join(number.to_string()), plant).err()
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| {
                worker
                    .join()
                    .unwrap_or_else(|_| vec!["a worker crashed".to_owned()])
            })
            .collect()
    });
    fs::remove_dir_all(scratch).map_err(|error| error.to_string())?;
    for problem in &missed {
        println!("MISSED  {problem}\n");
    }
    println!(
        "{} of {} planted violations were caught",
        PLANTS.len() - missed.len(),
        PLANTS.len()
    );
    Ok(missed.is_empty())
}

fn copy(original: &Repository, to: &Path) -> Result<Repository, String> {
    for file in &original.files {
        let from = original.root.join(file);
        if from.is_file() {
            let target = prepared(to, file)?;
            fs::copy(from, target).map_err(|error| format!("{file}: {error}"))?;
        }
    }
    downloads::finish(
        Command::new("git")
            .args(["init", "--quiet"])
            .current_dir(to),
    )?;
    Repository::open(to)
}

fn prepared(root: &Path, file: &str) -> Result<PathBuf, String> {
    let path = root.join(file);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    Ok(path)
}

fn notice(original: &Repository, scratch: &Path, plant: &Plant) -> Result<(), String> {
    let describe = |text: &str| format!("{}, {}: {text}", plant.check, plant.expected);
    let copied = copy(original, scratch)?;
    apply(&copied, &plant.edit)?;
    let planted = Repository::open(scratch)?;
    let (_, check) = CHECKS
        .iter()
        .find(|(name, _)| *name == plant.check)
        .ok_or_else(|| describe("no such check"))?;
    match check(&planted) {
        Ok(()) => Err(describe("the check passed")),
        Err(problems) if problems.contains(plant.expected) => Ok(()),
        Err(problems) => Err(describe(&format!("failed for another reason:\n{problems}"))),
    }
}

fn apply(repository: &Repository, edit: &Edit) -> Result<(), String> {
    let write = |file: &str, text: &str| {
        fs::write(prepared(&repository.root, file)?, text).map_err(|error| error.to_string())
    };
    match edit {
        Write(file, text) => write(file, text),
        Append(file, text) => write(file, &format!("{}{text}", repository.read(file)?)),
        Crate(dependencies) => {
            write(
                "planted/Cargo.toml",
                &format!(
                    "[package]\nname = \"planted\"\nversion = \"0.0.0\"\nedition = \"2024\"\npublish = false\n\n[workspace]\n\n[dependencies]\n{dependencies}\n"
                ),
            )?;
            write("planted/src/lib.rs", "#![no_std]\n")?;
            downloads::finish(
                Command::new("cargo")
                    .args(["generate-lockfile", "--manifest-path"])
                    .arg(repository.root.join("planted/Cargo.toml")),
            )
            .map(drop)
        }
    }
}
