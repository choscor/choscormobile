use std::io::{self, Read as _, Write as _};

const STRUCTURE_OFFSET: usize = 8;
const NAMES_OFFSET: usize = 12;
const TOTAL_SIZE: usize = 4;
const NAMES_SIZE: usize = 32;
const STRUCTURE_SIZE: usize = 36;
const WORD: usize = 4;
const BEGIN_NODE: u32 = 1;
const PROPERTY: u32 = 3;
const CAPACITY_OF_SLOW: u32 = 400;
const CAPACITY_OF_FAST: u32 = 1024;
const NAME: &[u8] = b"capacity-dmips-mhz\0";

fn number(tree: &[u8], place: usize) -> usize {
    let word = tree[place..][..WORD]
        .try_into()
        .expect("a word has 4 bytes");
    usize::try_from(u32::from_be_bytes(word)).expect("a size fits")
}

fn set(tree: &mut [u8], place: usize, value: usize) {
    let value = u32::try_from(value).expect("a size fits");
    tree[place..][..WORD].copy_from_slice(&value.to_be_bytes());
}

fn main() -> io::Result<()> {
    let slow = std::env::args().nth(1).and_then(|count| count.parse().ok());
    let slow: usize = slow.expect("give the number of slow cores");
    let mut tree = Vec::new();
    io::stdin().read_to_end(&mut tree)?;
    let (start, size) = (
        number(&tree, STRUCTURE_OFFSET),
        number(&tree, STRUCTURE_SIZE),
    );
    let (names, names_size) = (number(&tree, NAMES_OFFSET), number(&tree, NAMES_SIZE));
    let mut structure = Vec::new();
    let mut place = start;
    let mut cores = 0;
    while place < start + size {
        let token = u32::try_from(number(&tree, place)).expect("a token is a word");
        let text = &tree[place + WORD..];
        let length = match token {
            BEGIN_NODE => {
                let name = text.iter().position(|byte| *byte == 0);
                name.expect("a name ends") + 1
            }
            PROPERTY => 2 * WORD + number(&tree, place + WORD),
            _ => 0,
        };
        let end = place + WORD + length.next_multiple_of(WORD);
        structure.extend(&tree[place..end]);
        if token == BEGIN_NODE && text.starts_with(b"cpu@") {
            let capacity = if cores < slow {
                CAPACITY_OF_SLOW
            } else {
                CAPACITY_OF_FAST
            };
            let name = u32::try_from(names_size).expect("a size fits");
            let property = [PROPERTY, 4, name, capacity];
            structure.extend(property.iter().flat_map(|word| word.to_be_bytes()));
            cores += 1;
        }
        place = end;
    }
    let mut mixed = tree[..start].to_vec();
    mixed.extend(&structure);
    let new_names = mixed.len();
    mixed.extend(&tree[names..names + names_size]);
    mixed.extend(NAME);
    let total = mixed.len();
    set(&mut mixed, TOTAL_SIZE, total);
    set(&mut mixed, NAMES_OFFSET, new_names);
    set(&mut mixed, NAMES_SIZE, names_size + NAME.len());
    set(&mut mixed, STRUCTURE_SIZE, structure.len());
    io::stdout().write_all(&mixed)
}
