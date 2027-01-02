use core::net::IpAddr;

#[derive(Clone, Copy, Default)]
pub struct Sum(u64);

impl Sum {
    pub fn add(self, bytes: &[u8]) -> Self {
        let (pairs, last) = bytes.as_chunks();
        let pairs = pairs
            .iter()
            .map(|pair| u64::from(u16::from_be_bytes(*pair)))
            .sum::<u64>();
        let last = last.first().map_or(0, |octet| u64::from(*octet) << 8);
        Self(self.0 + pairs + last)
    }

    pub const fn finish(self) -> u16 {
        let once = (self.0 >> 32) + (self.0 & 0xFFFF_FFFF);
        let twice = (once >> 16) + (once & 0xFFFF);
        let thrice = (twice >> 16) + (twice & 0xFFFF);
        let folded = (thrice >> 16) + (thrice & 0xFFFF);
        let [.., high, low] = folded.to_be_bytes();
        !u16::from_be_bytes([high, low])
    }
}

pub fn between(from: IpAddr, to: IpAddr, protocol: u8, contents: &[u8]) -> Sum {
    let length = u32::try_from(contents.len()).unwrap_or(u32::MAX);
    let addresses = match (from, to) {
        (IpAddr::V4(from), IpAddr::V4(to)) => Sum::default().add(&from.octets()).add(&to.octets()),
        (from, to) => Sum::default()
            .add(&sixteen(from).octets())
            .add(&sixteen(to).octets()),
    };
    addresses
        .add(&length.to_be_bytes())
        .add(&[0, protocol])
        .add(contents)
}

const fn sixteen(address: IpAddr) -> core::net::Ipv6Addr {
    match address {
        IpAddr::V4(address) => address.to_ipv6_mapped(),
        IpAddr::V6(address) => address,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_example_of_rfc_1071_adds_up() {
        let bytes = [0x00, 0x01, 0xF2, 0x03, 0xF4, 0xF5, 0xF6, 0xF7];
        assert_eq!(Sum::default().add(&bytes).finish(), !0xDDF2);
        assert_eq!(Sum::default().add(&[0x12]).finish(), !0x1200);
        assert_eq!(Sum(u64::from(u32::MAX) << 8).finish(), !0xFFFF);
    }
}
