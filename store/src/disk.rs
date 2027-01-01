pub const BLOCK_BYTES: usize = 4096;

pub type Block = [u8; BLOCK_BYTES];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiskError;

pub trait Disk {
    fn blocks(&self) -> u32;
    fn read(&mut self, block: u32, into: &mut Block) -> Result<(), DiskError>;
    fn write(&mut self, block: u32, from: &Block) -> Result<(), DiskError>;
    fn flush(&mut self) -> Result<(), DiskError>;
}

pub trait Randomness {
    fn fill(&mut self, bytes: &mut [u8]);

    fn bytes<const LENGTH: usize>(&mut self) -> [u8; LENGTH] {
        let mut bytes = [0; LENGTH];
        self.fill(&mut bytes);
        bytes
    }
}
