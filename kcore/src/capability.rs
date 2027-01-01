#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
#[cfg_attr(verus_keep_ghost, verus_verify)]
pub struct ProcessId(pub u8);

#[cfg_attr(verus_keep_ghost, verus_verify)]
impl ProcessId {
    #[cfg_attr(verus_keep_ghost, verus_spec(named =>
        requires
            index < 256,
        ensures
            named.0 == index,
    ))]
    #[expect(clippy::cast_possible_truncation)]
    pub const fn from_index(index: usize) -> Self {
        assert!(index <= u8::MAX as usize);
        Self(index as u8)
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(index => ensures index == self.0))]
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(verus_keep_ghost, verus_verify)]
pub struct EndpointId(pub u8);

#[cfg_attr(verus_keep_ghost, verus_verify)]
impl EndpointId {
    #[cfg_attr(verus_keep_ghost, verus_spec(named =>
        requires
            index < 256,
        ensures
            named.0 == index,
    ))]
    #[expect(clippy::cast_possible_truncation)]
    pub const fn from_index(index: usize) -> Self {
        assert!(index <= u8::MAX as usize);
        Self(index as u8)
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(index => ensures index == self.0))]
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(verus_keep_ghost, verus_verify)]
pub struct Badge(pub u64);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(verus_keep_ghost, verus_verify)]
pub enum Capability {
    #[default]
    Empty,
    Send {
        endpoint: EndpointId,
        badge: Badge,
    },
    Receive {
        endpoint: EndpointId,
    },
    Supervise {
        process: ProcessId,
    },
    PowerOff,
}
