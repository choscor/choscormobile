use std::collections::BTreeMap;

use choscormobile_app::{ArrivedText, Texts};
use choscormobile_modem::simulated::Network;
use choscormobile_sms::address::Address;
use choscormobile_sms::desk::Desk;
use choscormobile_sms::journal::Files;
use choscormobile_sms::outbox::State;
use choscormobile_sms::text::characters;

const MILLISECONDS_PER_SECOND: u64 = 1000;

#[derive(Default)]
struct Memory {
    files: BTreeMap<String, Vec<u8>>,
    deposits: Vec<Vec<u8>>,
}

pub struct SimulatedTexts {
    now: i64,
    network: Network,
    desk: Desk,
    memory: Memory,
    seen: (usize, Vec<(u32, State)>),
}

impl Files for Memory {
    fn names(&mut self) -> Option<Vec<String>> {
        Some(self.files.keys().cloned().collect())
    }

    fn load(&mut self, name: &str) -> Option<Vec<u8>> {
        self.files.get(name).cloned()
    }

    fn save(&mut self, name: &str, contents: &[u8]) -> bool {
        self.files.insert(name.to_owned(), contents.to_vec());
        true
    }

    fn remove(&mut self, name: &str) {
        self.files.remove(name);
    }

    fn deposit(&mut self, contents: &[u8]) -> bool {
        self.deposits.push(contents.to_vec());
        true
    }

    fn deposits(&mut self) -> Option<Vec<Vec<u8>>> {
        Some(self.deposits.clone())
    }

    fn clear_deposits(&mut self) -> bool {
        self.deposits.clear();
        true
    }
}

impl SimulatedTexts {
    #[must_use]
    pub fn new(milliseconds: u64) -> Self {
        let now = seconds(milliseconds);
        let mut texts = Self {
            now,
            network: Network::new(now),
            desk: Desk::default(),
            memory: Memory::default(),
            seen: (0, Vec::new()),
        };
        texts.desk.unlock(&mut texts.memory);
        texts
    }

    pub fn pass_time(&mut self, milliseconds: u64) -> bool {
        self.now = seconds(milliseconds);
        self.network.set_time(self.now);
        self.work();
        while self.network.next_due().is_some_and(|due| due <= self.now) {
            self.work();
        }
        let seen = (self.desk.waiting(), self.desk.states().collect());
        let has_changed = seen != self.seen;
        self.seen = seen;
        has_changed
    }

    pub fn next_change(&self, milliseconds: u64) -> Option<u32> {
        let due = u64::try_from(self.network.next_due()?).ok()?;
        let wait = (due * MILLISECONDS_PER_SECOND).saturating_sub(milliseconds);
        Some(u32::try_from(wait).unwrap_or(u32::MAX))
    }

    pub fn waiting(&self) -> u32 {
        u32::try_from(self.desk.waiting()).unwrap_or(u32::MAX)
    }

    fn work(&mut self) {
        while self
            .desk
            .work(self.now, &mut self.network, &mut self.memory)
        {}
    }
}

const fn seconds(milliseconds: u64) -> i64 {
    (milliseconds / MILLISECONDS_PER_SECOND).cast_signed()
}

impl Texts for SimulatedTexts {
    fn send(&mut self, number: &str, text: &str) -> Option<u32> {
        let to = Address::parse(number)?;
        let sent = self.desk.send(to, text, &mut self.memory).ok();
        self.work();
        sent
    }

    fn state(&mut self, sent: u32) -> Option<&'static str> {
        self.desk.state_of(sent).map(State::name)
    }

    fn next(&mut self) -> Option<ArrivedText> {
        let text = self.desk.next_text(self.now)?;
        let first = text.parts.first()?;
        Some(ArrivedText {
            key: first.record,
            from: first.message.from.to_string(),
            unix_seconds: first.message.sent_at.map_or(self.now, |at| at.unix_seconds),
            text: characters(text.parts.iter().map(|part| &part.message.body)).collect(),
            is_whole: text.is_whole,
        })
    }

    fn keep(&mut self, key: u32) -> bool {
        let text = self.desk.next_text(self.now);
        let is_kept = text
            .filter(|text| text.key() == Some(key))
            .is_some_and(|text| self.desk.forget(&text, &mut self.memory));
        self.seen.0 = self.desk.waiting();
        is_kept
    }
}
