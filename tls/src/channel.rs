use crate::provider::{Fill, provider};
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;
use core::fmt::{self, Debug, Formatter};
use core::time::Duration;
use rustls::client::{Resumption, UnbufferedClientConnection};
use rustls::pki_types::{CertificateDer, ServerName, TrustAnchor, UnixTime};
use rustls::time_provider::TimeProvider;
use rustls::unbuffered::{ConnectionState, EncodeError, EncryptError, UnbufferedStatus};
use rustls::version::TLS13;
use rustls::{AlertDescription, CertificateError, ClientConfig, Error, RootCertStore};
use webpki::anchor_from_trusted_cert;
use zeroize::Zeroizing;

pub const MOST_INCOMING: usize = 80 << 10;
pub const MOST_TO_SEND: usize = 40 << 10;
pub const MOST_TO_READ: usize = 32 << 10;
const LARGEST_PART: usize = 16 << 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    NotTrusted,
    WrongName,
    OutOfDate,
    TooOld,
    Broken,
    CutOff,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Read {
    Bytes(usize),
    NothingYet,
    Finished,
    Failed(Failure),
}

#[derive(Clone)]
pub struct Trust(Arc<ClientConfig>);

pub struct Channel {
    connection: UnbufferedClientConnection,
    incoming: Vec<u8>,
    to_send: Vec<u8>,
    to_read: Zeroizing<Vec<u8>>,
    is_open: bool,
    finish: Finish,
    have_they_finished: bool,
    failure: Option<Failure>,
}

struct Clock(fn() -> u64);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Finish {
    NotAsked,
    Asked,
    Sent,
}

enum Step {
    Again,
    Rest,
}

impl Trust {
    #[must_use]
    pub fn in_known_authorities(fill: Fill, unix_seconds: fn() -> u64) -> Option<Self> {
        Self::in_authorities(webpki_roots::TLS_SERVER_ROOTS.to_vec(), fill, unix_seconds)
    }

    #[must_use]
    pub fn in_known_authorities_and(
        certificate: &[u8],
        fill: Fill,
        unix_seconds: fn() -> u64,
    ) -> Option<Self> {
        let mut roots = webpki_roots::TLS_SERVER_ROOTS.to_vec();
        if !certificate.is_empty() {
            let certificate = CertificateDer::from(certificate);
            let root = anchor_from_trusted_cert(&certificate).ok()?;
            roots.push(root.to_owned());
        }
        Self::in_authorities(roots, fill, unix_seconds)
    }

    #[must_use]
    pub fn in_authorities(
        roots: Vec<TrustAnchor<'static>>,
        fill: Fill,
        unix_seconds: fn() -> u64,
    ) -> Option<Self> {
        let roots = RootCertStore { roots };
        let clock = Arc::new(Clock(unix_seconds));
        let mut config = ClientConfig::builder_with_details(Arc::new(provider(fill)), clock)
            .with_protocol_versions(&[&TLS13])
            .ok()?
            .with_root_certificates(roots)
            .with_no_client_auth();
        config.resumption = Resumption::disabled();
        Some(Self(Arc::new(config)))
    }
}

impl Channel {
    #[must_use]
    pub fn open(trust: &Trust, host: &str) -> Option<Self> {
        let name = ServerName::try_from(host).ok()?.to_owned();
        let connection = UnbufferedClientConnection::new(trust.0.clone(), name).ok()?;
        let mut channel = Self {
            connection,
            incoming: Vec::new(),
            to_send: Vec::new(),
            to_read: Zeroizing::default(),
            is_open: false,
            finish: Finish::NotAsked,
            have_they_finished: false,
            failure: None,
        };
        channel.go_on();
        Some(channel)
    }

    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.is_open && self.failure.is_none()
    }

    #[must_use]
    pub const fn failure(&self) -> Option<Failure> {
        self.failure
    }

    #[must_use]
    pub const fn room_to_receive(&self) -> usize {
        MOST_INCOMING - self.incoming.len()
    }

    pub fn receive(&mut self, bytes: &[u8]) -> usize {
        let taken = bytes.len().min(self.room_to_receive());
        self.incoming.extend_from_slice(&bytes[..taken]);
        self.go_on();
        taken
    }

    pub fn network_ended(&mut self) {
        if !self.have_they_finished {
            self.fail(Failure::CutOff);
        }
    }

    #[must_use]
    pub fn to_send(&self) -> &[u8] {
        &self.to_send
    }

    pub fn sent(&mut self, count: usize) {
        self.to_send.drain(..count.min(self.to_send.len()));
    }

    pub fn write(&mut self, bytes: &[u8]) -> usize {
        if !self.is_open() || self.finish != Finish::NotAsked || self.to_send.len() > LARGEST_PART {
            return 0;
        }
        let part = &bytes[..bytes.len().min(LARGEST_PART)];
        let mut sealed = vec![0; MOST_TO_SEND - self.to_send.len()];
        let used = match self.connection.process_tls_records(&mut []).state {
            Ok(ConnectionState::WriteTraffic(mut traffic)) => {
                traffic.encrypt(part, &mut sealed).ok()
            }
            _ => None,
        };
        used.map_or(0, |used| {
            self.to_send.extend_from_slice(&sealed[..used]);
            part.len()
        })
    }

    pub fn read(&mut self, into: &mut [u8]) -> Read {
        let count = into.len().min(self.to_read.len());
        if count > 0 {
            into[..count].copy_from_slice(&self.to_read[..count]);
            self.to_read.drain(..count);
            self.go_on();
            return Read::Bytes(count);
        }
        match self.failure {
            _ if !self.to_read.is_empty() => Read::Bytes(0),
            Some(failure) => Read::Failed(failure),
            None if self.have_they_finished => Read::Finished,
            None => Read::NothingYet,
        }
    }

    pub fn finish(&mut self) {
        if self.finish == Finish::NotAsked {
            self.finish = Finish::Asked;
        }
        self.go_on();
    }

    fn fail(&mut self, failure: Failure) {
        self.failure.get_or_insert(failure);
        self.incoming = Vec::new();
    }

    fn go_on(&mut self) {
        while self.failure.is_none() && self.to_read.len() < MOST_TO_READ {
            match self.step() {
                Ok(Step::Again) => {}
                Ok(Step::Rest) => break,
                Err(failure) => self.fail(failure),
            }
        }
    }

    fn step(&mut self) -> Result<Step, Failure> {
        let UnbufferedStatus { mut discard, state } =
            self.connection.process_tls_records(&mut self.incoming);
        let step = match state.map_err(|error| reason(&error))? {
            ConnectionState::ReadTraffic(mut traffic) => {
                while let Some(record) = traffic.next_record() {
                    let record = record.map_err(|error| reason(&error))?;
                    discard += record.discard;
                    self.to_read.extend_from_slice(record.payload);
                }
                Step::Again
            }
            ConnectionState::EncodeTlsData(mut data) => {
                append(&mut self.to_send, |room| match data.encode(room) {
                    Ok(used) => Ok(used),
                    Err(EncodeError::InsufficientSize(size)) => Err(Some(size.required_size)),
                    Err(EncodeError::AlreadyEncoded) => Err(None),
                })?;
                Step::Again
            }
            ConnectionState::TransmitTlsData(data) => {
                data.done();
                Step::Again
            }
            ConnectionState::WriteTraffic(mut traffic) => {
                self.is_open = true;
                if self.finish == Finish::Asked {
                    self.finish = Finish::Sent;
                    append(&mut self.to_send, |room| {
                        match traffic.queue_close_notify(room) {
                            Ok(used) => Ok(used),
                            Err(EncryptError::InsufficientSize(size)) => {
                                Err(Some(size.required_size))
                            }
                            Err(EncryptError::EncryptExhausted) => Err(None),
                        }
                    })?;
                }
                Step::Rest
            }
            ConnectionState::PeerClosed => {
                let is_news = !self.have_they_finished;
                self.have_they_finished = true;
                if is_news { Step::Again } else { Step::Rest }
            }
            ConnectionState::Closed => {
                self.have_they_finished = true;
                Step::Rest
            }
            ConnectionState::BlockedHandshake => Step::Rest,
            _ => return Err(Failure::Broken),
        };
        self.incoming.drain(..discard);
        Ok(step)
    }
}

fn append(
    to_send: &mut Vec<u8>,
    mut write: impl FnMut(&mut [u8]) -> Result<usize, Option<usize>>,
) -> Result<(), Failure> {
    let needed = match write(&mut []) {
        Ok(_) => return Ok(()),
        Err(needed) => needed.ok_or(Failure::Broken)?,
    };
    let before = to_send.len();
    if needed > MOST_TO_SEND - before.min(MOST_TO_SEND) {
        return Err(Failure::Broken);
    }
    to_send.resize(before + needed, 0);
    let used = write(&mut to_send[before..]).map_err(|_| Failure::Broken)?;
    to_send.truncate(before + used);
    Ok(())
}

const fn reason(error: &Error) -> Failure {
    match error {
        Error::InvalidCertificate(
            CertificateError::NotValidForName | CertificateError::NotValidForNameContext { .. },
        ) => Failure::WrongName,
        Error::InvalidCertificate(
            CertificateError::Expired
            | CertificateError::ExpiredContext { .. }
            | CertificateError::NotValidYet
            | CertificateError::NotValidYetContext { .. },
        ) => Failure::OutOfDate,
        Error::InvalidCertificate(_) => Failure::NotTrusted,
        Error::PeerIncompatible(_)
        | Error::AlertReceived(
            AlertDescription::ProtocolVersion | AlertDescription::HandshakeFailure,
        ) => Failure::TooOld,
        _ => Failure::Broken,
    }
}

impl TimeProvider for Clock {
    fn current_time(&self) -> Option<UnixTime> {
        Some(UnixTime::since_unix_epoch(Duration::from_secs((self.0)())))
    }
}

impl Debug for Clock {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Clock")
    }
}
