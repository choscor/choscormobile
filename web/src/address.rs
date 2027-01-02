use alloc::format;
use alloc::string::String;
use core::net::Ipv6Addr;

const SCHEME: &str = "https://";
const OPEN_SCHEME: &str = "http://";
const USUAL_PORT: u16 = 443;
const LONGEST: usize = 8192;
const LONGEST_HOST: usize = 253;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    NotEncrypted,
    Malformed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address {
    host: String,
    port: u16,
    path: String,
}

impl Address {
    pub fn read(text: &str) -> Result<Self, Refused> {
        let after = |scheme: &str| {
            let (start, rest) = text.split_at_checked(scheme.len())?;
            start.eq_ignore_ascii_case(scheme).then_some(rest)
        };
        if after(OPEN_SCHEME).is_some() {
            return Err(Refused::NotEncrypted);
        }
        let rest = after(SCHEME)
            .filter(|_| text.len() <= LONGEST)
            .ok_or(Refused::Malformed)?;
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (place, path) = rest.split_at(end);
        let (host, port) = split_port(place).ok_or(Refused::Malformed)?;
        Ok(Self {
            host: read_host(host).ok_or(Refused::Malformed)?,
            port,
            path: read_path(path).ok_or(Refused::Malformed)?,
        })
    }

    pub fn moved_to(&self, target: &str) -> Result<Self, Refused> {
        if let Some(place) = target.strip_prefix("//") {
            return Self::read(&format!("{SCHEME}{place}"));
        }
        let has_scheme = target
            .split_once(':')
            .is_some_and(|(scheme, _)| !scheme.contains(['/', '?', '#']));
        if has_scheme {
            return Self::read(target);
        }
        let (path, _) = self.path.split_once('?').unwrap_or((&self.path, ""));
        let whole = match target.as_bytes().first() {
            None | Some(b'#') => self.path.clone(),
            Some(b'/') => target.into(),
            Some(b'?') => format!("{path}{target}"),
            Some(_) => {
                let (folder, _) = path.rsplit_once('/').unwrap_or_default();
                format!("{folder}/{target}")
            }
        };
        Ok(Self {
            host: self.host.clone(),
            port: self.port,
            path: read_path(&whole).ok_or(Refused::Malformed)?,
        })
    }

    #[must_use]
    pub fn host(&self) -> &str {
        &self.host
    }

    #[must_use]
    pub const fn port(&self) -> u16 {
        self.port
    }

    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    #[must_use]
    pub fn is_same_place(&self, other: &Self) -> bool {
        self.host == other.host && self.port == other.port
    }

    #[must_use]
    pub fn place(&self) -> String {
        let host = if self.host.contains(':') {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        };
        if self.port == USUAL_PORT {
            host
        } else {
            format!("{host}:{}", self.port)
        }
    }

    #[must_use]
    pub fn to_text(&self) -> String {
        format!("{SCHEME}{}{}", self.place(), self.path)
    }
}

fn split_port(place: &str) -> Option<(&str, u16)> {
    let after_host = match place.strip_prefix('[') {
        Some(rest) => place.len() - rest.len() + rest.find(']')? + 1,
        None => place.find(':').unwrap_or(place.len()),
    };
    let (host, port) = place.split_at(after_host);
    if port.is_empty() {
        return Some((host, USUAL_PORT));
    }
    let digits = port.strip_prefix(':')?;
    let is_plain = !digits.is_empty() && digits.bytes().all(|digit| digit.is_ascii_digit());
    let port = digits.parse().ok().filter(|port| is_plain && *port != 0)?;
    Some((host, port))
}

fn read_host(host: &str) -> Option<String> {
    if let Some(inside) = host.strip_prefix('[') {
        let address: Ipv6Addr = inside.strip_suffix(']')?.parse().ok()?;
        return Some(format!("{address}"));
    }
    let is_allowed = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_');
    let is_right = (1..=LONGEST_HOST).contains(&host.len()) && host.bytes().all(is_allowed);
    is_right.then(|| host.to_ascii_lowercase())
}

fn read_path(path: &str) -> Option<String> {
    let (path, _) = path.split_once('#').unwrap_or((path, ""));
    if path.len() > LONGEST || !path.bytes().all(|byte| byte.is_ascii_graphic()) {
        return None;
    }
    Some(if path.starts_with('/') {
        path.into()
    } else {
        format!("/{path}")
    })
}
