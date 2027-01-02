const MOST_DIGITS: usize = 8;
const MOST_TRAILER_BYTES: usize = 8 << 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Size { value: u32, digits: usize },
    Extension { value: u32, bytes: usize },
    EndOfSize { value: u32 },
    Body { left: u32 },
    AfterBody,
    EndAfterBody,
    Trailer { in_line: usize, bytes: usize },
    EndOfTrailer { in_line: usize, bytes: usize },
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chunks(Part);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Skip(usize),
    Take(usize),
}

const START: Part = Part::Size {
    value: 0,
    digits: 0,
};

impl Chunks {
    pub const fn new() -> Self {
        Self(START)
    }

    pub fn are_done(self) -> bool {
        self.0 == Part::Done
    }

    pub fn step(&mut self, bytes: &[u8]) -> Option<Step> {
        if let Part::Body { left } = &mut self.0 {
            let count = bytes.len().min(usize::try_from(*left).ok()?);
            *left -= u32::try_from(count).ok()?;
            if *left == 0 {
                self.0 = Part::AfterBody;
            }
            return Some(Step::Take(count));
        }
        let Some(&byte) = bytes.first() else {
            return Some(Step::Skip(0));
        };
        self.0 = self.0.after(byte)?;
        Some(Step::Skip(1))
    }
}

impl Part {
    fn after(self, byte: u8) -> Option<Self> {
        Some(match (self, byte) {
            (Self::Size { value, digits: 1.. } | Self::Extension { value, .. }, b'\r') => {
                Self::EndOfSize { value }
            }
            (Self::Size { value, digits: 1.. }, b';' | b' ' | b'\t') => {
                Self::Extension { value, bytes: 1 }
            }
            (Self::Size { value, digits }, _) if digits < MOST_DIGITS => Self::Size {
                value: value << 4 | char::from(byte).to_digit(16)?,
                digits: digits + 1,
            },
            (Self::Extension { value, bytes }, b' '..=b'~' | b'\t')
                if bytes < MOST_TRAILER_BYTES =>
            {
                Self::Extension {
                    value,
                    bytes: bytes + 1,
                }
            }
            (Self::EndOfSize { value: 0 }, b'\n') => Self::Trailer {
                in_line: 0,
                bytes: 0,
            },
            (Self::EndOfSize { value }, b'\n') => Self::Body { left: value },
            (Self::AfterBody, b'\r') => Self::EndAfterBody,
            (Self::EndAfterBody, b'\n') => START,
            (Self::Trailer { in_line, bytes }, b'\r') => Self::EndOfTrailer { in_line, bytes },
            (Self::Trailer { in_line, bytes }, _)
                if byte != b'\n' && bytes < MOST_TRAILER_BYTES =>
            {
                Self::Trailer {
                    in_line: in_line + 1,
                    bytes: bytes + 1,
                }
            }
            (Self::EndOfTrailer { in_line: 0, .. }, b'\n') => Self::Done,
            (Self::EndOfTrailer { bytes, .. }, b'\n') => Self::Trailer { in_line: 0, bytes },
            _ => return None,
        })
    }
}
