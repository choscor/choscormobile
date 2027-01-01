use std::fs;
use std::path::{Path, PathBuf};

use choscormobile_apphost::maker::{new_key, read_key, sign_file};
use choscormobile_package::{Distrust, Signed};

fn place(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("choscormobile-{name}-{}", std::process::id()));
    fs::remove_dir_all(&folder).ok();
    fs::create_dir_all(&folder).expect("folder");
    folder
}

#[test]
fn a_new_key_signs_and_is_never_replaced() {
    let folder = place("key");
    let key = folder.join("maker.key");
    let public = new_key(&key).expect("key");
    assert_eq!(public.len(), 64);
    let text = fs::read(&key).expect("text");
    assert!(new_key(&key).is_err());
    assert_eq!(fs::read(&key).expect("text"), text);
    assert_ne!(new_key(&folder.join("other.key")).expect("key"), public);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = fs::metadata(&key).expect("key").permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    let file = folder.join("app.pack");
    fs::write(&file, b"an app").expect("file");
    sign_file(&file, &key).expect("signed");
    let whole = fs::read(&file).expect("file");
    let signed = Signed::open(&whole).expect("signed");
    assert_eq!(signed.contents, b"an app");
    assert_eq!(signed.maker, read_key(&key).expect("key").maker());
    assert!(sign_file(&file, &key).is_err(), "signed twice");
    assert_eq!(fs::read(&file).expect("file"), whole);
    fs::remove_dir_all(folder).expect("clean");
}

#[test]
fn a_key_stays_out_of_a_repository() {
    let folder = place("repository");
    fs::create_dir_all(folder.join(".git")).expect("folder");
    fs::create_dir_all(folder.join("deep/er")).expect("folder");
    for name in ["maker.key", "deep/maker.key", "deep/er/maker.key"] {
        let problem = new_key(&folder.join(name)).expect_err("a repository");
        assert!(problem.to_string().contains("git repository"));
        assert!(!folder.join(name).exists());
    }
    assert!(new_key(Path::new("maker.key")).is_err());
    fs::remove_dir_all(folder).expect("clean");
}

#[test]
fn a_damaged_key_is_refused() {
    let folder = place("damaged");
    let key = folder.join("maker.key");
    new_key(&key).expect("key");
    let text = fs::read_to_string(&key).expect("text");
    let long = format!("{}00\n", text.trim_end());
    let strange = text.replace('\n', "\nx");
    for changed in [
        "",
        "hello",
        text.get(1..).expect("text"),
        text.get(..text.len() - 2).expect("text"),
        &long,
        &strange,
    ] {
        fs::write(&key, changed).expect("file");
        let problem = read_key(&key).err().expect("no key").to_string();
        assert!(problem.contains("--new-key"), "{problem}");
        assert!(!problem.contains(text.lines().nth(1).expect("digits")));
    }
    assert!(Signed::open(b"").is_err_and(|problem| problem == Distrust::Unsigned));
    fs::remove_dir_all(folder).expect("clean");
}
