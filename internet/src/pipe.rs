use alloc::boxed::Box;
use alloc::vec;

#[derive(Clone, Debug)]
pub struct Pipe {
    room: Box<[u8]>,
    start: usize,
    used: usize,
}

impl Pipe {
    pub fn new(room: usize) -> Self {
        Self {
            room: vec![0; room].into_boxed_slice(),
            start: 0,
            used: 0,
        }
    }

    pub const fn used(&self) -> usize {
        self.used
    }

    pub const fn free(&self) -> usize {
        self.room.len() - self.used
    }

    pub const fn room(&self) -> usize {
        self.room.len()
    }

    pub fn write(&mut self, bytes: &[u8]) -> usize {
        let taken = bytes.len().min(self.free());
        self.place(0, &bytes[..taken]);
        self.keep_placed(taken);
        taken
    }

    pub fn place(&mut self, beyond: usize, bytes: &[u8]) {
        assert!(beyond <= self.free() && bytes.len() <= self.free() - beyond);
        let (first, second) = self.split(self.used + beyond, bytes.len());
        let (head, tail) = bytes.split_at(first.len());
        self.room[first].copy_from_slice(head);
        self.room[second].copy_from_slice(tail);
    }

    pub fn keep_placed(&mut self, count: usize) {
        assert!(count <= self.free());
        self.used += count;
    }

    pub fn copy(&self, skipped: usize, into: &mut [u8]) {
        assert!(skipped <= self.used && into.len() <= self.used - skipped);
        let (first, second) = self.split(skipped, into.len());
        let (head, tail) = into.split_at_mut(first.len());
        head.copy_from_slice(&self.room[first]);
        tail.copy_from_slice(&self.room[second]);
    }

    pub fn drop_first(&mut self, count: usize) {
        assert!(count <= self.used);
        self.start = self.wrap(self.start + count);
        self.used -= count;
    }

    fn split(
        &self,
        offset: usize,
        length: usize,
    ) -> (core::ops::Range<usize>, core::ops::Range<usize>) {
        let start = self.wrap(self.start + offset);
        let in_first = length.min(self.room.len() - start);
        (start..start + in_first, 0..length - in_first)
    }

    const fn wrap(&self, place: usize) -> usize {
        if place >= self.room.len() {
            place - self.room.len()
        } else {
            place
        }
    }
}
