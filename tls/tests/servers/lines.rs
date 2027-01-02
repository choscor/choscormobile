use crate::server::{Authority, Identity, NOW, Server, trust_at};
use choscormobile_internet::connection::{End, Read as NetworkRead};
use choscormobile_internet::internet::Reach;
use choscormobile_internet::lines::{MOST_LINES_OF_ONE, Problem, State as NetworkState, Wanted};
use choscormobile_internet::places::Ticket;
use choscormobile_internet::time::Moment;
use choscormobile_tls::channel::Failure;
use choscormobile_tls::lines::{
    LONGEST_OPENING, Lines, MOST_PLACES, MOST_ROUNDS, Network, Pass, Read, Reason, State,
};
use std::collections::HashMap;
use std::io::{ErrorKind, Read as _, Write as _};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::thread::sleep;
use std::time::{Duration, Instant};

const HOST: &str = "www.example.vn";
const PASS: Pass = Pass(77);
const SECRET: &[u8] = b"nobody else may read this\n";
const START: Moment = Moment(5_000);
const MOST_WAITING: Duration = Duration::from_secs(20);

#[derive(Default)]
struct Computer {
    streams: HashMap<(u64, u32), TcpStream>,
    last_ticket: u32,
    sent: Vec<u8>,
    opened: Vec<(u64, String, Reach)>,
    reads: usize,
    sent_when_finished: Vec<usize>,
    is_flooding: bool,
}

impl Network for Computer {
    fn open(&mut self, owner: u64, wanted: Wanted<'_>) -> Result<Ticket, Problem> {
        let stream =
            TcpStream::connect(("127.0.0.1", wanted.port)).map_err(|_| Problem::Refused)?;
        stream.set_nonblocking(true).unwrap();
        self.last_ticket += 1;
        self.streams.insert((owner, self.last_ticket), stream);
        self.opened
            .push((owner, wanted.host.to_owned(), wanted.reach));
        Ok(Ticket(self.last_ticket))
    }

    fn state(&mut self, owner: u64, line: Ticket) -> Option<NetworkState> {
        self.streams
            .get(&(owner, line.0))
            .map(|_| NetworkState::Open)
    }

    fn write(&mut self, owner: u64, line: Ticket, bytes: &[u8]) -> Option<usize> {
        let count = self.streams.get(&(owner, line.0))?.write(bytes).ok()?;
        self.sent.extend_from_slice(&bytes[..count]);
        Some(count)
    }

    fn read(&mut self, owner: u64, line: Ticket, into: &mut [u8]) -> Option<NetworkRead> {
        self.reads += 1;
        let mut stream = self.streams.get(&(owner, line.0))?;
        if self.is_flooding {
            let empty_handshake_news = [22, 3, 3, 0, 1];
            into[..5].copy_from_slice(&empty_handshake_news);
            return Some(NetworkRead::Bytes(1));
        }
        Some(match stream.read(into) {
            Ok(0) => NetworkRead::Finished,
            Ok(count) => NetworkRead::Bytes(count),
            Err(error) if error.kind() == ErrorKind::WouldBlock => NetworkRead::NothingYet,
            Err(_) => NetworkRead::Ended(End::Reset),
        })
    }

    fn finish(&mut self, owner: u64, line: Ticket) {
        self.sent_when_finished.push(self.sent.len());
        drop(self.streams[&(owner, line.0)].shutdown(Shutdown::Write));
    }

    fn close(&mut self, owner: u64, line: Ticket) {
        self.streams.remove(&(owner, line.0));
    }

    fn close_all(&mut self, owner: u64) {
        self.streams.retain(|(of, _), _| *of != owner);
    }
}

struct Setting {
    _identity: Identity,
    server: Server,
    lines: Lines<Computer>,
}

fn setting() -> Setting {
    let authority = Authority::new("P-256");
    let identity = authority.identity("P-256", HOST, NOW);
    let server = Server::echoing(&identity, &[]);
    let lines = Lines::new(Computer::default(), trust_at(&authority, NOW));
    server.wait_until_it_listens();
    Setting {
        _identity: identity,
        server,
        lines,
    }
}

fn wait_for<Value>(
    lines: &mut Lines<Computer>,
    mut look: impl FnMut(&mut Lines<Computer>) -> Option<Value>,
) -> Value {
    let give_up = Instant::now() + MOST_WAITING;
    loop {
        lines.work(START);
        if let Some(value) = look(lines) {
            return value;
        }
        assert!(Instant::now() < give_up);
        sleep(Duration::from_millis(1));
    }
}

fn settled(lines: &mut Lines<Computer>, place: usize, line: Ticket) -> State {
    wait_for(lines, |lines| {
        let state = lines.state(place, line).unwrap();
        (state != State::Opening).then_some(state)
    })
}

fn answer(lines: &mut Lines<Computer>, place: usize, line: Ticket) -> Vec<u8> {
    let mut all = Vec::new();
    wait_for(lines, |lines| {
        let mut part = [0; 64];
        if let Read::Bytes(count) = lines.read(place, line, &mut part).unwrap() {
            all.extend_from_slice(&part[..count]);
        }
        all.ends_with(b"\n").then(|| all.clone())
    })
}

fn reversed(line: &[u8]) -> Vec<u8> {
    let (_, text) = line.split_last().unwrap();
    text.iter().rev().chain(b"\n").copied().collect()
}

#[test]
fn nobody_connects_without_permission() {
    let Setting {
        server,
        mut lines,
        _identity,
    } = setting();
    for place in [0, 3, MOST_PLACES, usize::MAX] {
        let opened = lines.open(place, HOST, server.port(), START);
        assert_eq!(opened, Err(Problem::NotAllowed));
    }
    lines.allow(MOST_PLACES, Reach::Internet, PASS);
    lines.allow(3, Reach::Internet, PASS);
    for place in [0, MOST_PLACES] {
        let opened = lines.open(place, HOST, server.port(), START);
        assert_eq!(opened, Err(Problem::NotAllowed));
    }
    assert_eq!(lines.network().opened.len(), 0);
    assert!(lines.open(3, HOST, server.port(), START).is_ok());
    lines.allow(4, Reach::NearbyToo, PASS);
    assert!(lines.open(4, HOST, server.port(), START).is_ok());
    let opened = &lines.network().opened;
    assert_eq!(opened[0], (4, HOST.to_owned(), Reach::Internet));
    assert_eq!(opened[1], (5, HOST.to_owned(), Reach::NearbyToo));
}

#[test]
fn the_network_sees_only_encrypted_bytes_and_other_apps_see_nothing() {
    let Setting {
        server,
        mut lines,
        _identity,
    } = setting();
    lines.allow(0, Reach::Internet, PASS);
    lines.allow(1, Reach::Internet, PASS);
    let line = lines.open(0, HOST, server.port(), START).unwrap();
    assert_eq!(lines.wakes_at(), Some(START.after(LONGEST_OPENING)));
    assert_eq!(lines.write(0, line, SECRET), Some(0));
    assert_eq!(settled(&mut lines, 0, line), State::Open);
    assert!(lines.take_news(0));
    assert!(!lines.take_news(0) && !lines.take_news(1));
    assert_eq!(lines.wakes_at(), None);
    assert_eq!(lines.write(0, line, SECRET), Some(SECRET.len()));
    assert_eq!(lines.state(1, line), None);
    assert_eq!(lines.write(1, line, SECRET), None);
    assert_eq!(lines.read(1, line, &mut [0; 64]), None);
    lines.finish(1, line);
    lines.close(1, line);
    lines.close_all(1);
    lines.forbid(1);
    assert_eq!(answer(&mut lines, 0, line), reversed(SECRET));
    let sent = &lines.network().sent;
    assert!(sent.len() > SECRET.len());
    for part in [&SECRET[..8], &reversed(SECRET)[..8]] {
        assert!(!sent.windows(part.len()).any(|bytes| bytes == part));
    }
    let before = lines.network().sent.len();
    assert_eq!(lines.network().sent_when_finished.len(), 0);
    lines.finish(0, line);
    let end = wait_for(&mut lines, |lines| {
        let read = lines.read(0, line, &mut [0; 64])?;
        (read != Read::NothingYet).then_some(read)
    });
    assert_eq!(end, Read::Finished);
    let all = lines.network().sent.len();
    assert!(all > before);
    assert_eq!(lines.network().sent_when_finished, [all]);
    lines.close(0, line);
    assert_eq!(lines.state(0, line), None);
    assert!(lines.network().streams.is_empty());
}

#[test]
fn taking_the_permission_away_closes_every_line_at_once() {
    let Setting {
        server,
        mut lines,
        _identity,
    } = setting();
    lines.allow(0, Reach::Internet, PASS);
    lines.allow(1, Reach::Internet, PASS);
    let line = lines.open(0, HOST, server.port(), START).unwrap();
    let other = lines.open(1, HOST, server.port(), START).unwrap();
    assert_eq!(settled(&mut lines, 0, line), State::Open);
    lines.forbid(0);
    assert_eq!(lines.state(0, line), None);
    assert_eq!(lines.network().streams.len(), 1);
    let again = lines.open(0, HOST, server.port(), START);
    assert_eq!(again, Err(Problem::NotAllowed));
    assert_eq!(settled(&mut lines, 1, other), State::Open);
}

#[test]
fn one_app_has_a_fixed_share_of_lines() {
    let Setting {
        server,
        mut lines,
        _identity,
    } = setting();
    for place in 0..MOST_PLACES {
        lines.allow(place, Reach::Internet, PASS);
    }
    for _ in 0..MOST_LINES_OF_ONE {
        assert!(lines.open(0, HOST, server.port(), START).is_ok());
    }
    let one_more = lines.open(0, HOST, server.port(), START);
    assert_eq!(one_more, Err(Problem::TooMany));
    assert!(lines.open(1, HOST, server.port(), START).is_ok());
}

#[test]
fn a_server_that_never_greets_is_given_up() {
    let silent = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = silent.local_addr().unwrap().port();
    let authority = Authority::new("P-256");
    let mut lines = Lines::new(Computer::default(), trust_at(&authority, NOW));
    lines.allow(2, Reach::Internet, PASS);
    let line = lines.open(2, HOST, port, START).unwrap();
    let end = START.after(LONGEST_OPENING);
    lines.work(Moment(end.0 - 1));
    assert_eq!(lines.state(2, line), Some(State::Opening));
    lines.take_news(2);
    lines.work(end);
    let reason = Reason::Network(Problem::NoAnswer);
    assert_eq!(lines.state(2, line), Some(State::Failed(reason)));
    assert_eq!(lines.read(2, line, &mut [0; 8]), Some(Read::Failed(reason)));
    assert!(lines.take_news(2));
    assert_eq!(lines.wakes_at(), None);
    assert!(lines.network().streams.is_empty());
}

#[test]
fn a_network_that_starts_afresh_ends_old_lines_and_never_mixes_them_with_new_ones() {
    let Setting {
        server,
        mut lines,
        _identity,
    } = setting();
    lines.allow(0, Reach::Internet, PASS);
    let old = lines.open(0, HOST, server.port(), START).unwrap();
    assert_eq!(settled(&mut lines, 0, old), State::Open);
    *lines.network() = Computer::default();
    let new = lines.open(0, HOST, server.port(), START).unwrap();
    assert_ne!(old, new);
    let lost = State::Failed(Reason::Encryption(Failure::CutOff));
    assert_eq!(settled(&mut lines, 0, new), State::Open);
    assert_eq!(lines.state(0, old), Some(lost));
    assert_eq!(lines.write(0, new, SECRET), Some(SECRET.len()));
    assert_eq!(answer(&mut lines, 0, new), reversed(SECRET));
}

#[test]
fn a_flood_takes_a_fixed_amount_of_work_at_once() {
    let Setting {
        server,
        mut lines,
        _identity,
    } = setting();
    lines.allow(0, Reach::Internet, PASS);
    let line = lines.open(0, HOST, server.port(), START).unwrap();
    lines.network().is_flooding = true;
    for _ in 0..100 {
        let before = lines.network().reads;
        if !lines.work(START) {
            break;
        }
        assert!(lines.network().reads - before <= MOST_ROUNDS);
    }
    let broken = State::Failed(Reason::Encryption(Failure::Broken));
    assert_eq!(lines.state(0, line), Some(broken));
    assert!(lines.network().streams.is_empty());
}

#[test]
fn only_the_newest_pass_of_a_place_opens_it() {
    let authority = Authority::new("P-256");
    let mut lines = Lines::new(Computer::default(), trust_at(&authority, NOW));
    assert!(!lines.is_allowed(0, PASS) && !lines.is_allowed(MOST_PLACES, PASS));
    lines.allow(0, Reach::Internet, PASS);
    assert!(lines.is_allowed(0, PASS));
    assert!(!lines.is_allowed(1, PASS) && !lines.is_allowed(0, Pass(0)));
    lines.allow(0, Reach::Internet, Pass(78));
    assert!(lines.is_allowed(0, Pass(78)) && !lines.is_allowed(0, PASS));
    lines.forbid(0);
    assert!(!lines.is_allowed(0, Pass(78)));
}
