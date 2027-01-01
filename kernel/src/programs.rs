use choscormobile_kcore::paging::UserAccess;

pub struct Segment {
    pub address: u64,
    pub size: usize,
    pub access: UserAccess,
    pub contents: &'static [u8],
}

pub struct Program {
    pub entry: u64,
    pub segments: &'static [Segment],
}

include!(concat!(env!("OUT_DIR"), "/programs.rs"));
