use std::error::Error;
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read as _, Write as _};
use std::path::Path;
use std::{array, env};

use choscormobile_startup::{Maker, SECRET_BYTES, Secret, System, sign, trusted};

const SYSTEM_START: u64 = 0x4020_0000;
const ELF_START: [u8; 6] = [0x7F, b'E', b'L', b'F', 2, 1];
const LOADABLE: u64 = 1;
const PROGRAM_HEADER_BYTES: usize = 56;

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<_> = env::args_os().skip(1).collect();
    if let [key, public] = &arguments[..] {
        let maker = read_or_make_key(Path::new(key))?.maker().bytes();
        if fs::read(public).ok().as_deref() != Some(&maker[..]) {
            fs::write(public, maker)?;
        }
        return Ok(());
    }
    let [kernel, age, version, key, public, image] = &arguments[..] else {
        return Err("give KERNEL AGE VERSION SECRET_KEY PUBLIC_KEY IMAGE".into());
    };
    let [age, version] =
        [age, version].map(|number| number.to_str().and_then(|text| text.parse().ok()));
    let (Some(age), Some(version)) = (age, version) else {
        return Err("the age and the version must be numbers".into());
    };
    let secret = read_or_make_key(Path::new(key))?;
    let kernel = fs::read(kernel)?;
    let bytes = flat(&kernel).ok_or("the kernel is not in the expected form")?;
    let system = System {
        age,
        version,
        bytes: &bytes,
    };
    let signed = sign(system, &secret).ok_or("the system can't be signed")?;
    let maker = Maker::from_bytes(&secret.maker().bytes());
    if trusted(&signed, &maker, age) != Ok(system) {
        return Err("the new signature is wrong".into());
    }
    if fs::read(public).ok().as_deref() != Some(&maker.bytes()[..]) {
        fs::write(public, maker.bytes())?;
    }
    fs::write(image, signed)?;
    Ok(())
}

fn read_or_make_key(file: &Path) -> Result<Secret, Box<dyn Error>> {
    let secret: [u8; SECRET_BYTES] = match fs::read(file) {
        Ok(bytes) => bytes
            .try_into()
            .map_err(|_| format!("{} is not a secret key", file.display()))?,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            let mut secret = [0; SECRET_BYTES];
            File::open("/dev/urandom")?.read_exact(&mut secret)?;
            let mut options = OpenOptions::new();
            options.write(true).create_new(true);
            only_for_owner(&mut options);
            options.open(file)?.write_all(&secret)?;
            secret
        }
        Err(error) => return Err(error.into()),
    };
    Ok(Secret::from_bytes(&secret))
}

fn flat(elf: &[u8]) -> Option<Vec<u8>> {
    let number = |at: usize, bytes: usize| {
        let bytes = elf.get(at..at.checked_add(bytes)?)?;
        Some((bytes.iter().rev()).fold(0, |number, byte| number << 8 | u64::from(*byte)))
    };
    let place = |at| usize::try_from(number(at, 8)?).ok();
    if !elf.starts_with(&ELF_START) || number(24, 8)? != SYSTEM_START {
        return None;
    }
    let headers = place(32)?;
    let mut system = Vec::new();
    for index in 0..usize::try_from(number(56, 2)?).ok()? {
        let header = headers.checked_add(index * PROGRAM_HEADER_BYTES)?;
        let [offset, physical, stored] = array::from_fn(|field| [8, 24, 32][field] + header);
        let stored = place(stored)?;
        if number(header, 4)? != LOADABLE || stored == 0 {
            continue;
        }
        let start = usize::try_from(number(physical, 8)?.checked_sub(SYSTEM_START)?).ok()?;
        let offset = place(offset)?;
        if start < system.len() {
            return None;
        }
        system.resize(start, 0);
        system.extend_from_slice(elf.get(offset..offset.checked_add(stored)?)?);
    }
    (!system.is_empty()).then_some(system)
}

#[cfg(unix)]
fn only_for_owner(options: &mut OpenOptions) {
    use std::os::unix::fs::OpenOptionsExt as _;
    options.mode(0o600);
}

#[cfg(not(unix))]
const fn only_for_owner(_: &mut OpenOptions) {}
