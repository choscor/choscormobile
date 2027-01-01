use std::env::consts::{ARCH, OS};
use std::fs;
use std::path::{self, Path, PathBuf};
use std::process::{self, Command};

const TOOLS: &str = "target/check-tools";

pub struct Tool {
    pub name: &'static str,
    version: &'static str,
    builds: &'static [Build],
}

struct Build {
    os: &'static str,
    arch: &'static str,
    url: &'static str,
    sha256: &'static str,
}

const fn build(
    os: &'static str,
    arch: &'static str,
    url: &'static str,
    sha256: &'static str,
) -> Build {
    Build {
        os,
        arch,
        url,
        sha256,
    }
}

pub const CARGO_DENY: Tool = Tool {
    name: "cargo-deny",
    version: "0.22.3",
    builds: &[
        build(
            "linux",
            "x86_64",
            "https://github.com/EmbarkStudios/cargo-deny/releases/download/0.22.3/cargo-deny-0.22.3-x86_64-unknown-linux-musl.tar.gz",
            "f035cdae94653ba549241b4ef9e442b35649e9f7f5c1ee462381571763a9ff8c",
        ),
        build(
            "linux",
            "aarch64",
            "https://github.com/EmbarkStudios/cargo-deny/releases/download/0.22.3/cargo-deny-0.22.3-aarch64-unknown-linux-musl.tar.gz",
            "7058ed596d0c395c793f8b9da2a5f9c1701bcf80988bead0e3774b30fc15b68d",
        ),
        build(
            "macos",
            "aarch64",
            "https://github.com/EmbarkStudios/cargo-deny/releases/download/0.22.3/cargo-deny-0.22.3-aarch64-apple-darwin.tar.gz",
            "be9bf38764d7b87998a27cd1897e507161bd6ac18fca12609cb292b6853ba4c9",
        ),
    ],
};

pub const CARGO_SHEAR: Tool = Tool {
    name: "cargo-shear",
    version: "1.14.1",
    builds: &[
        build(
            "linux",
            "x86_64",
            "https://github.com/Boshen/cargo-shear/releases/download/v1.14.1/cargo-shear-x86_64-unknown-linux-musl.tar.gz",
            "7b4cec5ec12e22717670721ace1edbd97a65cb9e08864466d292a3009bb85d1a",
        ),
        build(
            "linux",
            "aarch64",
            "https://github.com/Boshen/cargo-shear/releases/download/v1.14.1/cargo-shear-aarch64-unknown-linux-musl.tar.gz",
            "7b8c61cca4f2628cbc847ba4dfda37924b8dd2dba8ba19fe4107797f87e6b3ea",
        ),
        build(
            "macos",
            "aarch64",
            "https://github.com/Boshen/cargo-shear/releases/download/v1.14.1/cargo-shear-aarch64-apple-darwin.tar.gz",
            "925a8e005a4966ce1e3f63d70743dbc68dd16e3369eea9aa91cfcb3ba61727cf",
        ),
    ],
};

pub const SHELLCHECK: Tool = Tool {
    name: "shellcheck",
    version: "0.12.0",
    builds: &[
        build(
            "linux",
            "x86_64",
            "https://github.com/koalaman/shellcheck/releases/download/v0.12.0/shellcheck-v0.12.0.linux.x86_64.tar.gz",
            "11b3672390576d2dc9d7172d52d51a90f917100b07e0f840a1a96bcc6bc9294e",
        ),
        build(
            "linux",
            "aarch64",
            "https://github.com/koalaman/shellcheck/releases/download/v0.12.0/shellcheck-v0.12.0.linux.aarch64.tar.gz",
            "67c620344c90f87fe229844d537bc45499c9e6bb93efeb136d0ccf05b6f51aed",
        ),
        build(
            "macos",
            "aarch64",
            "https://github.com/koalaman/shellcheck/releases/download/v0.12.0/shellcheck-v0.12.0.darwin.aarch64.tar.gz",
            "c014f7e5f766d68c9ce6f2cd322f8c2b7e531dc7ad7f008b30ec76b6d606a307",
        ),
    ],
};

pub fn fetch(tool: &Tool) -> Result<PathBuf, String> {
    let tools = path::absolute(TOOLS).map_err(|error| error.to_string())?;
    let directory = tools.join(format!("{}-{}", tool.name, tool.version));
    let program = directory.join(tool.name);
    if program.is_file() {
        return Ok(program);
    }
    let build = tool
        .builds
        .iter()
        .find(|build| build.os == OS && build.arch == ARCH)
        .ok_or_else(|| format!("{} has no build for {OS} {ARCH}", tool.name))?;
    let partial = tools.join(format!("{}-{}.partial", tool.name, process::id()));
    fs::create_dir_all(&partial).map_err(|error| error.to_string())?;
    let archive = partial.join("archive.tar.gz");
    finish(
        Command::new("curl")
            .args(["--proto", "=https", "--tlsv1.2", "--retry", "3", "-sSfL"])
            .arg("-o")
            .arg(&archive)
            .arg(build.url),
    )?;
    let actual = sha256(&archive)?;
    if actual != build.sha256 {
        fs::remove_dir_all(&partial).map_err(|error| error.to_string())?;
        return Err(format!(
            "{} has SHA-256 {actual}, expected {}",
            build.url, build.sha256
        ));
    }
    finish(
        Command::new("tar")
            .arg("-xzf")
            .arg(&archive)
            .arg("-C")
            .arg(&partial),
    )?;
    let unpacked = find(&partial, tool.name)
        .ok_or_else(|| format!("{} does not contain {}", build.url, tool.name))?;
    fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    fs::rename(unpacked, &program).map_err(|error| error.to_string())?;
    fs::remove_dir_all(&partial).map_err(|error| error.to_string())?;
    Ok(program)
}

fn find(directory: &Path, name: &str) -> Option<PathBuf> {
    fs::read_dir(directory).ok()?.flatten().find_map(|entry| {
        let path = entry.path();
        if path.is_dir() {
            find(&path, name)
        } else {
            (entry.file_name() == name).then_some(path)
        }
    })
}

fn sha256(file: &Path) -> Result<String, String> {
    let output = if OS == "macos" {
        finish(Command::new("shasum").args(["-a", "256"]).arg(file))?
    } else {
        finish(Command::new("sha256sum").arg(file))?
    };
    Ok(output
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_owned())
}

pub fn finish(command: &mut Command) -> Result<String, String> {
    let output = command
        .output()
        .map_err(|error| format!("cannot run {}: {error}", command.get_program().display()))?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    if output.status.success() {
        Ok(text)
    } else {
        Err(text)
    }
}
