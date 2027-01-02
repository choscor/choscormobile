use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, BufRead as _, BufReader, ErrorKind, Read as _, Write as _};
use std::net::{TcpStream, ToSocketAddrs as _};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use choscormobile_app::{Failure, Received};
use choscormobile_tls::channel::{Channel, Failure as Broken, Read, Trust};

const PATIENCE: Duration = Duration::from_secs(15);
const PART_BYTES: usize = 16 << 10;
const MOST_LINES: usize = 8;
const LONGEST_ANSWER_OF_PROXY: u64 = 8 << 10;

pub struct Network {
    trust: Trust,
    proxy: Option<String>,
    lines: BTreeMap<u32, Connection>,
}

enum Way {
    Opening(Receiver<Result<TcpStream, Failure>>),
    Open(TcpStream),
    Closed(Failure),
}

struct Connection {
    way: Way,
    channel: Channel,
}

fn fill(bytes: &mut [u8]) -> bool {
    File::open("/dev/urandom")
        .and_then(|mut source| source.read_exact(bytes))
        .is_ok()
}

fn unix_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

fn connect(host: &str, port: u16, proxy: Option<&str>) -> Result<TcpStream, Failure> {
    let places = match proxy {
        Some(proxy) => proxy.to_socket_addrs(),
        None => (host, port).to_socket_addrs(),
    };
    let places = places.map_err(|_| Failure::NoSuchName)?;
    let open = |place| TcpStream::connect_timeout(&place, PATIENCE).ok();
    let stream = places.into_iter().find_map(open).ok_or(Failure::NoAnswer)?;
    if proxy.is_some() {
        pass_proxy(&stream, host, port).map_err(|_| Failure::NoAnswer)?;
    }
    stream
        .set_nonblocking(true)
        .map_err(|_| Failure::NoNetwork)?;
    Ok(stream)
}

fn pass_proxy(mut stream: &TcpStream, host: &str, port: u16) -> io::Result<()> {
    stream.set_read_timeout(Some(PATIENCE))?;
    write!(
        stream,
        "CONNECT {host}:{port} HTTP/1.1\r\nHost: {host}:{port}\r\n\r\n"
    )?;
    let mut answer = BufReader::with_capacity(1, stream).take(LONGEST_ANSWER_OF_PROXY);
    let mut first = String::new();
    answer.read_line(&mut first)?;
    let mut line = first.clone();
    while !line.trim_end().is_empty() {
        line.clear();
        answer.read_line(&mut line)?;
    }
    if first.split(' ').nth(1) == Some("200") {
        Ok(())
    } else {
        Err(ErrorKind::ConnectionRefused.into())
    }
}

impl Network {
    #[must_use]
    pub fn new(authority: &[u8], proxy: Option<String>) -> Option<Self> {
        Some(Self {
            trust: Trust::in_known_authorities_and(authority, fill, unix_seconds)?,
            proxy,
            lines: BTreeMap::new(),
        })
    }

    pub fn open(&mut self, line: u32, host: &str, port: u16) -> Result<(), Failure> {
        if self.lines.len() >= MOST_LINES {
            return Err(Failure::TooMany);
        }
        let channel = Channel::open(&self.trust, host).ok_or(Failure::BadRequest)?;
        let (tell, hear) = mpsc::channel();
        let (host, proxy) = (host.to_owned(), self.proxy.clone());
        thread::spawn(move || tell.send(connect(&host, port, proxy.as_deref())));
        let way = Way::Opening(hear);
        self.lines.insert(line, Connection { way, channel });
        Ok(())
    }

    pub fn write(&mut self, line: u32, bytes: &[u8]) -> usize {
        self.lines.get_mut(&line).map_or(0, |line| {
            line.carry();
            let count = line.channel.write(bytes);
            line.carry();
            count
        })
    }

    pub fn read(&mut self, line: u32, into: &mut [u8]) -> Received {
        let Some(line) = self.lines.get_mut(&line) else {
            return Received::Failed(Failure::NoNetwork);
        };
        line.carry();
        match (line.channel.read(into), &line.way) {
            (Read::Bytes(count), _) => Received::Bytes(count),
            (Read::NothingYet, Way::Closed(failure)) => Received::Failed(*failure),
            (Read::NothingYet, _) => Received::NothingYet,
            (Read::Finished, _) => Received::Finished,
            (Read::Failed(Broken::CutOff), _) => Received::Failed(Failure::NoNetwork),
            (Read::Failed(_), _) => Received::Failed(Failure::NotTrusted),
        }
    }

    pub fn close(&mut self, line: u32) {
        self.lines.remove(&line);
    }
}

impl Connection {
    fn carry(&mut self) {
        if let Way::Opening(hear) = &self.way {
            self.way = match hear.try_recv() {
                Ok(Ok(stream)) => Way::Open(stream),
                Ok(Err(failure)) => Way::Closed(failure),
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => Way::Closed(Failure::NoNetwork),
            };
        }
        let Way::Open(stream) = &mut self.way else {
            return;
        };
        while !self.channel.to_send().is_empty() {
            match stream.write(self.channel.to_send()) {
                Ok(count) if count > 0 => self.channel.sent(count),
                _ => break,
            }
        }
        let mut part = vec![0; PART_BYTES.min(self.channel.room_to_receive())];
        if part.is_empty() {
            return;
        }
        match stream.read(&mut part) {
            Ok(0) => self.channel.network_ended(),
            Ok(count) => {
                self.channel.receive(&part[..count]);
            }
            Err(error)
                if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) => {}
            Err(_) => self.channel.network_ended(),
        }
    }
}
