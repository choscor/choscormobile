use crate::counter::OneWayBits;

pub const WORD: usize = size_of::<u32>();

pub trait Chip: OneWayBits {
    fn erase(&mut self, offset: usize);
    fn write(&mut self, offset: usize, words: &[u32]);
}
