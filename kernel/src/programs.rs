use choscormobile_kcore::paging::UserAccess;

pub struct Segment {
    pub address: u64,
    pub size: usize,
    pub access: UserAccess,
    pub stored: &'static [u8],
}

impl Segment {
    pub const fn is_shared(&self) -> bool {
        matches!(self.access, UserAccess::Execute | UserAccess::ReadOnly)
            && self.stored.len() >= self.size
    }
}

pub struct Program {
    pub entry: u64,
    pub segments: &'static [Segment],
}

include!(concat!(env!("OUT_DIR"), "/programs.rs"));
