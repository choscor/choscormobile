use std::borrow::Cow;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Rust,
    Assembly,
    Cpp,
    LinkerScript,
    Toml,
    CargoLock,
    Yaml,
    Shell,
    Luau,
    Json,
    HashLines,
    Markdown,
    Licence,
    Html,
    Svg,
    Font,
    Packed,
}

pub struct Repository {
    pub root: PathBuf,
    pub files: Vec<String>,
}

const ROOT_DOCUMENTS: [&str; 6] = [
    "README.md",
    "CONTRIBUTING",
    "CONTRIBUTING.md",
    "CLAUDE.md",
    "SECURITY",
    "SECURITY.md",
];
const LICENCE_NAMES: [&str; 4] = ["LICENSE", "LICENCE", "COPYING", "NOTICE"];
const FONT_LICENCE: &str = "OFL.txt";
const PACKED_WORDS: &str = "unpack/src/words.zlib";
const ICON: &str = ".github/images/icon.svg";
const CPP_HEADER: &str = "#pragma once\n";
const CLAUDE_HARNESS: &str = ".claude/";
const LUAU_ENGINE: &str = "third_party/luau";
const LUAU_ENGINE_SOURCE: &str = "https://github.com/luau-lang/luau";

impl Repository {
    pub fn open(root: &Path) -> Result<Self, String> {
        let listing = Command::new("git")
            .args([
                "ls-files",
                "-z",
                "--cached",
                "--others",
                "--exclude-standard",
            ])
            .current_dir(root)
            .output()
            .map_err(|error| format!("cannot run git: {error}"))?;
        if !listing.status.success() {
            return Err(String::from_utf8_lossy(&listing.stderr).into_owned());
        }
        let mut files: Vec<String> = String::from_utf8_lossy(&listing.stdout)
            .split_terminator('\0')
            .filter(|file| root.join(file).symlink_metadata().is_ok())
            .map(str::to_owned)
            .collect();
        files.sort();
        files.dedup();
        Ok(Self {
            root: root.to_path_buf(),
            files,
        })
    }

    pub fn read(&self, file: &str) -> Result<String, String> {
        fs::read_to_string(self.root.join(file)).map_err(|error| format!("{file}: {error}"))
    }

    pub fn language(&self, file: &str) -> Result<(Language, String), String> {
        let bytes = fs::read(self.root.join(file)).map_err(|error| format!("{file}: {error}"))?;
        let text = String::from_utf8_lossy(&bytes);
        let language = language(file, &text)?;
        if matches!(text, Cow::Owned(_)) && !matches!(language, Language::Font | Language::Packed) {
            return Err(format!("{file}: not valid UTF-8 text"));
        }
        Ok((language, text.into_owned()))
    }

    pub fn directories_with(&self, name: &str) -> Vec<&str> {
        self.files
            .iter()
            .filter_map(|file| file.strip_suffix(name))
            .filter(|directory| directory.is_empty() || directory.ends_with('/'))
            .collect()
    }
}

fn language(path: &str, text: &str) -> Result<Language, String> {
    let (directory, name) = path.rsplit_once('/').unwrap_or(("", path));
    let stem = name.split('.').next().unwrap_or_default();
    let is_root = directory.is_empty();
    let extension = name.rsplit_once('.').map(|(_, extension)| extension);
    if is_root && ROOT_DOCUMENTS.contains(&name)
        || path.starts_with(CLAUDE_HARNESS) && extension == Some("md")
    {
        return Ok(Language::Markdown);
    }
    if name == FONT_LICENCE && directory.ends_with("fonts") {
        return Ok(Language::Licence);
    }
    if is_root
        && LICENCE_NAMES
            .iter()
            .any(|licence| stem == *licence || stem.starts_with(&format!("{licence}-")))
    {
        return Ok(Language::Licence);
    }
    match name {
        "Cargo.lock" => return Ok(Language::CargoLock),
        ".gitignore" | ".gitattributes" | ".gitmodules" => return Ok(Language::HashLines),
        _ => {}
    }
    if path == ICON {
        return Ok(Language::Svg);
    }
    if path == PACKED_WORDS {
        return Ok(Language::Packed);
    }
    match extension {
        Some("rs") => Ok(Language::Rust),
        Some("s" | "S") => Ok(Language::Assembly),
        Some("c" | "cc" | "cpp" | "h" | "hpp") => Ok(Language::Cpp),
        Some("ld") => Ok(Language::LinkerScript),
        Some("toml") => Ok(Language::Toml),
        Some("yml" | "yaml") => Ok(Language::Yaml),
        Some("sh") => Ok(Language::Shell),
        Some("luau") => Ok(Language::Luau),
        Some("json" | "luaurc") => Ok(Language::Json),
        Some("html") if directory.ends_with("src") => Ok(Language::Html),
        Some("ttf") if directory.ends_with("fonts") => Ok(Language::Font),
        Some("md" | "txt" | "rst" | "adoc" | "org" | "pdf" | "docx" | "html") => Err(format!(
            "{path}: document not allowed. Allowed at the top level: README.md, CONTRIBUTING, CLAUDE.md, SECURITY and licence files; and Markdown under {CLAUDE_HARNESS}"
        )),
        Some("svg" | "png" | "jpg" | "jpeg" | "gif" | "webp" | "ico") => {
            Err(format!("{path}: picture not allowed. Only {ICON} is"))
        }
        None if text.lines().next().is_some_and(is_shell_shebang) => Ok(Language::Shell),
        None if text.starts_with(CPP_HEADER) => Ok(Language::Cpp),
        _ => Err(format!(
            "{path}: unknown kind of file, so its comments cannot be checked. Teach tools/check/src/files.rs about it first"
        )),
    }
}

fn is_shell_shebang(line: &str) -> bool {
    line.starts_with("#!")
        && ["/bash", " bash", "/sh", " sh"]
            .iter()
            .any(|end| line.ends_with(end))
}

pub fn submodule_problem(repository: &Repository, path: &str) -> Option<String> {
    let modules = repository.read(".gitmodules").unwrap_or_default();
    let sources: Vec<&str> = modules
        .lines()
        .filter_map(|line| line.trim().strip_prefix("url = "))
        .map(|source| source.trim_end_matches(".git"))
        .collect();
    (path != LUAU_ENGINE || sources != [LUAU_ENGINE_SOURCE]).then(|| {
        format!(
            "{path}: outside source code not allowed. Only {LUAU_ENGINE} from {LUAU_ENGINE_SOURCE} is approved"
        )
    })
}
