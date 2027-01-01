use crate::layout::{BUFFER_BYTES, BUFFERS, LONG_CHAIN, SHORT_CHAIN};

pub const SUCCEEDED: u32 = 0x8000;
pub const FIRST_STREAM: u32 = 0;
const ONE_CHANNEL: u32 = 1;
const SIGNED_16_BITS: u32 = 5;
const SAMPLES_48000_HZ: u32 = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    Describe,
    Prepare,
    Release,
    Start,
    Stop,
}

impl Order {
    const fn device_number(self) -> u32 {
        match self {
            Self::Describe => 0x0101,
            Self::Prepare => 0x0102,
            Self::Release => 0x0103,
            Self::Start => 0x0104,
            Self::Stop => 0x0105,
        }
    }

    #[must_use]
    pub const fn first_descriptor(self) -> u16 {
        match self {
            Self::Describe => LONG_CHAIN,
            _ => SHORT_CHAIN,
        }
    }

    #[must_use]
    #[expect(clippy::cast_possible_truncation)]
    pub const fn words(self) -> [u32; 6] {
        let order = self.device_number();
        match self {
            Self::Describe => [
                order,
                FIRST_STREAM,
                BUFFER_BYTES as u32 * BUFFERS as u32,
                BUFFER_BYTES as u32,
                0,
                ONE_CHANNEL | SIGNED_16_BITS << 8 | SAMPLES_48000_HZ << 16,
            ],
            _ => [order, FIRST_STREAM, 0, 0, 0, 0],
        }
    }
}

#[must_use]
pub const fn buffers_with_device(submitted: u16, returned: u16) -> Option<u16> {
    let waiting = submitted.wrapping_sub(returned);
    if waiting <= BUFFERS {
        Some(waiting)
    } else {
        None
    }
}
