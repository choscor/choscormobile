#[derive(Clone, Copy)]
pub struct Reader<'a>(pub &'a [u8]);

impl<'a> Reader<'a> {
    pub const fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let Some((taken, rest)) = self.0.split_at_checked(count) else {
            return None;
        };
        self.0 = rest;
        Some(taken)
    }

    pub const fn array<const COUNT: usize>(&mut self) -> Option<[u8; COUNT]> {
        let Some((taken, rest)) = self.0.split_first_chunk() else {
            return None;
        };
        self.0 = rest;
        Some(*taken)
    }

    pub fn octet(&mut self) -> Option<u8> {
        self.array().map(u8::from_be_bytes)
    }

    pub fn two(&mut self) -> Option<u16> {
        self.array().map(u16::from_be_bytes)
    }

    pub fn four(&mut self) -> Option<u32> {
        self.array().map(u32::from_be_bytes)
    }
}
