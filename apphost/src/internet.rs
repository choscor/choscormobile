use std::collections::BTreeMap;
use std::net::{Ipv4Addr, Ipv6Addr};

use crate::network::Network;
use choscormobile_app::{Access, Failure, Internet, Line, Received};

const PART_BYTES: usize = 1000;

#[derive(Default)]
pub struct SimulatedInternet {
    servers: BTreeMap<String, Vec<u8>>,
    lines: BTreeMap<u32, Open>,
    last_line: u32,
    pub network: Option<Network>,
    pub asked: Vec<(String, String)>,
    pub v4: Option<Ipv4Addr>,
    pub v6: Option<Ipv6Addr>,
}

struct Open {
    host: String,
    asked: Vec<u8>,
    answer: Vec<u8>,
}

pub struct ForApp<'a> {
    pub internet: &'a mut SimulatedInternet,
    pub decision: Option<bool>,
    pub is_picking: bool,
    pub asks_person: bool,
}

impl SimulatedInternet {
    #[must_use]
    pub fn at(address: Ipv4Addr) -> Self {
        Self {
            v4: Some(address),
            ..Self::default()
        }
    }

    pub fn serve(&mut self, host: &str, answer: &[u8]) {
        self.servers.insert(host.to_owned(), answer.to_vec());
    }
}

fn path_asked(asked: &[u8]) -> Option<&str> {
    let end = asked.windows(2).position(|two| two == b"\r\n")?;
    str::from_utf8(&asked[..end]).ok()?.split(' ').nth(1)
}

impl Internet for ForApp<'_> {
    fn access(&mut self, asks_person: bool) -> Access {
        match self.decision {
            Some(true) => Access::Allowed,
            Some(false) => Access::Refused,
            None if self.is_picking => Access::Refused,
            None => {
                self.asks_person = asks_person;
                Access::Undecided
            }
        }
    }

    fn open(&mut self, host: &str, port: u16) -> Result<Line, Failure> {
        if self.decision != Some(true) {
            return Err(Failure::NotAllowed);
        }
        if let Some(network) = &mut self.internet.network {
            let line = self.internet.last_line + 1;
            network.open(line, host, port)?;
            self.internet.last_line = line;
            return Ok(Line(line));
        }
        if self.internet.servers.is_empty() {
            return Err(Failure::NoNetwork);
        }
        let folder = format!("{host}/");
        let servers = &self.internet.servers;
        if !servers
            .keys()
            .any(|place| place == host || place.starts_with(&folder))
        {
            return Err(Failure::NoSuchName);
        }
        let open = Open {
            host: host.to_owned(),
            asked: Vec::new(),
            answer: servers.get(host).cloned().unwrap_or_default(),
        };
        self.internet.last_line += 1;
        self.internet.lines.insert(self.internet.last_line, open);
        Ok(Line(self.internet.last_line))
    }

    fn write(&mut self, Line(line): Line, bytes: &[u8]) -> usize {
        if let Some(network) = &mut self.internet.network {
            return network.write(line, bytes);
        }
        let Some(open) = self.internet.lines.get_mut(&line) else {
            return 0;
        };
        let count = bytes.len().min(PART_BYTES);
        open.asked.extend(&bytes[..count]);
        if let Some(path) = path_asked(&open.asked) {
            let place = format!("{}{path}", open.host);
            if let Some(answer) = self.internet.servers.get(&place) {
                open.answer.clone_from(answer);
            }
        }
        count
    }

    fn read(&mut self, Line(line): Line, into: &mut [u8]) -> Received {
        if let Some(network) = &mut self.internet.network {
            return network.read(line, into);
        }
        let Some(open) = self.internet.lines.get_mut(&line) else {
            return Received::Failed(Failure::NoNetwork);
        };
        if open.answer.is_empty() {
            return Received::NothingYet;
        }
        let count = open.answer.len().min(into.len()).min(PART_BYTES);
        into[..count].copy_from_slice(&open.answer[..count]);
        open.answer.drain(..count);
        Received::Bytes(count)
    }

    fn close(&mut self, Line(line): Line) {
        if let Some(network) = &mut self.internet.network {
            network.close(line);
        }
        if let Some(open) = self.internet.lines.remove(&line) {
            let asked = String::from_utf8_lossy(&open.asked).into_owned();
            self.internet.asked.push((open.host, asked));
        }
    }
}
