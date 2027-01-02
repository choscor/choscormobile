use crate::phone;
use choscormobile_kcore::device_tree::find_property;
use choscormobile_kcore::random::{Generator, SEED_BYTES};

pub fn take() -> Generator {
    let Some(tree) = phone::description() else {
        return Generator::WITHOUT_SEED;
    };
    let Some(place) = find_property(tree, b"chosen", b"rng-seed") else {
        return Generator::WITHOUT_SEED;
    };
    let stored = &mut tree[place];
    let generator = match stored.first_chunk::<SEED_BYTES>() {
        Some(seed) => Generator::from_seed(seed),
        None => Generator::WITHOUT_SEED,
    };
    stored.fill(0);
    generator
}
