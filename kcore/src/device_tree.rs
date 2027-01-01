use core::ops::Range;

pub const HEADER_BYTES: usize = 40;

const MAGIC: u32 = 0xD00D_FEED;
const TOTAL_SIZE: usize = 4;
const STRUCTURE_OFFSET: usize = 8;
const NAMES_OFFSET: usize = 12;
const BEGIN_NODE: u32 = 1;
const END_NODE: u32 = 2;
const PROPERTY: u32 = 3;
const SKIP: u32 = 4;
const WORD: usize = 4;

pub fn total_size(header: &[u8]) -> Option<usize> {
    (word_at(header, 0)? == MAGIC)
        .then(|| index_at(header, TOTAL_SIZE))
        .flatten()
}

pub fn find_property(tree: &[u8], node: &[u8], name: &[u8]) -> Option<Range<usize>> {
    total_size(tree)?;
    let names = index_at(tree, NAMES_OFFSET)?;
    let mut position = index_at(tree, STRUCTURE_OFFSET)?;
    let mut depth = 0_usize;
    let mut is_inside = false;
    loop {
        let token = word_at(tree, position)?;
        position = position.checked_add(WORD)?;
        match token {
            BEGIN_NODE => {
                let found = text_at(tree, position)?;
                depth += 1;
                is_inside = depth == 2 && found == node;
                position = aligned(position.checked_add(found.len() + 1)?)?;
            }
            END_NODE => {
                depth = depth.checked_sub(1)?;
                is_inside = false;
            }
            PROPERTY => {
                let length = index_at(tree, position)?;
                let name_offset = index_at(tree, position.checked_add(WORD)?)?;
                let start = position.checked_add(2 * WORD)?;
                let end = start.checked_add(length)?;
                tree.get(start..end)?;
                if is_inside && text_at(tree, names.checked_add(name_offset)?)? == name {
                    return Some(start..end);
                }
                position = aligned(end)?;
            }
            SKIP => {}
            _ => return None,
        }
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
