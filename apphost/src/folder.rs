use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

use crate::app::{About, Bundle};

const MAIN: &str = "main";
const SHARED: &str = "shared";
const ABOUT: &str = "about.toml";
const DEEPEST_FOLDER: u32 = 8;

pub fn read(path: &Path) -> io::Result<Bundle> {
    let mut bundle = Bundle::default();
    if !path.is_dir() {
        bundle.main = fs::read_to_string(path)?;
        return Ok(bundle);
    }
    collect(path, "", DEEPEST_FOLDER, &mut bundle)?;
    add_shared(&path.join("..").join(SHARED), &mut bundle)?;
    let main = bundle.modules.iter().position(|(name, _)| name == MAIN);
    let main = main.ok_or_else(|| io::Error::other("the folder has no main.luau"))?;
    bundle.main = bundle.modules.swap_remove(main).1;
    let about = path.join(ABOUT);
    if about.exists() {
        let found = read_about(&fs::read_to_string(&about)?);
        let problem = "about.toml needs a name, an icon and a color that the phone allows, and a whole number if it has a version";
        bundle.about = Some(found.ok_or_else(|| io::Error::other(problem))?);
    }
    Ok(bundle)
}

fn read_about(text: &str) -> Option<About> {
    let mut fields = BTreeMap::new();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let (field, value) = line.split_once('=')?;
        let (field, value) = (field.trim(), value.trim());
        let value = if field == "version" {
            value
        } else {
            value.strip_prefix('"')?.strip_suffix('"')?
        };
        fields.insert(field, value);
    }
    let mut field = |name: &str| fields.remove(name);
    let about = About::new(field("name")?, field("icon")?, field("color")?)?;
    let about = match field("vietnamese") {
        Some(name) => about.in_vietnamese(name)?,
        None => about,
    };
    let about = match field("version") {
        Some(version) => about.with_version(version)?,
        None => about,
    };
    fields.is_empty().then_some(about)
}

fn add_shared(shared: &Path, bundle: &mut Bundle) -> io::Result<()> {
    if !shared.is_dir() {
        return Ok(());
    }
    let modules = bundle.modules.iter().map(|(name, _)| name);
    let mut names = modules.chain(bundle.pictures.iter().map(|(name, _)| name));
    if names.any(|name| name.split('/').next() == Some(SHARED)) {
        let problem = "the app has its own 'shared', and so does the folder around it";
        return Err(io::Error::other(problem));
    }
    collect(shared, &format!("{SHARED}/"), DEEPEST_FOLDER - 1, bundle)
}

fn collect(folder: &Path, prefix: &str, depth: u32, bundle: &mut Bundle) -> io::Result<()> {
    let mut entries = fs::read_dir(folder)?.collect::<io::Result<Vec<_>>>()?;
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let path = entry.path();
        let kind = entry.file_type()?;
        let stem = path.file_stem().and_then(|stem| stem.to_str());
        let Some(stem) = stem.filter(|stem| !stem.starts_with('.')) else {
            continue;
        };
        let name = format!("{prefix}{stem}");
        if kind.is_dir() && depth > 0 {
            collect(&path, &format!("{name}/"), depth - 1, bundle)?;
        } else if kind.is_file() {
            match path.extension().and_then(|extension| extension.to_str()) {
                Some("luau") => bundle.modules.push((name, fs::read_to_string(&path)?)),
                Some("png" | "jpg" | "jpeg") => bundle.pictures.push((name, fs::read(&path)?)),
                _ => {}
            }
        }
    }
    Ok(())
}
