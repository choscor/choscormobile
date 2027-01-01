use std::fs;
use std::io;
use std::path::Path;

use crate::app::Bundle;

const MAIN: &str = "main";
const SHARED: &str = "shared";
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
    Ok(bundle)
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
