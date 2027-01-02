use alloc::collections::BTreeMap;
use alloc::vec::Vec;

const ENTRY_BYTES: usize = 5;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Connections(BTreeMap<u32, bool>);

impl Connections {
    #[must_use]
    pub fn may_connect(&self, app: u32) -> Option<bool> {
        self.0.get(&app).copied()
    }

    pub fn decide(&mut self, app: u32, is_allowed: bool) -> bool {
        self.0.insert(app, is_allowed) != Some(is_allowed)
    }

    pub fn forget(&mut self, app: u32) -> bool {
        self.0.remove(&app).is_some()
    }

    #[must_use]
    pub fn word(&self, app: u32) -> &'static str {
        match self.may_connect(app) {
            Some(true) => "allowed",
            Some(false) => "refused",
            None => "",
        }
    }

    #[must_use]
    pub fn pack(&self) -> Vec<u8> {
        let entries = self.0.iter();
        entries
            .flat_map(|(app, is_allowed)| {
                let [first, second, third, fourth] = app.to_le_bytes();
                [first, second, third, fourth, u8::from(*is_allowed)]
            })
            .collect()
    }

    #[must_use]
    pub fn unpack(bytes: &[u8]) -> Option<Self> {
        let (entries, []) = bytes.as_chunks::<ENTRY_BYTES>() else {
            return None;
        };
        let mut all = BTreeMap::new();
        for [number @ .., is_allowed] in entries {
            let app = u32::from_le_bytes(*number);
            let is_allowed = match is_allowed {
                0 => false,
                1 => true,
                _ => return None,
            };
            let is_next = all.last_key_value().is_none_or(|(last, _)| *last < app);
            if !is_next {
                return None;
            }
            all.insert(app, is_allowed);
        }
        Some(Self(all))
    }
}
