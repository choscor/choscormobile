use crate::sha256::{BLOCK_BYTES, DIGEST_BYTES, Sha256};

pub const NODE_BYTES: usize = 16;
pub const CHOICE_BYTES: usize = 30;
const ADDRESS_BYTES: usize = 22;

pub type Node = [u8; NODE_BYTES];

#[derive(Clone, Copy)]
pub enum Purpose {
    Chain = 0,
    ChainEnds = 1,
    Tree = 2,
    Forest = 3,
    ForestRoots = 4,
    ChainSecret = 5,
    ForestSecret = 6,
}

#[derive(Clone, Copy)]
pub struct Place {
    pub layer: u8,
    pub tree: u64,
    pub leaf: u32,
}

#[derive(Clone)]
pub struct Hashes {
    seeded: Sha256,
}

impl Place {
    fn address(self, purpose: Purpose, height: u32, index: u32) -> [u8; ADDRESS_BYTES] {
        let mut address = [0; ADDRESS_BYTES];
        address[0] = self.layer;
        address[1..9].copy_from_slice(&self.tree.to_be_bytes());
        address[9] = purpose as u8;
        address[10..14].copy_from_slice(&self.leaf.to_be_bytes());
        address[14..18].copy_from_slice(&height.to_be_bytes());
        address[18..22].copy_from_slice(&index.to_be_bytes());
        address
    }
}

impl Hashes {
    pub fn new(seed: &Node) -> Self {
        let rest = [0; BLOCK_BYTES - NODE_BYTES];
        Self {
            seeded: Sha256::default().with(&[seed, &rest]),
        }
    }

    pub fn node(
        &self,
        place: Place,
        purpose: Purpose,
        (height, index): (u32, u32),
        parts: &[Node],
    ) -> Node {
        let address = place.address(purpose, height, index);
        let hash = self.seeded.clone().with(&[&address, parts.as_flattened()]);
        first(&hash.finish())
    }
}

pub fn first(digest: &[u8; DIGEST_BYTES]) -> Node {
    let mut node = [0; NODE_BYTES];
    node.copy_from_slice(&digest[..NODE_BYTES]);
    node
}

pub fn salt(secret: &Node, extra: &Node, message: &[&[u8]]) -> Node {
    let pad = |with: u8| {
        let mut block = [with; BLOCK_BYTES];
        for (byte, secret) in block.iter_mut().zip(secret) {
            *byte ^= secret;
        }
        block
    };
    let inner = Sha256::default().with(&[&pad(0x36), extra]).with(message);
    first(&Sha256::of(&[&pad(0x5C), &inner.finish()]))
}

pub fn choices(salt: &Node, seed: &Node, root: &Node, message: &[&[u8]]) -> [u8; CHOICE_BYTES] {
    chosen_by(salt, seed, start_choosing(salt, seed, root).with(message))
}

pub fn start_choosing(salt: &Node, seed: &Node, root: &Node) -> Sha256 {
    Sha256::default().with(&[salt, seed, root])
}

pub fn chosen_by(salt: &Node, seed: &Node, digest: Sha256) -> [u8; CHOICE_BYTES] {
    let spread = Sha256::of(&[salt, seed, &digest.finish(), &[0; 4]]);
    let mut choices = [0; CHOICE_BYTES];
    choices.copy_from_slice(&spread[..CHOICE_BYTES]);
    choices
}
