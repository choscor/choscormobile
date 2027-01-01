use alloc::format;
use alloc::string::String;

pub const LONGEST_FILE_NAME: usize = 59;
const MOST_COPIES: u32 = 999;

#[must_use]
pub fn is_file_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= LONGEST_FILE_NAME && !name.contains(char::is_control)
}

pub fn free_file_name(wanted: &str, mut is_taken: impl FnMut(&str) -> bool) -> Option<String> {
    if !is_file_name(wanted) {
        return None;
    }
    if !is_taken(wanted) {
        return Some(wanted.into());
    }
    let (stem, ending) = match wanted.rfind('.') {
        Some(dot) if dot > 0 && wanted.len() - dot <= LONGEST_FILE_NAME / 2 => wanted.split_at(dot),
        _ => (wanted, ""),
    };
    (2..=MOST_COPIES).find_map(|copy| {
        let end = format!(" {copy}{ending}");
        let room = stem.floor_char_boundary(LONGEST_FILE_NAME.saturating_sub(end.len()));
        let (start, _) = stem.split_at(room);
        let name = format!("{start}{end}");
        (!is_taken(&name)).then_some(name)
    })
}
