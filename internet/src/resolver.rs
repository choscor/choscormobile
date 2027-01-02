use crate::dns::{Answer, Family, Question, SERVER_PORT};
use crate::name::Name;
use crate::random::Random;
use crate::time::{Milliseconds, Moment};
use crate::udp::Ports;
use core::net::IpAddr;

const TRIES: u8 = 6;
const FIRST_WAIT: Milliseconds = 1_000;

#[derive(Clone, Copy, Debug)]
enum State {
    Asks { next_at: Moment },
    Knows(Answer),
}

#[derive(Clone, Copy, Debug)]
pub struct Lookup {
    question: Question,
    port: u16,
    server: Option<IpAddr>,
    tries: u8,
    state: State,
}

impl Lookup {
    #[must_use]
    pub const fn start(name: Name, family: Family, now: Moment) -> Self {
        Self {
            question: Question {
                number: 0,
                name,
                family,
            },
            port: 0,
            server: None,
            tries: 0,
            state: State::Asks { next_at: now },
        }
    }

    #[must_use]
    pub const fn answer(&self) -> Option<&Answer> {
        match &self.state {
            State::Asks { .. } => None,
            State::Knows(answer) => Some(answer),
        }
    }

    #[must_use]
    pub const fn wakes_at(&self) -> Option<Moment> {
        match self.state {
            State::Asks { next_at } => Some(next_at),
            State::Knows(_) => None,
        }
    }

    #[must_use]
    pub fn next_server(&self, servers: &[IpAddr]) -> Option<IpAddr> {
        let server = servers.iter().cycle().nth(self.tries.into());
        server.copied().filter(|_| self.tries < TRIES)
    }

    pub fn next_question(
        &mut self,
        servers: &[IpAddr],
        now: Moment,
        random: &mut impl Random,
    ) -> Option<(IpAddr, Ports, Question)> {
        if self.wakes_at().is_none_or(|at| at > now) {
            return None;
        }
        let Some(server) = self.next_server(servers) else {
            self.state = State::Knows(Answer::ServerFailed);
            return None;
        };
        self.question.number = random.two();
        self.port = random.port();
        self.server = Some(server);
        let wait = FIRST_WAIT << (self.tries / 2);
        self.tries += 1;
        self.state = State::Asks {
            next_at: now.after(wait),
        };
        let ports = Ports {
            from: self.port,
            to: SERVER_PORT,
        };
        Some((server, ports, self.question))
    }

    pub fn receive(&mut self, from: IpAddr, ports: Ports, message: &[u8], now: Moment) {
        let is_expected = self.server == Some(from)
            && ports.from == SERVER_PORT
            && ports.to == self.port
            && self.wakes_at().is_some();
        if !is_expected {
            return;
        }
        match self.question.read_answer(message) {
            None => {}
            Some(Answer::ServerFailed) => {
                self.server = None;
                self.state = State::Asks { next_at: now };
            }
            Some(answer) => self.state = State::Knows(answer),
        }
    }
}
