#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    English,
    Vietnamese,
}

const VIETNAMESE: [(&str, &str); 8] = [
    ("Done", "Xong"),
    ("Go", "Đi"),
    ("Next", "Tiếp"),
    ("Send", "Gửi"),
    ("Cut", "Cắt"),
    ("Copy", "Sao chép"),
    ("Paste", "Dán"),
    ("Select all", "Chọn hết"),
];

impl Language {
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Vietnamese => "vi",
        }
    }

    pub(crate) fn word(self, english: &'static str) -> &'static str {
        match self {
            Self::English => english,
            Self::Vietnamese => VIETNAMESE
                .iter()
                .find_map(|&(known, word)| (known == english).then_some(word))
                .unwrap_or(english),
        }
    }
}
