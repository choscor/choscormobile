use alloc::vec::Vec;
use core::mem;

use crate::hashes::{
    CHOICE_BYTES, Hashes, NODE_BYTES, Node, Place, Purpose, choices, chosen_by, salt,
    start_choosing,
};
use crate::sha256::Sha256;

const LAYERS: u8 = 7;
const LAYER_HEIGHT: u32 = 9;
const TREE_BITS: u32 = 54;
const FOREST_TREES: u32 = 14;
const FOREST_HEIGHT: u32 = 12;
const CHAINS: usize = 35;
const MESSAGE_CHAINS: usize = 32;
const LAST_STEP: u8 = 15;

const FOREST_PART: usize = 1 + FOREST_HEIGHT as usize;
const FOREST_NODES: usize = FOREST_TREES as usize * FOREST_PART;
const LAYER_NODES: usize = CHAINS + LAYER_HEIGHT as usize;
const NODES: usize = 1 + FOREST_NODES + LAYERS as usize * LAYER_NODES;

pub const MAKER_BYTES: usize = 2 * NODE_BYTES;
pub const SECRET_BYTES: usize = 3 * NODE_BYTES;
pub const SIGNATURE_BYTES: usize = NODES * NODE_BYTES;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Maker {
    seed: Node,
    root: Node,
}

pub struct Check {
    maker: Maker,
    salt: Node,
    message: Sha256,
}

pub struct Secret {
    seed: Node,
    salt: Node,
    maker: Maker,
}

struct Choice {
    leaves: [u32; FOREST_TREES as usize],
    place: Place,
}

impl Maker {
    #[must_use]
    pub fn from_bytes(bytes: &[u8; MAKER_BYTES]) -> Self {
        let [seed, root] = nodes(bytes);
        Self { seed, root }
    }

    #[must_use]
    pub fn bytes(&self) -> [u8; MAKER_BYTES] {
        let mut bytes = [0; MAKER_BYTES];
        bytes[..NODE_BYTES].copy_from_slice(&self.seed);
        bytes[NODE_BYTES..].copy_from_slice(&self.root);
        bytes
    }

    #[must_use]
    pub fn signed(&self, context: &str, message: &[u8], signature: &[u8]) -> bool {
        self.check(context, signature).is_some_and(|mut check| {
            check.add(message);
            check.finish(signature)
        })
    }

    #[must_use]
    pub fn check(&self, context: &str, signature: &[u8]) -> Option<Check> {
        let salt = *signature.first_chunk()?;
        let framed = frame(context)?;
        let message = start_choosing(&salt, &self.seed, &self.root);
        Some(Check {
            maker: *self,
            salt,
            message: message.with(&[&framed, context.as_bytes()]),
        })
    }
}

impl Check {
    pub fn add(&mut self, part: &[u8]) {
        self.message = mem::take(&mut self.message).with(&[part]);
    }

    #[must_use]
    pub fn finish(self, signature: &[u8]) -> bool {
        let (parts, []) = signature.as_chunks::<NODE_BYTES>() else {
            return false;
        };
        let Some(((salt, forest), layers)) = parts
            .split_at_checked(1 + FOREST_NODES)
            .and_then(|(start, layers)| Some((start.split_first()?, layers)))
        else {
            return false;
        };
        if *salt != self.salt || layers.len() != usize::from(LAYERS) * LAYER_NODES {
            return false;
        }
        let Maker { seed, root } = self.maker;
        let choice = Choice::read(&chosen_by(salt, &seed, self.message));
        let hashes = Hashes::new(&seed);
        let mut place = choice.place;
        let mut node = forest_root(&hashes, &choice, forest);
        for layer in layers.as_chunks::<LAYER_NODES>().0 {
            let (chains, path) = layer.split_at(CHAINS);
            let leaf = chain_ends(&hashes, place, &node, chains);
            node = climb(
                &hashes,
                tree_of(place),
                Purpose::Tree,
                place.leaf,
                leaf,
                path,
            );
            place = place.above();
        }
        node == root
    }
}

impl Secret {
    #[must_use]
    pub fn from_bytes(bytes: &[u8; SECRET_BYTES]) -> Self {
        let [seed, salt, public] = nodes(bytes);
        let mut secret = Self {
            seed,
            salt,
            maker: Maker {
                seed: public,
                root: [0; NODE_BYTES],
            },
        };
        let top = Place {
            layer: LAYERS - 1,
            tree: 0,
            leaf: 0,
        };
        let hashes = Hashes::new(&public);
        secret.maker.root = secret.sign_leaf(&hashes, top, None, &mut Vec::new());
        secret
    }

    #[must_use]
    pub const fn maker(&self) -> Maker {
        self.maker
    }

    #[must_use]
    pub fn sign(&self, context: &str, message: &[u8]) -> Option<Vec<u8>> {
        let framed = frame(context)?;
        let message = [&framed, context.as_bytes(), message];
        let Maker { seed, root } = self.maker;
        let hashes = Hashes::new(&seed);
        let salt = salt(&self.salt, &seed, &message);
        let choice = Choice::read(&choices(&salt, &seed, &root, &message));
        let mut parts = Vec::with_capacity(NODES);
        parts.push(salt);
        self.sign_forest(&hashes, &choice, &mut parts);
        let mut node = forest_root(&hashes, &choice, parts.get(1..)?);
        let mut place = choice.place;
        for _ in 0..LAYERS {
            node = self.sign_leaf(&hashes, place, Some(&node), &mut parts);
            place = place.above();
        }
        Some(parts.into_flattened())
    }

    fn sign_forest(&self, hashes: &Hashes, choice: &Choice, parts: &mut Vec<Node>) {
        for (tree, leaf) in (0..).zip(choice.leaves) {
            let start = tree << FOREST_HEIGHT;
            let secret = |index| {
                let purpose = Purpose::ForestSecret;
                hashes.node(choice.place, purpose, (0, index), &[self.seed])
            };
            let leaves = (start..start + (1 << FOREST_HEIGHT))
                .map(|index| {
                    hashes.node(choice.place, Purpose::Forest, (0, index), &[secret(index)])
                })
                .collect();
            parts.push(secret(start + leaf));
            grow(
                hashes,
                choice.place,
                Purpose::Forest,
                (start, leaf),
                leaves,
                parts,
            );
        }
    }

    fn sign_leaf(
        &self,
        hashes: &Hashes,
        place: Place,
        signed: Option<&Node>,
        parts: &mut Vec<Node>,
    ) -> Node {
        let leaf = |leaf| {
            let place = Place { leaf, ..place };
            let ends = self.chains(hashes, place, [LAST_STEP; CHAINS]);
            hashes.node(place, Purpose::ChainEnds, (0, 0), &ends)
        };
        let leaves = (0..1 << LAYER_HEIGHT).map(leaf).collect();
        if let Some(signed) = signed {
            parts.extend(self.chains(hashes, place, steps(signed)));
        }
        grow(
            hashes,
            tree_of(place),
            Purpose::Tree,
            (0, place.leaf),
            leaves,
            parts,
        )
    }

    fn chains(&self, hashes: &Hashes, place: Place, steps: [u8; CHAINS]) -> [Node; CHAINS] {
        let mut ends = [[0; NODE_BYTES]; CHAINS];
        for ((chain, end), step) in (0..).zip(&mut ends).zip(steps) {
            let secret = hashes.node(place, Purpose::ChainSecret, (chain, 0), &[self.seed]);
            *end = walk(hashes, place, chain, secret, 0..step);
        }
        ends
    }
}

impl Place {
    fn above(self) -> Self {
        Self {
            layer: self.layer + 1,
            tree: self.tree >> LAYER_HEIGHT,
            leaf: low_bits(self.tree, LAYER_HEIGHT),
        }
    }
}

impl Choice {
    fn read(bytes: &[u8; CHOICE_BYTES]) -> Self {
        let number = |from: usize, to: usize| {
            let bytes = bytes[from..to].iter();
            bytes.fold(0_u64, |number, byte| number << 8 | u64::from(*byte))
        };
        let mut leaves = [0; FOREST_TREES as usize];
        for (pair, [one, two]) in leaves.as_chunks_mut().0.iter_mut().enumerate() {
            let both = number(pair * 3, pair * 3 + 3);
            *one = low_bits(both >> FOREST_HEIGHT, FOREST_HEIGHT);
            *two = low_bits(both, FOREST_HEIGHT);
        }
        Self {
            leaves,
            place: Place {
                layer: 0,
                tree: number(21, 28) & ((1 << TREE_BITS) - 1),
                leaf: low_bits(number(28, 30), LAYER_HEIGHT),
            },
        }
    }
}

fn low_bits(value: u64, bits: u32) -> u32 {
    u32::try_from(value & ((1 << bits) - 1)).unwrap_or(0)
}

fn nodes<const BYTES: usize, const COUNT: usize>(bytes: &[u8; BYTES]) -> [Node; COUNT] {
    let mut nodes = [[0; NODE_BYTES]; COUNT];
    nodes.as_flattened_mut().copy_from_slice(bytes);
    nodes
}

fn frame(context: &str) -> Option<[u8; 2]> {
    Some([0, u8::try_from(context.len()).ok()?])
}

const fn tree_of(place: Place) -> Place {
    Place { leaf: 0, ..place }
}

fn steps(node: &Node) -> [u8; CHAINS] {
    let mut steps = [0; CHAINS];
    let halves = node.iter().flat_map(|byte| [byte >> 4, byte & LAST_STEP]);
    let mut left = 0;
    for (step, half) in steps.iter_mut().zip(halves) {
        *step = half;
        left += u16::from(LAST_STEP - half);
    }
    let [high, low] = left.to_be_bytes();
    steps[MESSAGE_CHAINS..].copy_from_slice(&[high, low >> 4, low & LAST_STEP]);
    steps
}

fn walk(
    hashes: &Hashes,
    place: Place,
    chain: u32,
    start: Node,
    steps: core::ops::Range<u8>,
) -> Node {
    steps.fold(start, |node, step| {
        hashes.node(place, Purpose::Chain, (chain, u32::from(step)), &[node])
    })
}

fn chain_ends(hashes: &Hashes, place: Place, signed: &Node, chains: &[Node]) -> Node {
    let mut ends = [[0; NODE_BYTES]; CHAINS];
    let starts = (0..).zip(chains).zip(steps(signed));
    for (end, ((chain, node), step)) in ends.iter_mut().zip(starts) {
        *end = walk(hashes, place, chain, *node, step..LAST_STEP);
    }
    hashes.node(place, Purpose::ChainEnds, (0, 0), &ends)
}

fn forest_root(hashes: &Hashes, choice: &Choice, forest: &[Node]) -> Node {
    let mut roots = [[0; NODE_BYTES]; FOREST_TREES as usize];
    let trees = forest.as_chunks::<FOREST_PART>().0;
    for ((root, parts), (tree, leaf)) in roots.iter_mut().zip(trees).zip((0..).zip(choice.leaves)) {
        let index = (tree << FOREST_HEIGHT) + leaf;
        let (secret, path) = parts.split_at(1);
        let node = hashes.node(choice.place, Purpose::Forest, (0, index), secret);
        *root = climb(hashes, choice.place, Purpose::Forest, index, node, path);
    }
    hashes.node(choice.place, Purpose::ForestRoots, (0, 0), &roots)
}

fn climb(
    hashes: &Hashes,
    place: Place,
    purpose: Purpose,
    index: u32,
    leaf: Node,
    path: &[Node],
) -> Node {
    (0..).zip(path).fold(leaf, |node, (height, beside)| {
        let pair = if index >> height & 1 == 0 {
            [node, *beside]
        } else {
            [*beside, node]
        };
        let height = height + 1;
        hashes.node(place, purpose, (height, index >> height), &pair)
    })
}

fn grow(
    hashes: &Hashes,
    place: Place,
    purpose: Purpose,
    (start, leaf): (u32, u32),
    mut row: Vec<Node>,
    parts: &mut Vec<Node>,
) -> Node {
    let mut height = 0;
    let mut beside = leaf ^ 1;
    while let Some(node) = row.get(beside as usize) {
        parts.push(*node);
        height += 1;
        beside = (leaf >> height) ^ 1;
        row = (start >> height..)
            .zip(row.as_chunks().0)
            .map(|(index, pair): (u32, &[Node; 2])| {
                hashes.node(place, purpose, (height, index), pair)
            })
            .collect();
    }
    row.first().copied().unwrap_or_default()
}
