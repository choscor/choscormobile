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

    pub fn load_pixels(&self, into: &mut [u32]) {
        assert!(self.holds_pixels(into.len()));
        for (place, pixel) in into.iter_mut().enumerate() {
            let address = self.start + place * size_of::<u32>();
            *pixel = unsafe { (address as *const u32).read_volatile() };
        }
    }

    pub fn store_pixels(&mut self, from: &[u32]) {
        assert!(self.holds_pixels(from.len()));
        for (place, pixel) in from.iter().enumerate() {
            let address = self.start + place * size_of::<u32>();
            unsafe { (address as *mut u32).write_volatile(*pixel) };
        }
    }

    const fn holds_pixels(&self, count: usize) -> bool {
        self.start.is_multiple_of(size_of::<u32>()) && count <= self.length / size_of::<u32>()
    }

    pub fn clear(&mut self, length: usize) {
        assert!(length <= self.length);
        for place in 0..length {
            unsafe { ((self.start + place) as *mut u8).write_volatile(0) };
        }
    }
}
