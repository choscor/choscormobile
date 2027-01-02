use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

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

fn tidy(path: &str) -> String {
    let mut kept: Vec<&str> = Vec::new();
    let pieces: Vec<&str> = path.split('/').skip(1).collect();
    for (index, piece) in pieces.iter().enumerate() {
        let is_last = index + 1 == pieces.len();
        match piece.to_ascii_lowercase().replace("%2e", ".").as_str() {
            "." => {
                if is_last {
                    kept.push("");
                }
            }
            ".." => {
                kept.pop();
                if is_last {
                    kept.push("");
                }
            }
            _ => kept.push(piece),
        }
    }
    format!("/{}", kept.join("/"))
}

fn encoded(text: &str) -> String {
    let mut out = String::new();
    for letter in text.chars() {
        if letter.is_ascii_graphic() && !matches!(letter, '"' | '<' | '>' | '`') {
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

#[must_use]
pub fn join(base: &str, target: &str) -> Option<String> {
    let target: String = target
        .trim_matches(|letter: char| letter <= ' ')
        .chars()
        .filter(|letter| !matches!(letter, '\t' | '\n' | '\r'))
        .collect();
    if let Some((name, rest)) = scheme(&target) {
        let name = name.to_ascii_lowercase();
        if !matches!(name.as_str(), "http" | "https" | "file") {
            return Some(format!("{name}:{rest}"));
        }
        let rest = rest.trim_start_matches(['/', '\\']);
        return Some(placed(&name, rest));
    }
    let (name, rest) = scheme(base)?;
    let rest = rest.strip_prefix("//")?;
    let split = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (host, inside) = rest.split_at_checked(split)?;
    let target = if target.starts_with(['/', '\\', '.']) {
        let (path, query, fragment) = parts(&target);
        format!("{}{query}{fragment}", path.replace('\\', "/"))
    } else {
        target
    };
    if let Some(place) = target.strip_prefix("//") {
        return Some(placed(name, place));
    }
    let (path, query, _) = parts(inside);
    let (new_path, new_query, fragment) = parts(&target);
    let (path, query) = if new_path.is_empty() {
        let query = if new_query.is_empty() {
            query
        } else {
            new_query
        };
        (String::from(path), query)
    } else if new_path.starts_with('/') {
        (String::from(new_path), new_query)
    } else {
        let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
        (format!("{folder}/{new_path}"), new_query)
    };
    let path = encoded(&tidy(&path));
    let (query, fragment) = (encoded(query), encoded(fragment));
    Some(format!("{name}://{host}{path}{query}{fragment}"))
}

fn placed(name: &str, rest: &str) -> String {
    let split = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (host, inside) = rest.split_at_checked(split).unwrap_or((rest, ""));
    let host = host.to_lowercase();
    let (path, query, fragment) = parts(inside);
    let path = if path.is_empty() {
        String::from("/")
    } else {
        encoded(&tidy(path))
    };
    format!(
        "{name}://{host}{path}{}{}",
        encoded(query),
        encoded(fragment)
    )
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
