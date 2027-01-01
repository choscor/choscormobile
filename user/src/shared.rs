pub struct Shared {
    start: usize,
    length: usize,
}

impl Shared {
    pub const fn new(start: usize, length: usize) -> Self {
        Self { start, length }
    }

    pub fn load(&self, into: &mut [u8]) {
        assert!(into.len() <= self.length);
        for (place, byte) in into.iter_mut().enumerate() {
            *byte = unsafe { ((self.start + place) as *const u8).read_volatile() };
        }
    }

    pub fn store(&mut self, offset: usize, from: &[u8]) {
        assert!(offset <= self.length && from.len() <= self.length - offset);
        for (place, byte) in from.iter().enumerate() {
            unsafe { ((self.start + offset + place) as *mut u8).write_volatile(*byte) };
        }
    }

    pub fn clear(&mut self, length: usize) {
        assert!(length <= self.length);
        for place in 0..length {
            unsafe { ((self.start + place) as *mut u8).write_volatile(0) };
        }
    }
}
