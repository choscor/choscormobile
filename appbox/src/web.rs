use choscormobile_app::{Access, Failure, Internet, Line, Received};
use choscormobile_internet::lines::Problem;
use choscormobile_internet::places::Ticket as Number;
use choscormobile_tls::channel::Failure as Distrust;
use choscormobile_tls::lines::{Pass, Read, Reason};
use choscormobile_tlsbox::client;
use choscormobile_user::kernel::Slot;
use choscormobile_user::layout::WINDOW_OF_INTERNET;
use choscormobile_user::shell::{Permission, Ticket, ask_to_connect};

const INTERNET: Slot = Slot(4);

#[derive(Default)]
pub struct Web {
    pub ticket: Option<Ticket>,
    pub is_picking: bool,
    service: Option<client::Internet>,
}

const fn failure(problem: Problem) -> Failure {
    match problem {
        Problem::NoSuchName => Failure::NoSuchName,
        Problem::NoNameServer | Problem::NoNetwork => Failure::NoNetwork,
        Problem::NotAllowed => Failure::NotAllowed,
        Problem::TooMany => Failure::TooMany,
        Problem::NoAnswer | Problem::Refused => Failure::NoAnswer,
    }
}

const fn cause(reason: Reason) -> Failure {
    match reason {
        Reason::Network(problem) => failure(problem),
        Reason::Encryption(Distrust::CutOff) => Failure::NoNetwork,
        Reason::Encryption(_) => Failure::NotTrusted,
    }
}

impl Web {
    pub const fn new(ticket: Option<Ticket>, is_picking: bool) -> Self {
        Self {
            ticket,
            is_picking,
            service: None,
        }
    }
}

impl Internet for Web {
    fn access(&mut self, asks_person: bool) -> Access {
        let Some(ticket) = self.ticket else {
            return Access::Refused;
        };
        match ask_to_connect(super::KEEPER, ticket, asks_person && !self.is_picking) {
            Some(Permission::Allowed { pass }) => {
                let mut service = client::Internet::new(INTERNET, WINDOW_OF_INTERNET, Pass(pass));
                service.close_all();
                self.service = Some(service);
                Access::Allowed
            }
            Some(Permission::Undecided) if !self.is_picking => Access::Undecided,
            Some(Permission::Refused | Permission::Undecided) => Access::Refused,
            None => Access::NotNow,
        }
    }

    fn open(&mut self, host: &str, port: u16) -> Result<Line, Failure> {
        let service = self.service.as_mut().ok_or(Failure::NotAllowed)?;
        let opened = service.open(host, port);
        opened.map(|line| Line(line.0)).map_err(failure)
    }

    fn write(&mut self, Line(line): Line, bytes: &[u8]) -> usize {
        let service = self.service.as_mut();
        service
            .and_then(|service| service.write(Number(line), bytes))
            .unwrap_or(0)
    }

    fn read(&mut self, Line(line): Line, into: &mut [u8]) -> Received {
        let service = self.service.as_mut();
        match service.and_then(|service| service.read(Number(line), into)) {
            Some(Read::Bytes(count)) => Received::Bytes(count),
            Some(Read::NothingYet) => Received::NothingYet,
            Some(Read::Finished) => Received::Finished,
            Some(Read::Failed(reason)) => Received::Failed(cause(reason)),
            None => Received::Failed(Failure::NoNetwork),
        }
    }

    fn close(&mut self, Line(line): Line) {
        if let Some(service) = &mut self.service {
            service.close(Number(line));
        }
    }
}
