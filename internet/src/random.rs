pub trait Random {
    fn next(&mut self) -> u64;

    fn two(&mut self) -> u16 {
        let [first, second, ..] = self.next().to_le_bytes();
        u16::from_le_bytes([first, second])
    }

    fn four(&mut self) -> u32 {
        let [first, second, third, fourth, ..] = self.next().to_le_bytes();
        u32::from_le_bytes([first, second, third, fourth])
    }

    fn port(&mut self) -> u16 {
        const FIRST: u16 = 1 << 14;
        loop {
            let port = self.two();
            if port >= FIRST {
                return port;
            }
        }
    }
}
