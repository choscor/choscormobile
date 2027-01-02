#![no_std]
#![no_main]

extern crate alloc;

use alloc::vec;
use choscormobile_internet::internet::Reach;
use choscormobile_internet::lines::Problem;
use choscormobile_internet::places::Ticket;
use choscormobile_kcore::system::Status;
use choscormobile_tls::channel::Failure;
use choscormobile_tls::lines::{Pass, Read, Reason, State};
use choscormobile_tls::wire::{MOST_BYTES_AT_ONCE, Permission};
use choscormobile_tlsbox::client::{Internet, Permissions};
use choscormobile_user::clock::{ticks, ticks_per_second};
use choscormobile_user::heap::Heap;
use choscormobile_user::kernel::{Slot, power_off, restart, stop, wait_for_notice};
use choscormobile_user::layout::WINDOW_OF_INTERNET;
use choscormobile_user::shared::Shared;
use choscormobile_user::text::Console;
use core::fmt::{Display, Write as _};

const OWN_REQUESTS: Slot = Slot(0);
const CONSOLE: Slot = Slot(1);
const POWER: Slot = Slot(2);
const APP: Slot = Slot(3);
const OTHER_APP: Slot = Slot(4);
const PERMISSIONS: Slot = Slot(5);
const NETWORK_SUPERVISION: Slot = Slot(6);
const SERVICE_SUPERVISION: Slot = Slot(7);
const PASS: Pass = Pass(0x0123_4567_89AB_CDEF);
const PLACE: usize = 0;
const OTHER_PLACE: usize = 1;
const SITE: &str = "10.0.2.101";
const SITE_WITH_ANOTHER_NAME: &str = "10.0.2.102";
const SITE_THAT_NOBODY_KNOWS: &str = "10.0.2.103";
const PORT: u16 = 443;
const QUESTION: &[u8] = b"GET /file HTTP/1.0\r\n\r\n";
const LINE_OF_FILE: &[u8] = b"The phone reads this over an encrypted line.\n";
const FILE_BYTES: usize = 1 << 20;
const PART_BYTES: usize = 4096;
const MOST_SECONDS: u64 = 20;

#[global_allocator]
static HEAP: Heap = Heap::new();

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
    let mut app = Internet::new(APP, WINDOW_OF_INTERNET, PASS);
    let mut other = Internet::new(OTHER_APP, WINDOW_OF_INTERNET + MOST_BYTES_AT_ONCE, PASS);
    check_permission(&mut checks, &mut app, &mut other);
    check_servers(&mut checks, &mut app);
    check_file(&mut checks, &mut app, &mut other);
    check_restarts(&mut checks, &mut app);
    power_off(POWER, checks.all_passed);
}

fn allow(place: usize) -> bool {
    Permissions(PERMISSIONS).set(Permission::Allow {
        place,
        reach: Reach::NearbyToo,
        pass: PASS,
    })
}

fn forbid(place: usize) -> bool {
    Permissions(PERMISSIONS).set(Permission::Forbid { place })
}

fn milliseconds_since(start: u64, now: u64) -> u64 {
    (now - start) * 1_000 / ticks_per_second()
}

fn wait_until<Value>(mut is_there: impl FnMut() -> Option<Value>) -> Option<Value> {
    let give_up = ticks() + MOST_SECONDS * ticks_per_second();
    while ticks() < give_up {
        if let Some(value) = is_there() {
            return Some(value);
        }
        let look_again = (ticks() + ticks_per_second() / 2).min(give_up);
        wait_for_notice(OWN_REQUESTS, look_again);
    }
    None
}

fn settles(app: &Internet, line: Ticket) -> Option<State> {
    wait_until(|| app.state(line).filter(|state| *state != State::Opening))
}

fn opens(app: &mut Internet) -> Option<Ticket> {
    wait_until(|| {
        let line = app.open(SITE, PORT).ok()?;
        if settles(app, line) == Some(State::Open) {
            return Some(line);
        }
        app.close(line);
        None
    })
}

fn check_permission(checks: &mut Checks, app: &mut Internet, other: &mut Internet) {
    checks.record(
        "an app without permission can't connect",
        app.open(SITE, PORT) == Err(Problem::NotAllowed)
            && other.open(SITE, PORT) == Err(Problem::NotAllowed),
    );
    let asks_itself = Permissions(APP).set(Permission::Allow {
        place: PLACE,
        reach: Reach::Internet,
        pass: PASS,
    });
    checks.record(
        "an app can't give itself the permission",
        !asks_itself && app.open(SITE, PORT) == Err(Problem::NotAllowed),
    );
    checks.record(
        "one app gets the permission, and the other still can't connect",
        allow(PLACE) && opens(app).is_some() && other.open(SITE, PORT) == Err(Problem::NotAllowed),
    );
    let mut newcomer = Internet::new(APP, WINDOW_OF_INTERNET, Pass(0));
    checks.record(
        "an app in the same place without the pass can't connect",
        newcomer.open(SITE, PORT) == Err(Problem::NotAllowed),
    );
    app.close_all();
}

fn check_servers(checks: &mut Checks, app: &mut Internet) {
    let mut failure = |host| {
        let line = app.open(host, PORT).ok()?;
        let state = settles(app, line);
        app.close(line);
        state
    };
    let failed = |failure| Some(State::Failed(Reason::Encryption(failure)));
    checks.record(
        "a server with the certificate of another is refused",
        failure(SITE_WITH_ANOTHER_NAME) == failed(Failure::WrongName),
    );
    checks.record(
        "a server that no known authority vouches for is refused",
        failure(SITE_THAT_NOBODY_KNOWS) == failed(Failure::NotTrusted),
    );
}

fn reads_file(app: &mut Internet, line: Ticket) -> bool {
    if app.write(line, QUESTION) != Some(QUESTION.len()) {
        return false;
    }
    let mut part = [0; PART_BYTES];
    let mut received = 0;
    let is_right = wait_until(|| {
        loop {
            let count = match app.read(line, &mut part) {
                Some(Read::Bytes(count)) => count,
                Some(Read::NothingYet) => return None,
                Some(Read::Finished | Read::Failed(_)) | None => return Some(false),
            };
            let is_right = part[..count].iter().enumerate().all(|(offset, byte)| {
                *byte == LINE_OF_FILE[(received + offset) % LINE_OF_FILE.len()]
            });
            if !is_right {
                return Some(false);
            }
            received += count;
            if received >= FILE_BYTES {
                return Some(received == FILE_BYTES);
            }
        }
    });
    is_right == Some(true)
}

fn check_file(checks: &mut Checks, app: &mut Internet, other: &mut Internet) {
    let started = ticks();
    let line = opens(app);
    let opened = ticks();
    checks.record(
        format_args!(
            "an encrypted line to a server opens in {} ms",
            milliseconds_since(started, opened)
        ),
        line.is_some(),
    );
    let Some(line) = line else {
        return;
    };
    checks.record(
        "another app with the permission can't see, read or close the line",
        allow(OTHER_PLACE) && {
            other.close(line);
            other.close_all();
            other.state(line).is_none()
                && other.write(line, QUESTION).is_none()
                && other.read(line, &mut [0; 8]).is_none()
                && app.state(line) == Some(State::Open)
        },
    );
    let started = ticks();
    let is_right = reads_file(app, line);
    checks.record(
        format_args!(
            "{} KiB arrive unchanged and decrypted in {} ms",
            FILE_BYTES >> 10,
            milliseconds_since(started, ticks())
        ),
        is_right,
    );
    checks.record(
        "nothing that an app read is left when its place gets another app",
        is_right && !is_window_empty() && allow(PLACE) && is_window_empty(),
    );
    checks.record(
        "the lines of an app end when its place gets another app",
        app.state(line).is_none() && app.read(line, &mut [0; 8]).is_none(),
    );
}

fn is_window_empty() -> bool {
    let window = Shared::new(WINDOW_OF_INTERNET, MOST_BYTES_AT_ONCE);
    let mut bytes = vec![0; MOST_BYTES_AT_ONCE];
    window.load(&mut bytes);
    bytes.iter().all(|byte| *byte == 0)
}

fn check_restarts(checks: &mut Checks, app: &mut Internet) {
    let line = opens(app);
    checks.record(
        "taking the permission away closes the lines of an app at once",
        line.is_some_and(|line| {
            let refused = State::Failed(Reason::Network(Problem::NotAllowed));
            forbid(PLACE)
                && app.state(line) == Some(refused)
                && app.open(SITE, PORT) == Err(Problem::NotAllowed)
        }),
    );
    let line = allow(PLACE).then(|| opens(app)).flatten();
    checks.record(
        "a restart of the network service ends a line, and a new one works",
        line.is_some_and(|line| {
            stop(NETWORK_SUPERVISION) == Status::Completed
                && restart(NETWORK_SUPERVISION, 0) == Status::Completed
                && opens(app).is_some_and(|new| reads_file(app, new))
                && matches!(app.state(line), Some(State::Failed(_)))
        }),
    );
    checks.record(
        "after a restart of the encryption nobody has the permission",
        stop(SERVICE_SUPERVISION) == Status::Completed
            && restart(SERVICE_SUPERVISION, 0) == Status::Completed
            && app.open(SITE, PORT) == Err(Problem::NotAllowed)
            && allow(PLACE)
            && opens(app).is_some_and(|line| reads_file(app, line)),
    );
}
