pub type Words = [u64; 4];

pub const WINDOW_BYTES: usize = 128 << 10;
pub const FRESH: u64 = u64::MAX;
pub const MOST_ORDER_BYTES: usize = 10 << 20;
pub const MOST_PIXELS: usize = 1 << 22;
const PUT: u64 = 1;
const RUN: u64 = 2;
const TAKE: u64 = 3;
const PIXELS: u64 = 4;
const HALF: u32 = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Put {
        count: usize,
    },
    Run {
        number: u64,
        kind_bytes: usize,
        text_bytes: usize,
    },
    Take {
        offset: usize,
    },
    Pixels {
        first: usize,
    },
}

const fn small(word: u64) -> usize {
    (word & 0xFFFF_FFFF) as usize
}

pub const fn pair(first: usize, second: usize) -> u64 {
    first as u64 | (second as u64) << HALF
}

pub const fn unpair(word: u64) -> (usize, usize) {
    (small(word), small(word >> HALF))
}

impl Request {
    #[must_use]
    pub const fn to_words(self, session: u64) -> Words {
        match self {
            Self::Put { count } => [PUT, session, count as u64, 0],
            Self::Run {
                number,
                kind_bytes,
                text_bytes,
            } => [RUN, session, number, pair(kind_bytes, text_bytes)],
            Self::Take { offset } => [TAKE, session, offset as u64, 0],
            Self::Pixels { first } => [PIXELS, session, first as u64, 0],
        }
    }

    #[must_use]
    pub fn from_words([kind, session, first, second]: Words) -> Option<(Self, u64)> {
        let size = usize::try_from(first).ok();
        let request = match kind {
            PUT => Self::Put { count: size? },
            RUN => {
                let (kind_bytes, text_bytes) = unpair(second);
                Self::Run {
                    number: first,
                    kind_bytes,
                    text_bytes,
                }
            }
            TAKE => Self::Take { offset: size? },
            PIXELS => Self::Pixels { first: size? },
            _ => return None,
        };
        Some((request, session))
    }
}
