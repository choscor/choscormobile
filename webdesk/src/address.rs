use alloc::string::String;
use alloc::vec::Vec;

use choscormobile_page::address::join;
use choscormobile_web::without_codes;

#[must_use]
pub fn answer_at_home(kind: &str, text: &str) -> Option<Vec<Vec<u8>>> {
    let found = match kind {
        "page join" => text
            .split_once('\n')
            .and_then(|(base, target)| join(base, target)),
        "page clean" => Some(without_codes(
            &join(text, text).unwrap_or_else(|| text.into()),
        )),
        _ => return None,
    };
    Some(found.into_iter().map(String::into_bytes).collect())
}
