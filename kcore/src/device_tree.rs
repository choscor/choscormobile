use core::ops::Range;

pub const HEADER_BYTES: usize = 40;

const MAGIC: u32 = 0xD00D_FEED;
const TOTAL_SIZE: usize = 4;
const STRUCTURE_OFFSET: usize = 8;
const NAMES_OFFSET: usize = 12;
const RESERVED_OFFSET: usize = 16;
const BEGIN_NODE: u32 = 1;
const END_NODE: u32 = 2;
const PROPERTY: u32 = 3;
const SKIP: u32 = 4;
const WORD: usize = 4;
const TWO_WORDS: usize = 2 * WORD;
const NODE_BELOW_ROOT: usize = 2;
const DEEPEST_NAMED: usize = 8;

pub fn total_size(header: &[u8]) -> Option<usize> {
    (word_at(header, 0)? == MAGIC)
        .then(|| index_at(header, TOTAL_SIZE))
        .flatten()
}

pub fn find_property(tree: &[u8], node: &[u8], name: &[u8]) -> Option<Range<usize>> {
    properties(tree)
        .find(|found| found.depth == NODE_BELOW_ROOT && found.node == node && found.name == name)
        .map(|found| found.place)
}

pub fn has_part(tree: &[u8], kind: &[u8]) -> bool {
    properties(tree)
        .filter(|found| found.name == b"compatible")
        .filter_map(|found| tree.get(found.place))
        .any(|kinds| kinds.split(|byte| *byte == 0).any(|found| found == kind))
}

pub fn core_addresses(tree: &[u8]) -> impl Iterator<Item = u64> + '_ {
    properties(tree)
        .filter(|found| {
            found.depth == NODE_BELOW_ROOT + 1
                && found.parent == b"cpus"
                && found.node.starts_with(b"cpu@")
                && found.name == b"reg"
        })
        .filter_map(|found| number(tree.get(found.place)?))
}

pub fn core_capacity(tree: &[u8], address: u64) -> Option<u32> {
    let value = |found: &Property| tree.get(found.place.clone()).and_then(number);
    let of_cores = || {
        properties(tree)
            .filter(|found| found.depth == NODE_BELOW_ROOT + 1 && found.parent == b"cpus")
    };
    let core = of_cores().find(|found| found.name == b"reg" && value(found) == Some(address))?;
    of_cores()
        .find(|found| found.node == core.node && found.name == b"capacity-dmips-mhz")
        .and_then(|found| value(&found))
        .and_then(|capacity| u32::try_from(capacity).ok())
}

fn number(bytes: &[u8]) -> Option<u64> {
    match bytes.len() {
        WORD => word_at(bytes, 0).map(u64::from),
        TWO_WORDS => Some(u64::from_be_bytes(bytes.try_into().ok()?)),
        _ => None,
    }
}

pub fn file_from_firmware(tree: &[u8]) -> Option<Range<u64>> {
    let [start, end] = [&b"linux,initrd-start"[..], b"linux,initrd-end"]
        .map(|name| number(tree.get(find_property(tree, b"chosen", name)?)?));
    let file = start?..end?;
    memory(tree)
        .any(|memory| memory.start <= file.start && file.end <= memory.end)
        .then_some(file)
        .filter(|file| !file.is_empty())
}

pub fn memory(tree: &[u8]) -> impl Iterator<Item = Range<u64>> + Clone + '_ {
    let is_memory = |found: &Property| {
        found.depth == NODE_BELOW_ROOT
            && (found.node == b"memory" || found.node.starts_with(b"memory@"))
    };
    ranges(tree, is_memory)
}

pub fn taken_memory(tree: &[u8]) -> impl Iterator<Item = Range<u64>> + Clone + '_ {
    let is_taken =
        |found: &Property| found.depth == NODE_BELOW_ROOT + 1 && found.parent == b"reserved-memory";
    ranges(tree, is_taken).chain(listed_first(tree))
}

fn ranges<'tree>(
    tree: &'tree [u8],
    is_wanted: impl Fn(&Property) -> bool + Clone + 'tree,
) -> impl Iterator<Item = Range<u64>> + Clone + 'tree {
    properties(tree)
        .filter(move |found| found.name == b"reg" && is_wanted(found))
        .filter_map(|found| tree.get(found.place))
        .flat_map(|pairs| pairs.as_chunks().0)
        .map(range_of)
}

fn range_of(pair: &[u8; 2 * TWO_WORDS]) -> Range<u64> {
    let [start, size] = [0, TWO_WORDS].map(|place| {
        let words = [0, WORD].map(|word| word_at(pair, place + word).unwrap_or_default());
        u64::from(words[0]) << u32::BITS | u64::from(words[1])
    });
    start..start.saturating_add(size)
}

fn listed_first(tree: &[u8]) -> impl Iterator<Item = Range<u64>> + Clone + '_ {
    let list = index_at(tree, RESERVED_OFFSET).and_then(|start| tree.get(start..));
    let pairs = list.unwrap_or_default().as_chunks().0;
    let is_last = |pair: &&[u8; 2 * TWO_WORDS]| pair.iter().all(|byte| *byte == 0);
    pairs
        .iter()
        .take_while(move |pair| !is_last(pair))
        .map(range_of)
}

#[derive(Clone)]
pub struct Property<'tree> {
    depth: usize,
    parent: &'tree [u8],
    node: &'tree [u8],
    name: &'tree [u8],
    place: Range<usize>,
}

#[derive(Clone)]
pub struct Properties<'tree> {
    tree: &'tree [u8],
    names: usize,
    position: Option<usize>,
    depth: usize,
    nodes: [&'tree [u8]; DEEPEST_NAMED],
    found: Option<Property<'tree>>,
}

fn properties(tree: &[u8]) -> Properties<'_> {
    let start = total_size(tree).and_then(|_| {
        let names = index_at(tree, NAMES_OFFSET)?;
        Some((names, index_at(tree, STRUCTURE_OFFSET)?))
    });
    Properties {
        tree,
        names: start.map_or(0, |(names, _)| names),
        position: start.map(|(_, structure)| structure),
        depth: 0,
        nodes: [&[]; DEEPEST_NAMED],
        found: None,
    }
}

impl Properties<'_> {
    fn step(&mut self) -> Option<()> {
        let token = self.position?;
        let position = token.checked_add(WORD)?;
        self.position = match word_at(self.tree, token)? {
            BEGIN_NODE => {
                let name = text_at(self.tree, position)?;
                if let Some(place) = self.nodes.get_mut(self.depth) {
                    *place = name;
                }
                self.depth += 1;
                aligned(position.checked_add(name.len() + 1)?)
            }
            END_NODE => {
                self.depth = self.depth.checked_sub(1)?;
                Some(position)
            }
            PROPERTY => {
                let length = index_at(self.tree, position)?;
                let name = index_at(self.tree, position.checked_add(WORD)?)?;
                let start = position.checked_add(TWO_WORDS)?;
                let end = start.checked_add(length)?;
                self.tree.get(start..end)?;
                let named = |levels_up| {
                    let level = self.depth.checked_sub(levels_up);
                    level.and_then(|level| self.nodes.get(level)).copied()
                };
                self.found = Some(Property {
                    depth: self.depth,
                    parent: named(2).unwrap_or_default(),
                    node: named(1).unwrap_or_default(),
                    name: text_at(self.tree, self.names.checked_add(name)?)?,
                    place: start..end,
                });
                aligned(end)
            }
            SKIP => Some(position),
            _ => None,
        };
        Some(())
    }
}

impl<'tree> Iterator for Properties<'tree> {
    type Item = Property<'tree>;

    fn next(&mut self) -> Option<Self::Item> {
        while self.found.is_none() && self.step().is_some() {}
        if self.found.is_none() {
            self.position = None;
        }
        self.found.take()
    }
}

const fn aligned(position: usize) -> Option<usize> {
    position.checked_next_multiple_of(WORD)
}

fn word_at(bytes: &[u8], offset: usize) -> Option<u32> {
    let word = bytes.get(offset..offset.checked_add(WORD)?)?;
    Some(u32::from_be_bytes(word.try_into().ok()?))
}

fn index_at(bytes: &[u8], offset: usize) -> Option<usize> {
    usize::try_from(word_at(bytes, offset)?).ok()
}

fn text_at(bytes: &[u8], offset: usize) -> Option<&[u8]> {
    let rest = bytes.get(offset..)?;
    let length = rest.iter().position(|byte| *byte == 0)?;
    rest.get(..length)
}
