use alloc::format;
use alloc::string::{String, ToString as _};
use alloc::vec::Vec;
use core::net::{Ipv4Addr, Ipv6Addr};

use choscormobile_script::composed;

const IN_FRAGMENT: &str = " \"<>`";
const IN_QUERY: &str = " \"#<>";
const IN_WEB_QUERY: &str = " \"#<>'";
const IN_PATH: &str = " \"#<>?^`{}";
const IN_USER: &str = " \"#<>?^`{}/:;=@[\\]|";
const NEVER_IN_HOST: &str = "\0\t\n\r #/:<>?@[\\]^|";

fn scheme(text: &str) -> Option<(&str, &str)> {
    let (scheme, rest) = text.split_once(':')?;
    let mut letters = scheme.chars();
    let starts = letters
        .next()
        .is_some_and(|letter| letter.is_ascii_alphabetic());
    let goes_on =
        letters.all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '+' | '-' | '.'));
    (starts && goes_on).then_some((scheme, rest))
}

fn parts(text: &str) -> (&str, &str, &str) {
    let (text, fragment) = text
        .find('#')
        .and_then(|place| text.split_at_checked(place))
        .unwrap_or((text, ""));
    let (path, query) = text
        .find('?')
        .and_then(|place| text.split_at_checked(place))
        .unwrap_or((text, ""));
    (path, query, fragment)
}

fn is_web(scheme: &str) -> bool {
    matches!(scheme, "http" | "https" | "ws" | "wss" | "ftp" | "file")
}

const fn is_slash(letter: char, is_web: bool) -> bool {
    letter == '/' || (is_web && letter == '\\')
}

fn encoded(text: &str, refused: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for letter in text.chars() {
        if matches!(letter, ' '..='~') && !refused.contains(letter) {
            out.push(letter);
            continue;
        }
        let mut bytes = [0; 4];
        for byte in letter.encode_utf8(&mut bytes).bytes() {
            let digit = |half: u8| char::from_digit(u32::from(half), 16).unwrap_or('0');
            out.push('%');
            out.push(digit(byte >> 4).to_ascii_uppercase());
            out.push(digit(byte & 15).to_ascii_uppercase());
        }
    }
    out
}

fn tidy(start: &str, rest: &str, is_web: bool) -> String {
    let mut kept: Vec<String> = start.split('/').skip(1).map(String::from).collect();
    let mut pieces = rest.split(|letter| is_slash(letter, is_web)).peekable();
    while let Some(piece) = pieces.next() {
        let is_last = pieces.peek().is_none();
        match piece.to_ascii_lowercase().replace("%2e", ".").as_str() {
            "." | ".." if is_last => {
                if piece.len() != 1 && !piece.eq_ignore_ascii_case("%2e") {
                    kept.pop();
                }
                kept.push(String::new());
            }
            "." => {}
            ".." => {
                kept.pop();
            }
            _ => kept.push(encoded(piece, IN_PATH)),
        }
    }
    format!("/{}", kept.join("/"))
}

fn number(text: &str) -> Option<u64> {
    let (digits, base) = match text.as_bytes() {
        [] => return None,
        [b'0', b'x' | b'X', ..] => (text.get(2..)?, 16),
        [b'0', _, ..] => (text.get(1..)?, 8),
        _ => (text, 10),
    };
    if digits.is_empty() {
        return Some(0);
    }
    if !digits.chars().all(|digit| digit.is_digit(base)) {
        return None;
    }
    Some(u64::from_str_radix(digits, base).unwrap_or(u64::MAX))
}

fn four_numbers(host: &str) -> Option<String> {
    let pieces: Vec<&str> = host.strip_suffix('.').unwrap_or(host).split('.').collect();
    let (last, first) = pieces.split_last()?;
    let last = number(last)?;
    let mut whole: u64 = 0;
    for piece in first {
        whole = (whole << 8) | number(piece).filter(|piece| *piece < 256)?;
    }
    let left = 4_u32.checked_sub(u32::try_from(first.len()).ok()?)?;
    let room = 1_u64.checked_shl(left * 8)?;
    let whole = (last < room && left > 0).then(|| whole * room + last)?;
    Some(Ipv4Addr::from(u32::try_from(whole).ok()?).to_string())
}

fn eight_numbers(text: &str) -> Option<String> {
    let address: Ipv6Addr = text.parse().ok()?;
    let [.., high, low] = address.segments();
    Some(if address.to_ipv4_mapped().is_some() {
        format!("[::ffff:{high:x}:{low:x}]")
    } else {
        format!("[{address}]")
    })
}

fn in_ascii(label: &str) -> Option<String> {
    if label.is_ascii() {
        return Some(label.into());
    }
    let letters: Vec<u32> = label.chars().map(u32::from).collect();
    let mut out: String = label.chars().filter(char::is_ascii).collect();
    let plain = u32::try_from(out.len()).ok()?;
    if plain > 0 {
        out.push('-');
    }
    let (mut from, mut delta, mut bias, mut done) = (128_u32, 0_u32, 72_u32, plain);
    while (done as usize) < letters.len() {
        let next = *letters.iter().filter(|letter| **letter >= from).min()?;
        delta = delta.checked_add((next - from).checked_mul(done + 1)?)?;
        from = next;
        for letter in &letters {
            if *letter < from {
                delta = delta.checked_add(1)?;
            }
            if *letter != from {
                continue;
            }
            let mut rest = delta;
            let mut step = 36;
            loop {
                let least = step.clamp(bias + 1, bias + 26) - bias;
                let digit = if rest < least {
                    rest
                } else {
                    least + (rest - least) % (36 - least)
                };
                out.push(char::from_digit((digit + 10) % 36, 36)?);
                if rest < least {
                    break;
                }
                rest = (rest - least) / (36 - least);
                step += 36;
            }
            delta = if done == plain {
                delta / 700
            } else {
                delta / 2
            };
            delta += delta / (done + 1);
            bias = 0;
            while delta > 455 {
                delta /= 35;
                bias += 36;
            }
            bias += 36 * delta / (delta + 38);
            delta = 0;
            done += 1;
        }
        delta += 1;
        from += 1;
    }
    Some(format!("xn--{out}"))
}

fn host_in(text: &str, is_web: bool) -> Option<String> {
    if let Some(inside) = text.strip_prefix('[') {
        return eight_numbers(inside.strip_suffix(']')?);
    }
    if !is_web {
        return (!text.contains(|letter| NEVER_IN_HOST.contains(letter)))
            .then(|| encoded(text, ""));
    }
    let mut host = String::new();
    for letter in plain(text).chars() {
        match letter {
            '\u{ad}' | '\u{200b}' | '\u{2060}' | '\u{feff}' => {}
            '\u{ffff}' | '\u{fffd}' | '\u{1160}' | '\u{3164}' | '\u{200e}' | '\u{202e}' => {
                return None;
            }
            _ if letter.is_whitespace() || letter.is_control() => return None,
            '\u{3002}' | '\u{ff61}' => host.push('.'),
            '\u{ff01}'..='\u{ff5e}' => {
                let narrow = char::from_u32(u32::from(letter) - 0xFEE0)?;
                host.push(narrow.to_ascii_lowercase());
            }
            _ => host.extend(letter.to_lowercase()),
        }
    }
    let labels: Option<Vec<String>> = composed(&host).split('.').map(in_ascii).collect();
    let host = labels?.join(".");
    let is_wrong =
        |letter: char| letter.is_control() || letter == '%' || NEVER_IN_HOST.contains(letter);
    if host.is_empty() || host.contains(is_wrong) {
        return None;
    }
    let last = host.strip_suffix('.').unwrap_or(&host).rsplit('.').next();
    let ends_in_number = last.is_some_and(|last| {
        number(last).is_some()
            || (!last.is_empty() && last.bytes().all(|byte| byte.is_ascii_digit()))
    });
    if ends_in_number {
        four_numbers(&host)
    } else {
        Some(host)
    }
}

fn split_port(place: &str) -> (&str, Option<&str>) {
    let after = place.rfind(']').unwrap_or(0);
    place
        .get(after..)
        .and_then(|rest| rest.find(':'))
        .and_then(|colon| place.split_at_checked(after + colon))
        .map_or((place, None), |(host, port)| (host, port.get(1..)))
}

#[must_use]
pub fn join(base: &str, target: &str) -> Option<String> {
    let base = Parts::read(base, None);
    Parts::read(target, base.as_ref()).map(|parts| parts.whole())
}

#[must_use]
pub fn rooted(sheet: &str, base: &str) -> String {
    let mut out = String::with_capacity(sheet.len());
    let mut rest = sheet;
    while let Some(place) = find_address(rest) {
        let (before, after) = rest.split_at_checked(place).unwrap_or((rest, ""));
        out.push_str(before);
        let inside = after.trim_start_matches([' ', '\t', '\n']);
        let quote = inside
            .chars()
            .next()
            .filter(|first| matches!(first, '"' | '\''));
        let (address, tail) = match quote {
            Some(quote) => inside
                .strip_prefix(quote)
                .and_then(|inside| inside.split_once(quote))
                .unwrap_or((inside, "")),
            None => inside
                .find(')')
                .and_then(|end| inside.split_at_checked(end))
                .unwrap_or((inside, "")),
        };
        let address = address.trim();
        let whole = if address.starts_with('#') || address.contains('\\') {
            None
        } else {
            join(base, address)
        };
        out.push('"');
        for letter in whole.as_deref().unwrap_or(address).chars() {
            if matches!(letter, '"' | '\n') {
                out.push('\\');
            }
            out.push(letter);
        }
        out.push('"');
        rest = tail;
    }
    out.push_str(rest);
    out
}

fn find_address(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let found = |name: &[u8]| {
        bytes
            .windows(name.len())
            .position(|window| window.eq_ignore_ascii_case(name))
    };
    let plain = found(b"url(").map(|place| place + 4);
    let import = found(b"@import").and_then(|place| {
        let after = bytes.get(place + 7..)?;
        let skipped = after.iter().position(|byte| !byte.is_ascii_whitespace())?;
        matches!(after.get(skipped), Some(b'"' | b'\'')).then_some(place + 7 + skipped)
    });
    match (plain, import) {
        (Some(plain), Some(import)) => Some(plain.min(import)),
        (plain, import) => plain.or(import),
    }
}

#[must_use]
pub fn plain(text: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = text.as_bytes();
    while let Some((first, after)) = rest.split_first() {
        let digit = |place: usize| char::from(*after.get(place)?).to_digit(16);
        if *first == b'%'
            && let (Some(high), Some(low)) = (digit(0), digit(1))
        {
            bytes.extend(u8::try_from(high * 16 + low));
            rest = after.get(2..).unwrap_or_default();
        } else {
            bytes.push(*first);
            rest = after;
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Parts {
    pub scheme: String,
    pub user: String,
    pub host: String,
    pub port: String,
    pub path: String,
    pub query: String,
    pub fragment: String,
    pub has_place: bool,
}

impl Parts {
    #[must_use]
    pub fn of(address: &str) -> Self {
        Self::read(address, None).unwrap_or_default()
    }

    #[must_use]
    pub fn read(text: &str, base: Option<&Self>) -> Option<Self> {
        let text = text.trim_matches(|letter: char| letter <= ' ');
        let text = cleaned(text);
        let (name, rest) = match scheme(&text) {
            Some((name, rest)) => (Some(name.to_ascii_lowercase()), rest),
            None => (None, text.as_str()),
        };
        let (inside, query, fragment) = parts(rest);
        let is_nothing = inside.is_empty() && query.is_empty();
        let mut made = match (name, base) {
            (None, None) => return None,
            (None, Some(base)) if base.is_opaque() && !is_nothing => return None,
            (None, Some(base)) => base.followed(inside, query)?,
            (Some(name), Some(base))
                if name == base.scheme && is_web(&name) && !inside.starts_with("//") =>
            {
                base.followed(inside, query)?
            }
            (Some(scheme), _) => Self::started(scheme, inside, !rest.contains(['?', '#']))?,
        };
        if !query.is_empty() {
            made.query = encoded_query(query, is_web(&made.scheme));
        }
        made.fragment = marked('#', fragment, IN_FRAGMENT);
        Some(made)
    }

    fn started(scheme: String, rest: &str, is_all: bool) -> Option<Self> {
        let mut made = Self {
            scheme,
            ..Self::default()
        };
        let is_web = is_web(&made.scheme);
        if made.scheme == "file" {
            made.has_place = true;
            let slashes = rest.chars().take_while(|letter| is_slash(*letter, true));
            match slashes.take(2).count() {
                2 => made.place_in(rest.get(2..)?)?,
                count => made.path = tidy("", rest.get(count..)?, true),
            }
        } else if is_web {
            made.place_in(rest.trim_start_matches(['/', '\\']))?;
        } else if let Some(rest) = rest.strip_prefix("//") {
            made.place_in(rest)?;
        } else if let Some(rest) = rest.strip_prefix('/') {
            made.path = tidy("", rest, false);
        } else {
            made.path = encoded(rest, "");
            if !is_all && made.path.ends_with(' ') {
                made.path.pop();
                made.path.push_str("%20");
            }
        }
        Some(made)
    }

    fn place_in(&mut self, rest: &str) -> Option<()> {
        let is_web = is_web(&self.scheme);
        let end = rest
            .find(|letter| is_slash(letter, is_web))
            .unwrap_or(rest.len());
        let (place, path) = rest.split_at_checked(end)?;
        self.has_place = true;
        let place = if let Some((user, place)) = place.rsplit_once('@')
            && self.scheme != "file"
        {
            let (name, word) = user.split_once(':').unwrap_or((user, ""));
            self.set_user(name, word);
            (!place.is_empty()).then_some(place)?
        } else {
            place
        };
        let (host, port) = split_port(place);
        if self.scheme == "file" {
            let host = match (host, port) {
                ("", None) => String::new(),
                (host, None) => host_in(host, true)?,
                _ => return None,
            };
            self.host = if host == "localhost" {
                String::new()
            } else {
                host
            };
        } else {
            if host.is_empty() && (is_web || port.is_some()) {
                return None;
            }
            self.host = host_in(host, is_web)?;
            self.port = self.port_in(port.unwrap_or_default())?;
        }
        self.path = match path.get(1..) {
            Some(path) => tidy("", path, is_web),
            None if is_web => "/".into(),
            None => String::new(),
        };
        Some(())
    }

    fn port_in(&self, text: &str) -> Option<String> {
        if text.is_empty() {
            return Some(String::new());
        }
        if !text.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        let port: u16 = text.parse().ok()?;
        let port = port.to_string();
        Some(if port == usual_port(&self.scheme) {
            String::new()
        } else {
            port
        })
    }

    fn set_user(&mut self, name: &str, word: &str) {
        self.user = encoded(name, IN_USER);
        if !word.is_empty() {
            self.user.push(':');
            self.user.push_str(&encoded(word, IN_USER));
        }
    }

    fn followed(&self, rest: &str, query: &str) -> Option<Self> {
        let is_web = is_web(&self.scheme);
        let mut made = self.clone();
        let slashes = rest.chars().take_while(|letter| is_slash(*letter, is_web));
        match slashes.take(2).count() {
            2 => return Self::started(self.scheme.clone(), rest, true),
            1 => made.path = tidy("", rest.get(1..)?, is_web),
            _ if rest.is_empty() => {
                if !query.is_empty() {
                    made.query.clear();
                }
                return Some(made);
            }
            _ => {
                let folder = self.path.rsplit_once('/').map_or("", |(folder, _)| folder);
                made.path = tidy(folder, rest, is_web);
            }
        }
        made.query.clear();
        Some(made)
    }

    fn is_opaque(&self) -> bool {
        !self.has_place && !self.path.starts_with('/')
    }

    #[must_use]
    pub fn place(&self) -> String {
        if self.port.is_empty() {
            self.host.clone()
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }

    #[must_use]
    pub fn origin(&self) -> String {
        match self.scheme.as_str() {
            "http" | "https" | "ws" | "wss" | "ftp" => {
                format!("{}://{}", self.scheme, self.place())
            }
            "blob" => match Self::read(&self.path, None) {
                Some(inner) if matches!(inner.scheme.as_str(), "http" | "https") => inner.origin(),
                _ => "null".into(),
            },
            _ => "null".into(),
        }
    }

    #[must_use]
    pub fn whole(&self) -> String {
        let place = if self.has_place {
            let at = if self.user.is_empty() { "" } else { "@" };
            format!("//{}{at}{}", self.user, self.place())
        } else if self.path.starts_with("//") {
            "/.".into()
        } else {
            String::new()
        };
        let Self {
            scheme,
            path,
            query,
            fragment,
            ..
        } = self;
        format!("{scheme}:{place}{path}{query}{fragment}")
    }

    #[must_use]
    pub fn part(&self, name: &str) -> String {
        let shown = |text: &str| {
            if text.len() > 1 {
                String::from(text)
            } else {
                String::new()
            }
        };
        let (user, word) = self.user.split_once(':').unwrap_or((&self.user, ""));
        match name {
            "protocol" => format!("{}:", self.scheme),
            "host" => self.place(),
            "hostname" => self.host.clone(),
            "port" => self.port.clone(),
            "pathname" => self.path.clone(),
            "search" => shown(&self.query),
            "hash" => shown(&self.fragment),
            "origin" => self.origin(),
            "username" => user.into(),
            "password" => word.into(),
            _ => self.whole(),
        }
    }

    pub fn set_part(&mut self, name: &str, value: &str) {
        let given = value;
        let value = cleaned(given);
        let value = value.as_str();
        let is_web = is_web(&self.scheme);
        let may_sign_in = !self.host.is_empty() && self.scheme != "file";
        let (user, word) = self.user.split_once(':').unwrap_or((&self.user, ""));
        let (user, word) = (String::from(user), String::from(word));
        match name {
            "protocol" => self.set_scheme(value),
            "username" if may_sign_in => {
                self.set_user(given, "");
                if !word.is_empty() {
                    self.user = format!("{}:{word}", self.user);
                }
            }
            "password" if may_sign_in => {
                self.set_user("", given);
                self.user.insert_str(0, &user);
            }
            "host" | "hostname" if !self.is_opaque() => {
                let end = value
                    .find(|letter| is_slash(letter, is_web) || matches!(letter, '?' | '#'))
                    .unwrap_or(value.len());
                let (host, port) = split_port(value.get(..end).unwrap_or_default());
                self.set_host(host, port, name == "host");
            }
            "port" if may_sign_in => self.set_port(value),
            "pathname" if !self.is_opaque() => {
                let rest = value
                    .strip_prefix(|letter| is_slash(letter, is_web))
                    .unwrap_or(value);
                self.path = if value.is_empty() && !is_web && self.has_place {
                    String::new()
                } else {
                    tidy("", rest, is_web)
                };
            }
            "search" => {
                self.query = if value.is_empty() {
                    String::new()
                } else {
                    let value = value.strip_prefix('?').unwrap_or(value);
                    encoded_query(&format!("?{value}"), is_web)
                };
            }
            "hash" => {
                self.fragment = if value.is_empty() {
                    String::new()
                } else {
                    let value = value.strip_prefix('#').unwrap_or(value);
                    marked('#', &format!("#{value}"), IN_FRAGMENT)
                };
            }
            _ => {}
        }
    }

    fn set_scheme(&mut self, value: &str) {
        let whole = format!("{value}:");
        let Some((wanted, _)) = scheme(&whole) else {
            return;
        };
        let wanted = wanted.to_ascii_lowercase();
        let is_signed = !self.user.is_empty() || !self.port.is_empty();
        let is_refused = is_web(&wanted) != is_web(&self.scheme)
            || (wanted == "file" && is_signed)
            || (self.scheme == "file" && self.host.is_empty());
        if !is_refused {
            self.scheme = wanted;
            if self.port == usual_port(&self.scheme) {
                self.port.clear();
            }
        }
    }

    fn set_host(&mut self, host: &str, port: Option<&str>, has_port: bool) {
        let is_web = is_web(&self.scheme);
        let is_signed = !self.user.is_empty() || !self.port.is_empty();
        let is_refused = (port.is_some() && (!has_port || host.is_empty()))
            || (host.is_empty() && (is_signed || (is_web && self.scheme != "file")));
        let new = if host.is_empty() {
            Some(String::new())
        } else {
            host_in(host, is_web)
        };
        let Some(new) = new.filter(|_| !is_refused) else {
            return;
        };
        self.has_place = true;
        self.host = if self.scheme == "file" && new == "localhost" {
            String::new()
        } else {
            new
        };
        if let Some(port) = port.filter(|port| !port.is_empty()) {
            self.set_port(port);
        }
    }

    fn set_port(&mut self, value: &str) {
        let end = value
            .find(|letter: char| !letter.is_ascii_digit())
            .unwrap_or(value.len());
        let digits = value.get(..end).unwrap_or_default();
        if value.is_empty() || !digits.is_empty() {
            self.port = self.port_in(digits).unwrap_or_else(|| self.port.clone());
        }
    }
}

fn cleaned(text: &str) -> String {
    text.chars()
        .filter(|letter| !matches!(letter, '\t' | '\n' | '\r'))
        .collect()
}

fn marked(mark: char, text: &str, refused: &str) -> String {
    match text.strip_prefix(mark) {
        Some(text) => format!("{mark}{}", encoded(text, refused)),
        None => String::new(),
    }
}

fn encoded_query(query: &str, is_web: bool) -> String {
    marked('?', query, if is_web { IN_WEB_QUERY } else { IN_QUERY })
}

fn usual_port(scheme: &str) -> &'static str {
    match scheme {
        "http" | "ws" => "80",
        "https" | "wss" => "443",
        "ftp" => "21",
        _ => "",
    }
}
