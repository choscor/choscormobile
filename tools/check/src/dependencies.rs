use crate::cargo;
use crate::files::Repository;
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Encryption,
    NetworkProtocol,
    NeverBuilt,
}

const APPROVED: [(&str, Purpose); 97] = [
    ("aead", Purpose::Encryption),
    ("aes", Purpose::Encryption),
    ("aes-gcm", Purpose::Encryption),
    ("argon2", Purpose::Encryption),
    ("autocfg", Purpose::Encryption),
    ("base16ct", Purpose::Encryption),
    ("base64ct", Purpose::Encryption),
    ("blake2", Purpose::Encryption),
    ("block-buffer", Purpose::Encryption),
    ("cc", Purpose::NeverBuilt),
    ("cfg-if", Purpose::Encryption),
    ("chacha20", Purpose::Encryption),
    ("chacha20poly1305", Purpose::Encryption),
    ("cipher", Purpose::Encryption),
    ("cmov", Purpose::Encryption),
    ("const-oid", Purpose::Encryption),
    ("cpubits", Purpose::Encryption),
    ("cpufeatures", Purpose::Encryption),
    ("crypto-bigint", Purpose::Encryption),
    ("crypto-common", Purpose::Encryption),
    ("crypto-primes", Purpose::Encryption),
    ("ctr", Purpose::Encryption),
    ("ctutils", Purpose::Encryption),
    ("curve25519-dalek", Purpose::Encryption),
    ("curve25519-dalek-derive", Purpose::Encryption),
    ("der", Purpose::Encryption),
    ("digest", Purpose::Encryption),
    ("ecdsa", Purpose::Encryption),
    ("ed25519", Purpose::Encryption),
    ("ed25519-dalek", Purpose::Encryption),
    ("elliptic-curve", Purpose::Encryption),
    ("ff", Purpose::Encryption),
    ("fiat-crypto", Purpose::Encryption),
    ("find-msvc-tools", Purpose::NeverBuilt),
    ("getrandom", Purpose::NeverBuilt),
    ("ghash", Purpose::Encryption),
    ("group", Purpose::Encryption),
    ("hkdf", Purpose::Encryption),
    ("hmac", Purpose::Encryption),
    ("hybrid-array", Purpose::Encryption),
    ("inout", Purpose::Encryption),
    ("keccak", Purpose::Encryption),
    ("kem", Purpose::Encryption),
    ("libc", Purpose::Encryption),
    ("ml-kem", Purpose::Encryption),
    ("module-lattice", Purpose::Encryption),
    ("num-traits", Purpose::Encryption),
    ("once_cell", Purpose::Encryption),
    ("p256", Purpose::Encryption),
    ("p384", Purpose::Encryption),
    ("poly1305", Purpose::Encryption),
    ("polyval", Purpose::Encryption),
    ("primefield", Purpose::Encryption),
    ("primeorder", Purpose::Encryption),
    ("proc-macro2", Purpose::Encryption),
    ("quote", Purpose::Encryption),
    ("rand_core", Purpose::Encryption),
    ("rfc6979", Purpose::Encryption),
    ("ring", Purpose::NeverBuilt),
    ("rsa", Purpose::Encryption),
    ("rustc_version", Purpose::Encryption),
    ("rustls", Purpose::NetworkProtocol),
    ("rustls-pki-types", Purpose::NetworkProtocol),
    ("rustls-webpki", Purpose::NetworkProtocol),
    ("sec1", Purpose::Encryption),
    ("semver", Purpose::Encryption),
    ("serde", Purpose::NeverBuilt),
    ("serde_core", Purpose::NeverBuilt),
    ("serde_derive", Purpose::NeverBuilt),
    ("serdect", Purpose::NeverBuilt),
    ("sha2", Purpose::Encryption),
    ("sha3", Purpose::Encryption),
    ("shake", Purpose::Encryption),
    ("shlex", Purpose::NeverBuilt),
    ("signature", Purpose::Encryption),
    ("sponge-cursor", Purpose::Encryption),
    ("subtle", Purpose::Encryption),
    ("syn", Purpose::Encryption),
    ("typenum", Purpose::Encryption),
    ("unicode-ident", Purpose::Encryption),
    ("universal-hash", Purpose::Encryption),
    ("untrusted", Purpose::NetworkProtocol),
    ("wasi", Purpose::NeverBuilt),
    ("webpki-roots", Purpose::NetworkProtocol),
    ("windows-sys", Purpose::NeverBuilt),
    ("windows-targets", Purpose::NeverBuilt),
    ("windows_aarch64_gnullvm", Purpose::NeverBuilt),
    ("windows_aarch64_msvc", Purpose::NeverBuilt),
    ("windows_i686_gnu", Purpose::NeverBuilt),
    ("windows_i686_gnullvm", Purpose::NeverBuilt),
    ("windows_i686_msvc", Purpose::NeverBuilt),
    ("windows_x86_64_gnu", Purpose::NeverBuilt),
    ("windows_x86_64_gnullvm", Purpose::NeverBuilt),
    ("windows_x86_64_msvc", Purpose::NeverBuilt),
    ("wnaf", Purpose::Encryption),
    ("x25519-dalek", Purpose::Encryption),
    ("zeroize", Purpose::Encryption),
];
const OUR_LICENCE: &str = "license = \"Apache-2.0\"";
const KERNEL_CRATES: [&str; 2] = ["choscormobile-kernel", "choscormobile-kcore"];

#[derive(Debug, Default)]
struct Package {
    name: String,
    version: String,
    outside: bool,
    dependencies: Vec<String>,
}

pub fn check(repository: &Repository) -> Result<(), String> {
    let mut problems = Vec::new();
    let mut kernel_seen = false;
    for directory in repository.directories_with("Cargo.lock") {
        let lock = format!("{directory}Cargo.lock");
        let packages = parse(&repository.read(&lock)?);
        kernel_seen |= packages
            .iter()
            .any(|package| package.name == "choscormobile-kernel");
        problems.extend(problems_in(&lock, &packages, &APPROVED));
        let is_named = |(name, purpose): &&(&str, Purpose)| {
            *purpose == Purpose::NeverBuilt && packages.iter().any(|package| package.name == *name)
        };
        if problems.is_empty() && APPROVED.iter().any(|approved| is_named(&approved)) {
            let built = cargo::built(repository, &format!("{directory}Cargo.toml"))?;
            problems.extend(built_by_mistake(&lock, &built, &APPROVED));
        }
    }
    if !kernel_seen {
        problems.push("no Cargo.lock contains the kernel crate, so its dependencies cannot be checked. Update KERNEL_CRATES in tools/check/src/dependencies.rs".to_owned());
    }
    crate::fail_with(&problems)
}

pub fn own_licence(repository: &Repository) -> Result<(), String> {
    let mut problems = Vec::new();
    for directory in repository.directories_with("Cargo.toml") {
        let file = format!("{directory}Cargo.toml");
        let manifest = repository.read(&file)?;
        if !manifest.lines().any(|line| line == "[package]") {
            continue;
        }
        if !manifest.lines().any(|line| line == OUR_LICENCE) {
            problems.push(format!("{file}: must contain the line {OUR_LICENCE}"));
        }
    }
    crate::fail_with(&problems)
}

fn problems_in(lock: &str, packages: &[Package], approved: &[(&str, Purpose)]) -> Vec<String> {
    let kernel = reachable_from_kernel(packages);
    packages
        .iter()
        .filter(|package| package.outside)
        .filter_map(|package| {
            let Package { name, version, .. } = package;
            if kernel.contains(&(name, version)) {
                Some(format!(
                    "{lock}: {name} {version} is an outside crate inside the kernel. The kernel uses only our own code"
                ))
            } else if approved.iter().any(|(known, _)| known == name) {
                None
            } else {
                Some(format!(
                    "{lock}: {name} {version} is not an approved outside crate. Only {:?} and {:?} crates may be approved, in tools/check/src/dependencies.rs",
                    Purpose::Encryption,
                    Purpose::NetworkProtocol
                ))
            }
        })
        .collect()
}

fn built_by_mistake(lock: &str, built: &str, approved: &[(&str, Purpose)]) -> Vec<String> {
    let built: BTreeSet<&str> = built
        .lines()
        .filter_map(|line| line.split(' ').next())
        .collect();
    approved
        .iter()
        .filter(|(name, purpose)| *purpose == Purpose::NeverBuilt && built.contains(name))
        .map(|(name, _)| {
            format!(
                "{lock}: {name} is built, but tools/check/src/dependencies.rs approves it only as a crate that is named and never built"
            )
        })
        .collect()
}

fn reachable_from_kernel(packages: &[Package]) -> BTreeSet<(&str, &str)> {
    let mut reached = BTreeSet::new();
    let mut waiting: Vec<&Package> = packages
        .iter()
        .filter(|package| KERNEL_CRATES.contains(&package.name.as_str()))
        .collect();
    while let Some(package) = waiting.pop() {
        if reached.insert((package.name.as_str(), package.version.as_str())) {
            waiting.extend(package.dependencies.iter().flat_map(|dependency| {
                let mut parts = dependency.split(' ');
                let name = parts.next().unwrap_or_default();
                let version = parts.next();
                packages.iter().filter(move |candidate| {
                    candidate.name == name
                        && version.is_none_or(|version| candidate.version == version)
                })
            }));
        }
    }
    reached
}

fn parse(lock: &str) -> Vec<Package> {
    lock.split("[[package]]")
        .skip(1)
        .map(|block| {
            let mut package = Package::default();
            for line in block.lines() {
                match line.split_once(" = ") {
                    Some(("name", value)) => unquote(value).clone_into(&mut package.name),
                    Some(("version", value)) => unquote(value).clone_into(&mut package.version),
                    Some(("source", _)) => package.outside = true,
                    None if line.starts_with(" \"") => {
                        package.dependencies.push(unquote(line).to_owned());
                    }
                    _ => {}
                }
            }
            package
        })
        .collect()
}

fn unquote(value: &str) -> &str {
    value.trim().trim_end_matches(',').trim_matches('"')
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOCK: &str = r#"
version = 4

[[package]]
name = "cipher"
version = "1.0.0"
source = "registry+https://github.com/rust-lang/crates.io-index"

[[package]]
name = "helper"
version = "0.0.0"
dependencies = [
 "cipher 1.0.0",
]

[[package]]
name = "choscormobile-kernel"
version = "0.0.0"
dependencies = [
 "helper",
]
"#;

    #[test]
    fn approval_does_not_let_an_outside_crate_into_the_kernel() {
        let packages = parse(LOCK);
        let problems = problems_in("Cargo.lock", &packages, &[("cipher", Purpose::Encryption)]);
        assert_eq!(problems.len(), 1);
        assert!(problems.concat().contains("inside the kernel"));
    }

    #[test]
    fn outside_the_kernel_only_approved_crates_pass() {
        let packages = parse(&LOCK.replace("\"choscormobile-kernel\"", "\"browser\""));
        assert!(
            problems_in("Cargo.lock", &packages, &[])
                .concat()
                .contains("not an approved")
        );
        assert_eq!(
            problems_in("Cargo.lock", &packages, &[("cipher", Purpose::Encryption)]),
            Vec::<String>::new()
        );
    }
}
