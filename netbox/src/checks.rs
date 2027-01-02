#![no_std]
#![no_main]

use choscormobile_internet::connection::Read;
use choscormobile_internet::internet::Reach;
use choscormobile_internet::lines::{MOST_LINES_OF_ONE, Problem, State, Wanted};
use choscormobile_internet::places::Ticket;
use choscormobile_kcore::system::Status;
use choscormobile_netbox::NetworkService;
use choscormobile_user::clock::{ticks, ticks_per_second};
use choscormobile_user::heap::Heap;
use choscormobile_user::kernel::{Slot, power_off, restart, stop, wait_for_notice};
use choscormobile_user::text::Console;
use core::fmt::{Display, Write as _};
use core::net::Ipv4Addr;

const OWN_REQUESTS: Slot = Slot(0);
const CONSOLE: Slot = Slot(1);
const POWER: Slot = Slot(2);
const NETWORK: Slot = Slot(3);
const SERVICE_SUPERVISION: Slot = Slot(4);
const DRIVER_SUPERVISION: Slot = Slot(5);
const APP: u64 = 1;
const OTHER_APP: u64 = 2;
const OWN_ADDRESS: Ipv4Addr = Ipv4Addr::new(10, 0, 2, 15);
const ADDRESS_AMONG_STRANGERS: Ipv4Addr = Ipv4Addr::new(10, 0, 2, 99);
const ROUNDS_AMONG_STRANGERS: usize = 300;
const LONGEST_QUESTION: usize = 500;
const SECONDS_OF_REST: u64 = 10;
const MOST_SECONDS: u64 = 20;
const PART_BYTES: usize = 4096;
const TRANSFER_BYTES: usize = 1 << 20;
const ECHO: Wanted<'static> = Wanted {
    host: "10.0.2.100",
    port: 7,
    reach: Reach::NearbyToo,
};

#[global_allocator]
static HEAP: Heap = Heap::new();

const SITE: Wanted<'static> = Wanted {
    host: "www.example.vn",
    port: 443,
    reach: Reach::Internet,
};

choscormobile_user::program!(main);

struct Checks {
    console: Console,
    all_passed: bool,
}

impl Checks {
    fn record(&mut self, name: impl Display, passed: bool) {
        let verdict = if passed { "ok    " } else { "FAILED" };
        let _ = writeln!(self.console, "  {verdict} {name}");
        self.all_passed &= passed;
    }
}

fn main(_: u64) {
    let mut checks = Checks {
        console: Console(CONSOLE),
        all_passed: true,
    };
    let mut network = NetworkService::new(NETWORK);
    let address = gets_address(&network);
    checks.record(
        format_args!("the network gives the phone an address: {address:?}"),
        address.is_some(),
    );
    if address == Some(ADDRESS_AMONG_STRANGERS) {
        check_strangers(&mut checks, &mut network);
    } else {
        check_refusals(&mut checks, &mut network);
        check_transfers(&mut checks, &mut network);
        check_restarts(&mut checks, &mut network);
    }
    power_off(POWER, checks.all_passed);
}

fn wait_until<Value>(mut is_there: impl FnMut() -> Option<Value>) -> Option<Value> {
    let give_up = ticks() + MOST_SECONDS * ticks_per_second();
    loop {
        if let Some(value) = is_there() {
            return Some(value);
        }
        let look_again = (ticks() + ticks_per_second() / 2).min(give_up);
        wait_for_notice(OWN_REQUESTS, look_again);
        if ticks() >= give_up {
            return None;
        }
    }
}

fn gets_address(network: &NetworkService) -> Option<Ipv4Addr> {
    wait_until(|| network.addresses()?.v4)
}

fn settles(network: &NetworkService, line: Ticket) -> Option<State> {
    wait_until(|| {
        let state = network.state(APP, line)?;
        (state != State::Opening).then_some(state)
    })
}

fn opens(network: &mut NetworkService) -> Option<Ticket> {
    opens_to(network, ECHO)
}

fn opens_to(network: &mut NetworkService, wanted: Wanted<'_>) -> Option<Ticket> {
    let line = network.open(APP, wanted).ok()?;
    (settles(network, line) == Some(State::Open)).then_some(line)
}

fn check_refusals(checks: &mut Checks, network: &mut NetworkService) {
    let mut outcome = |wanted| {
        let line = network.open(APP, wanted).ok()?;
        let state = settles(network, line);
        network.close(APP, line);
        state
    };
    checks.record(
        "a nearby device is out of reach without permission",
        outcome(Wanted {
            reach: Reach::Internet,
            ..ECHO
        }) == Some(State::Failed(Problem::NotAllowed)),
    );
    checks.record(
        "a closed port is reported as refused",
        outcome(Wanted { port: 9, ..ECHO }) == Some(State::Failed(Problem::Refused)),
    );
    let line = opens(network);
    checks.record(
        "another app can't see, read or close the line of an app",
        line.is_some_and(|line| {
            network.close(OTHER_APP, line);
            network.state(OTHER_APP, line).is_none()
                && network.write(OTHER_APP, line, b"x").is_none()
                && network.read(OTHER_APP, line, &mut [0; 8]).is_none()
                && network.state(APP, line) == Some(State::Open)
        }),
    );
    network.close_all(APP);
}

#[expect(clippy::cast_possible_truncation)]
const fn byte_at(place: usize, seed: usize) -> u8 {
    ((place * 31 + place / 251 + seed) % 256) as u8
}

struct Transfer {
    line: Ticket,
    seed: usize,
    sent: usize,
    received: usize,
}

impl Transfer {
    fn go_on(&mut self, network: &mut NetworkService, total: usize) -> Option<bool> {
        let mut part = [0; PART_BYTES];
        let count = part.len().min(total - self.sent);
        if count > 0 {
            for (offset, byte) in part[..count].iter_mut().enumerate() {
                *byte = byte_at(self.sent + offset, self.seed);
            }
            self.sent += network.write(APP, self.line, &part[..count])?;
        }
        let Read::Bytes(count) = network.read(APP, self.line, &mut part)? else {
            return Some(self.received == total);
        };
        let is_right = part[..count]
            .iter()
            .enumerate()
            .all(|(offset, byte)| *byte == byte_at(self.received + offset, self.seed));
        self.received += count;
        is_right.then_some(self.received == total)
    }
}

fn echoes(network: &mut NetworkService, lines: &[Ticket], total: usize) -> bool {
    let mut transfers = [const { None }; MOST_LINES_OF_ONE];
    for ((place, line), seed) in transfers.iter_mut().zip(lines).zip(1..) {
        *place = Some(Transfer {
            line: *line,
            seed,
            sent: 0,
            received: 0,
        });
    }
    let outcome = wait_until(|| {
        loop {
            let (mut are_done, mut moved) = (true, false);
            for transfer in transfers.iter_mut().flatten() {
                let before = (transfer.sent, transfer.received);
                match transfer.go_on(network, total) {
                    None => return Some(false),
                    Some(is_done) => are_done &= is_done,
                }
                moved |= before != (transfer.sent, transfer.received);
            }
            if are_done {
                return Some(true);
            }
            if !moved {
                return None;
            }
        }
    });
    outcome == Some(true)
}

fn check_transfers(checks: &mut Checks, network: &mut NetworkService) {
    let line = opens(network);
    let started = ticks();
    let is_echoed = line.is_some_and(|line| echoes(network, &[line], TRANSFER_BYTES));
    let milliseconds = (ticks() - started) * 1_000 / ticks_per_second();
    checks.record(
        format_args!(
            "{} KiB come back unchanged from another program, in {milliseconds} ms",
            TRANSFER_BYTES >> 10
        ),
        is_echoed,
    );
    checks.record(
        "both sides can finish a line",
        line.is_some_and(|line| {
            network.finish(APP, line);
            wait_until(|| {
                let read = network.read(APP, line, &mut [0; 8])?;
                (read != Read::NothingYet).then_some(read)
            }) == Some(Read::Finished)
        }),
    );
    network.close_all(APP);
    let mut lines = [Ticket(0); MOST_LINES_OF_ONE];
    let are_open = lines.iter_mut().all(|line| {
        opens(network).is_some_and(|opened| {
            *line = opened;
            true
        })
    });
    checks.record(
        format_args!("{MOST_LINES_OF_ONE} lines at once keep their bytes apart"),
        are_open && echoes(network, &lines, TRANSFER_BYTES >> 4),
    );
    checks.record(
        "an app can't open more lines than its share",
        network.open(APP, ECHO) == Err(Problem::TooMany),
    );
    network.close_all(APP);
}

fn check_restarts(checks: &mut Checks, network: &mut NetworkService) {
    let line = opens(network);
    checks.record(
        "a line survives a restart of the network driver",
        line.is_some_and(|line| {
            stop(DRIVER_SUPERVISION) == Status::Completed
                && restart(DRIVER_SUPERVISION, 0) == Status::Completed
                && echoes(network, &[line], PART_BYTES)
        }),
    );
    checks.record(
        "a restarted network service starts afresh",
        stop(SERVICE_SUPERVISION) == Status::Completed
            && network.addresses().is_none()
            && restart(SERVICE_SUPERVISION, 0) == Status::Completed
            && gets_address(network) == Some(OWN_ADDRESS)
            && line.is_some_and(|line| network.state(APP, line).is_none())
            && opens(network).is_some_and(|line| echoes(network, &[line], PART_BYTES)),
    );
}

fn check_strangers(checks: &mut Checks, network: &mut NetworkService) {
    checks.record(
        "the phone gives itself an address for IPv6",
        wait_until(|| network.addresses()?.v6).is_some(),
    );
    let line = opens_to(network, SITE);
    checks.record(
        "a server is found by its name among thousands of false packets",
        line.is_some(),
    );
    checks.record(
        format_args!("{ROUNDS_AMONG_STRANGERS} questions get the right answer among them"),
        line.is_some_and(|line| {
            (1..=ROUNDS_AMONG_STRANGERS)
                .all(|round| echoes(network, &[line], round % LONGEST_QUESTION + 1))
        }),
    );
    network.close_all(APP);
    let end = ticks() + SECONDS_OF_REST * ticks_per_second();
    while ticks() < end {
        wait_for_notice(OWN_REQUESTS, end);
    }
}
