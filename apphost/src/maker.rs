use std::error::Error;
use std::fs::{self, File, OpenOptions};
use std::io::{Read as _, Write as _};
use std::path::{Path, absolute};

use choscormobile_package::{SECRET_BYTES, Secret, Signed, sign};

const START: &str = "choscormobile secret key 1\n";
const MOST_KEY_BYTES: u64 = 256;

pub fn new_key(file: &Path) -> Result<String, Box<dyn Error>> {
    if is_in_repository(file)? {
        return Err("this folder is part of a git repository, where a secret key could be published by mistake. Choose a place outside it".into());
    }
    let mut secret = [0; SECRET_BYTES];
    File::open("/dev/urandom")?.read_exact(&mut secret)?;
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    only_for_owner(&mut options);
    let mut made = options
        .open(file)
        .map_err(|error| format!("{}: {error}", file.display()))?;
    writeln!(made, "{START}{}", hex(&secret))?;
    made.sync_all()?;
    Ok(hex(&Secret::from_bytes(&secret).maker().bytes()))
}

pub fn read_key(file: &Path) -> Result<Secret, Box<dyn Error>> {
    let mut text = String::new();
    File::open(file)
        .and_then(|opened| opened.take(MOST_KEY_BYTES).read_to_string(&mut text))
        .map_err(|error| format!("{}: {error}", file.display()))?;
    let problem = || format!("{} is not a key made with --new-key", file.display());
    let digits = text.strip_prefix(START).ok_or_else(problem)?.trim_end();
    let mut secret = [0; SECRET_BYTES];
    let (pairs, rest) = digits.as_bytes().as_chunks::<2>();
    if pairs.len() != SECRET_BYTES || !rest.is_empty() {
        return Err(problem().into());
    }
    for (byte, pair) in secret.iter_mut().zip(pairs) {
        let pair = str::from_utf8(pair)?;
        *byte = u8::from_str_radix(pair, 16).map_err(|_| problem())?;
    }
    Ok(Secret::from_bytes(&secret))
}

pub fn sign_file(file: &Path, key: &Path) -> Result<(), Box<dyn Error>> {
    let secret = read_key(key)?;
    let name = file.display();
    let contents = fs::read(file).map_err(|error| format!("{name}: {error}"))?;
    if Signed::open(&contents).is_ok() {
        return Err(format!("{name} is signed already").into());
    }
    fs::write(file, signed(&contents, &secret)?)?;
    Ok(())
}

pub fn signed(contents: &[u8], secret: &Secret) -> Result<Vec<u8>, Box<dyn Error>> {
    Ok(sign(contents, secret).ok_or("this package can't be signed")?)
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;

    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

fn is_in_repository(file: &Path) -> Result<bool, Box<dyn Error>> {
    let folder = absolute(file)?;
    let folder = folder.parent().ok_or("a key needs a file name")?;
    let folder = folder
        .canonicalize()
        .map_err(|error| format!("{}: {error}", folder.display()))?;
    Ok(folder
        .ancestors()
        .any(|folder| folder.join(".git").exists()))
}

#[cfg(unix)]
fn only_for_owner(options: &mut OpenOptions) {
    use std::os::unix::fs::OpenOptionsExt as _;
    options.mode(0o600);
}

#[cfg(not(unix))]
const fn only_for_owner(_: &mut OpenOptions) {}
