pub struct Writer<'a> {
    room: &'a mut [u8],
    used: usize,
}

impl<'a> Writer<'a> {
    pub const fn new(room: &'a mut [u8]) -> Self {
        Self { room, used: 0 }
    }

    pub fn put(&mut self, bytes: &[u8]) -> Option<()> {
        let end = self.used.checked_add(bytes.len())?;
        self.room.get_mut(self.used..end)?.copy_from_slice(bytes);
        self.used = end;
        Some(())
    }

    pub fn two(&mut self, number: u16) -> Option<()> {
        self.put(&number.to_be_bytes())
    }

    pub fn four(&mut self, number: u32) -> Option<()> {
        self.put(&number.to_be_bytes())
    }

    pub const fn used(&self) -> usize {
        self.used
    }

    pub fn written(self) -> &'a mut [u8] {
        &mut self.room[..self.used]
    }
}
