use crate::downloads::{self, finish};
use crate::files::Repository;
use crate::{fail_with, lints};
use std::process::Command;

const BARE_METAL: &str = "aarch64-unknown-none-softfloat";
const SETUPS: [&str; 4] = [
    "choscormobile-kernel/encryption",
    "choscormobile-kernel/internet",
    "choscormobile-kernel/storage",
    "choscormobile-kernel/storm",
];
const HOST: &str = "host-tuple";
const OWN_MANIFEST: &str = "tools/check/Cargo.toml";

struct Member {
    name: String,
    bare_metal: bool,
    library: bool,
}

fn cargo(repository: &Repository) -> Command {
    let mut command = Command::new("cargo");
    command
        .current_dir(&repository.root)
        .env("CARGO_TERM_COLOR", "never")
        .env(
            "CARGO_TARGET_DIR",
            std::path::absolute("target/check").unwrap_or_default(),
        );
    command
}

fn in_each_workspace(
    repository: &Repository,
    mut action: impl FnMut(&str, &str) -> Result<(), String>,
) -> Result<(), String> {
    fail_with(
        &repository
            .directories_with("Cargo.lock")
            .into_iter()
            .filter_map(|directory| action(directory, &format!("{directory}Cargo.toml")).err())
            .collect::<Vec<_>>(),
    )
}

fn members(repository: &Repository, workspace: &str) -> Result<Vec<Member>, String> {
    let workspaces = repository.directories_with("Cargo.lock");
    let mut members = Vec::new();
    for directory in repository.directories_with("Cargo.toml") {
        let owner = workspaces
            .iter()
            .filter(|owner| directory.starts_with(**owner))
            .max_by_key(|owner| owner.len());
        if owner != Some(&workspace) {
            continue;
        }
        let manifest = repository.read(&format!("{directory}Cargo.toml"))?;
        let Some((_, package)) = manifest.split_once("[package]") else {
            continue;
        };
        let name = package
            .lines()
            .find_map(|line| line.strip_prefix("name = "))
            .ok_or_else(|| format!("{directory}Cargo.toml: no package name"))?;
        let library = repository.read(&format!("{directory}src/lib.rs"));
        let program = repository.read(&format!("{directory}src/main.rs"));
        members.push(Member {
            name: name.trim_matches('"').to_owned(),
            library: library.is_ok(),
            bare_metal: library
                .or(program)
                .is_ok_and(|text| text.lines().any(|line| line == "#![no_std]")),
        });
    }
    Ok(members)
}

pub fn formatting(repository: &Repository) -> Result<(), String> {
    in_each_workspace(repository, |_, manifest| {
        finish(cargo(repository).args(["fmt", "--all", "--check", "--manifest-path", manifest]))
            .map(drop)
    })
}

pub fn built(repository: &Repository, manifest: &str) -> Result<String, String> {
    finish(cargo(repository).args([
        "tree",
        "--locked",
        "--workspace",
        "--target=all",
        "--edges=normal,build,dev",
        "--prefix=none",
        "--format={p}",
        "--manifest-path",
        manifest,
    ]))
}

pub fn lints(repository: &Repository) -> Result<(), String> {
    in_each_workspace(repository, |workspace, manifest| {
        let members = members(repository, workspace)?;
        let clippy = |chosen: fn(&Member) -> bool, options: &[&str], extra: &[&str]| {
            let packages: Vec<&str> = members
                .iter()
                .filter(|member| chosen(member))
                .flat_map(|member| ["--package", member.name.as_str()])
                .collect();
            if packages.is_empty() {
                return Ok(());
            }
            finish(
                cargo(repository)
                    .args(["clippy", "--quiet", "--locked", "--manifest-path", manifest])
                    .args(packages)
                    .args(options)
                    .arg("--")
                    .args(lints::EVERYWHERE)
                    .args(extra),
            )
            .map(drop)
        };
        clippy(
            |member| member.bare_metal,
            &["--target", BARE_METAL],
            &lints::BARE_METAL,
        )?;
        clippy(
            |member| member.bare_metal,
            &["--target", BARE_METAL, "--all-features"],
            &lints::BARE_METAL,
        )?;
        for setup in SETUPS {
            clippy(
                |member| member.bare_metal,
                &["--target", BARE_METAL, "--features", setup],
                &lints::BARE_METAL,
            )?;
        }
        clippy(
            |member| member.bare_metal && member.library,
            &["--tests", "--target", HOST],
            &lints::TESTS,
        )?;
        clippy(|member| !member.bare_metal, &["--target", HOST], &[])?;
        clippy(
            |member| !member.bare_metal,
            &["--all-targets", "--target", HOST],
            &lints::TESTS,
        )
    })
}

pub fn deny(repository: &Repository) -> Result<(), String> {
    let program = downloads::fetch(&downloads::CARGO_DENY)?;
    let rules = std::path::absolute("deny.toml").map_err(|error| error.to_string())?;
    in_each_workspace(repository, |_, manifest| {
        finish(
            Command::new(&program)
                .current_dir(&repository.root)
                .args([
                    "--color",
                    "never",
                    "--locked",
                    "--log-level",
                    "error",
                    "--manifest-path",
                    manifest,
                    "--config",
                ])
                .arg(&rules)
                .arg("check"),
        )
        .map(drop)
    })
}

pub fn unused(repository: &Repository) -> Result<(), String> {
    let program = downloads::fetch(&downloads::CARGO_SHEAR)?;
    in_each_workspace(repository, |workspace, _| {
        finish(
            Command::new(&program)
                .current_dir(repository.root.join(workspace))
                .args(["--locked", "--deny-warnings", "--color", "never"]),
        )
        .map(drop)
    })
}

pub fn own_tests(repository: &Repository) -> Result<(), String> {
    let output = std::path::absolute(repository.root.join("target/check/own"))
        .map_err(|error| error.to_string())?;
    finish(
        cargo(repository)
            .env("CARGO_TARGET_DIR", output)
            .args(["test", "--quiet", "--locked", "--target", HOST])
            .args(["--manifest-path", OWN_MANIFEST]),
    )
    .map(drop)
}
