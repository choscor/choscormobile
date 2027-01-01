const COUNTRY: [u8; 2] = [8, 4];

pub fn after_trunk_zero(digits: &[u8]) -> Option<&[u8]> {
    digits
        .strip_prefix(&[0])
        .filter(|national| is_national(national))
}

pub fn after_country(digits: &[u8]) -> Option<&[u8]> {
    let national = digits.strip_prefix(&COUNTRY)?;
    if is_national(national) {
        return Some(national);
    }
    after_trunk_zero(national)
}

pub fn with_country(national: &[u8]) -> impl Iterator<Item = u8> {
    COUNTRY.into_iter().chain(national.iter().copied())
}

const fn is_national(digits: &[u8]) -> bool {
    matches!(
        (digits.first(), digits.len()),
        (Some(3..=5 | 7..=9), 9) | (Some(1 | 2), 10)
    )
}
