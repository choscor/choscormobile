mod cargo;
mod comments;
mod dependencies;
mod downloads;
mod files;
mod lints;
mod planted;
mod rust;
mod shell;
mod svg;
mod workflows;
mod yaml;

use files::{Language, Repository};
use std::path::Path;
use std::process::{Command, ExitCode};
use std::thread;
use std::time::Instant;

type Check = fn(&Repository) -> Result<(), String>;

const CHECKS: [(&str, Check); 10] = [
    ("comments and documents", comments_and_documents),
    ("outside crates", dependencies::check),
    ("our own licence", dependencies::own_licence),
    ("workflow safety", workflows::check),
    ("formatting", cargo::formatting),
    ("lints", cargo::lints),
    ("shell scripts", shell_scripts),
    ("vulnerabilities, licences, sources", cargo::deny),
    ("unused dependencies", cargo::unused),
    ("checker's own tests", cargo::own_tests),
];

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let passed = match arguments.as_slice() {
        [] => check_everything(),
        ["planted"] => planted::run(),
        _ => {
            println!("Usage: ./check.sh [planted]\n");
            println!("  (nothing)  Run every check on this checkout");
            println!("  planted    Break every rule in a copy, and fail unless each check notices");
            return ExitCode::from(2);
        }
    };
    if passed {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn check_everything() -> bool {
    let repository = match Repository::open(Path::new(".")) {
        Ok(repository) => repository,
        Err(problem) => {
            println!("{problem}");
            return false;
        }
    };
    let results: Vec<_> = thread::scope(|scope| {
        CHECKS
            .map(|(name, check)| {
                let repository = &repository;
                let running = scope.spawn(move || {
                    let start = Instant::now();
                    (check(repository), start.elapsed())
                });
                (name, running)
            })
            .into_iter()
            .map(|(name, running)| (name, running.join()))
            .collect()
    });
    let mut passed = true;
    for (name, result) in results {
        match result {
            Ok((Ok(()), time)) => println!("ok    {:>5.1}s  {name}", time.as_secs_f32()),
            Ok((Err(problems), time)) => {
                passed = false;
                println!(
                    "FAIL  {:>5.1}s  {name}\n{}\n",
                    time.as_secs_f32(),
                    problems.trim_end()
                );
            }
            Err(_) => {
                passed = false;
                println!("FAIL          {name}: the check itself crashed");
            }
        }
    }
    passed
}

pub fn fail_with(problems: &[String]) -> Result<(), String> {
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}

fn comments_and_documents(repository: &Repository) -> Result<(), String> {
    let mut problems = Vec::new();
    for file in &repository.files {
        let path = repository.root.join(file);
        if path.is_symlink() {
            problems.push(format!("{file}: symbolic links are not allowed"));
            continue;
        }
        if path.is_dir() {
            problems.extend(files::submodule_problem(repository, file));
            continue;
        }
        match repository.language(file) {
            Ok((language, text)) => problems.extend(
                comments::find(language, &text)
                    .into_iter()
                    .map(|found| format!("{file}:{}: {}", found.line, found.kind)),
            ),
            Err(problem) => problems.push(problem),
        }
    }
    fail_with(&problems)
}

fn shell_scripts(repository: &Repository) -> Result<(), String> {
    let scripts: Vec<&String> = repository
        .files
        .iter()
        .filter(|file| {
            repository
                .language(file)
                .is_ok_and(|(language, _)| language == Language::Shell)
        })
        .collect();
    if scripts.is_empty() {
        return Ok(());
    }
    let shellcheck = downloads::fetch(&downloads::SHELLCHECK)?;
    downloads::finish(
        Command::new(shellcheck)
            .current_dir(&repository.root)
            .args(scripts),
    )
    .map(drop)
}
