use crate::home::{Dice, Habits, Home, LEASE_SECONDS, PHONE, Seen};
use choscormobile_internet::connection::{End, Read};
use choscormobile_internet::dns::Family;
use choscormobile_internet::internet::Reach;
use choscormobile_internet::lines::{Lines, MOST_LINES, MOST_LINES_OF_ONE, Problem, State, Wanted};
use choscormobile_internet::places::Ticket;
use choscormobile_internet::tcp::Mark;
use choscormobile_internet::time::Moment;

const APP: u64 = 7;
const OTHER_APP: u64 = 8;
const SECOND: u64 = 1_000;
const SITE: Wanted<'static> = Wanted {
    host: "www.example.vn",
    port: 443,
    reach: Reach::Internet,
};

type Phone = Home<Lines<Dice>>;

fn ready(habits: Habits) -> Phone {
    let mut home = Home::with(Lines::start(PHONE, Dice(0x5EED), Moment(0)), habits);
    home.run_until(20 * SECOND);
    home.seen.clear();
    home.has_news();
    home
}

impl Phone {
    fn open(&mut self, owner: u64, wanted: Wanted<'_>) -> Result<Ticket, Problem> {
        let line = self.phone.open(owner, wanted, Moment(self.now));
        self.exchange();
        line
    }

    fn has_news(&mut self) -> bool {
        self.phone.has_news(Moment(self.now))
    }

    fn state(&mut self, line: Ticket) -> State {
        self.phone.state(APP, line).unwrap()
    }

    fn wait(&mut self, milliseconds: u64) {
        self.run_until(self.now + milliseconds);
    }

    fn write(&mut self, line: Ticket, words: &[u8]) {
        let connection = self.phone.connection(APP, line).unwrap();
        assert_eq!(connection.write(words), words.len());
        self.exchange();
    }

    fn read(&mut self, line: Ticket) -> (Read, Vec<u8>) {
        let mut room = vec![0; 64];
        let now = Moment(self.now);
        let connection = self.phone.connection(APP, line).unwrap();
        let read = connection.read(&mut room, now);
        room.truncate(if let Read::Bytes(count) = read {
            count
        } else {
            0
        });
        self.exchange();
        (read, room)
    }

    fn segments(&self, mark: Mark) -> usize {
        self.count(|seen| matches!(seen, Seen::Segment(seen, _) if *seen == mark))
    }
}

#[test]
fn a_line_to_a_name_carries_words_both_ways() {
    let mut home = ready(Habits::GOOD);
    let line = home.open(APP, SITE).unwrap();
    assert_eq!(home.state(line), State::Open);
    assert_eq!(home.segments(Mark::Start), 1);
    assert!(home.has_news());
    assert!(!home.has_news());
    home.write(line, b"hello");
    assert!(home.has_news());
    assert_eq!(home.read(line), (Read::Bytes(5), b"hello".to_vec()));
    assert_eq!(home.read(line).0, Read::NothingYet);
    assert!(!home.has_news());
    home.write(line, b"again");
    assert!(home.has_news());
    home.phone.connection(APP, line).unwrap().finish();
    home.exchange();
    assert_eq!(home.read(line).0, Read::Bytes(5));
    assert_eq!(home.read(line).0, Read::Finished);
    home.phone.close(APP, line);
    home.exchange();
    assert_eq!(home.phone.state(APP, line), None);
    assert_eq!(home.segments(Mark::Reset), 0);
}

#[test]
fn a_new_or_lost_address_is_news_once() {
    let lines = Lines::start(PHONE, Dice(0x5EED), Moment(0));
    let mut home = Home::with(lines, Habits::SILENT);
    assert!(home.has_news(), "no address yet");
    assert!(!home.has_news());
    home.habits = Habits::GOOD;
    home.run_until(20 * SECOND);
    assert!(home.has_news());
    assert!(!home.has_news());
    home.habits = Habits::SILENT;
    home.run_until((LEASE_SECONDS + 1) * SECOND);
    assert!(home.has_news());
    assert!(!home.has_news());
}

#[test]
fn a_silent_server_on_one_kind_of_address_does_not_hold_up_the_line() {
    for family in [Family::V4, Family::V6] {
        let mut home = ready(Habits {
            silent_servers: Some(family),
            ..Habits::GOOD
        });
        let line = home.open(APP, SITE).unwrap();
        home.wait(300);
        assert_eq!(home.state(line), State::Open, "{family:?}");
    }
}

#[test]
fn several_silent_addresses_of_one_kind_do_not_hold_up_the_other_kind() {
    for family in [Family::V4, Family::V6] {
        let mut home = ready(Habits {
            silent_servers: Some(family),
            copies: 4,
            ..Habits::GOOD
        });
        let line = home.open(APP, SITE).unwrap();
        home.wait(300);
        assert_eq!(home.state(line), State::Open, "{family:?}");
    }
}

#[test]
fn a_late_answer_is_used_while_an_earlier_address_stays_silent() {
    for (silent, late) in [(Family::V4, Family::V6), (Family::V6, Family::V4)] {
        let mut home = ready(Habits {
            silent_servers: Some(silent),
            unanswered: Some(late),
            ..Habits::GOOD
        });
        let line = home.open(APP, SITE).unwrap();
        home.wait(600);
        assert_eq!(home.state(line), State::Opening);
        home.habits.unanswered = None;
        home.wait(SECOND);
        assert_eq!(home.state(line), State::Open, "{late:?}");
    }
}

#[test]
fn a_refused_address_is_followed_at_once_by_the_next() {
    for family in [Family::V4, Family::V6] {
        let mut home = ready(Habits {
            refuses: Some(family),
            ..Habits::GOOD
        });
        let line = home.open(APP, SITE).unwrap();
        home.wait(1);
        assert_eq!(home.state(line), State::Open, "{family:?}");
    }
}

#[test]
fn a_missing_answer_about_one_kind_of_address_does_not_hold_up_the_line() {
    for family in [Family::V4, Family::V6] {
        let mut home = ready(Habits {
            unanswered: Some(family),
            ..Habits::GOOD
        });
        let line = home.open(APP, SITE).unwrap();
        home.wait(50);
        assert_eq!(home.state(line), State::Open, "{family:?}");
        home.seen.clear();
        home.wait(60 * SECOND);
        assert_eq!(home.count(|seen| matches!(seen, Seen::NameAsked { .. })), 0);
    }
}

#[test]
fn every_failed_line_says_why_and_then_rests() {
    let silent = Habits {
        answers_names: false,
        ..Habits::GOOD
    };
    let mut home = ready(silent);
    let line = home.open(APP, SITE).unwrap();
    home.has_news();
    home.wait(60 * SECOND);
    assert_eq!(home.state(line), State::Failed(Problem::NoNameServer));
    assert!(home.has_news());

    let mut home = ready(Habits::GOOD);
    home.habits.silent_servers = Some(Family::V4);
    home.habits.refuses = Some(Family::V6);
    let line = home.open(APP, SITE).unwrap();
    assert_eq!(home.state(line), State::Opening);
    home.wait(300 * SECOND);
    assert_eq!(home.state(line), State::Failed(Problem::Refused));
    home.seen.clear();
    home.wait(300 * SECOND);
    assert!(home.seen.is_empty(), "{:?}", home.seen);

    let mut home = Home::with(Lines::start(PHONE, Dice(0x5EED), Moment(0)), Habits::SILENT);
    home.run_until(20 * SECOND);
    assert_eq!(home.open(APP, SITE), Err(Problem::NoNetwork));
}

#[test]
fn nearby_devices_are_out_of_reach_by_address() {
    let mut home = ready(Habits::GOOD);
    for host in ["10.0.2.2", "192.168.1.1", "fe80::1"] {
        let line = home.open(APP, Wanted { host, ..SITE }).unwrap();
        assert_eq!(home.state(line), State::Failed(Problem::NotAllowed));
        home.phone.close(APP, line);
        let nearby = Wanted {
            host,
            reach: Reach::NearbyToo,
            ..SITE
        };
        let line = home.open(APP, nearby).unwrap();
        assert_eq!(home.state(line), State::Open, "{host}");
        home.phone.close(APP, line);
    }
    for host in ["", "no name", "127.0.0.1", "0.0.0.0", "::1", "10.0.2.15"] {
        let nearby = Wanted {
            host,
            reach: Reach::NearbyToo,
            ..SITE
        };
        let is_open = home
            .open(APP, nearby)
            .is_ok_and(|line| home.state(line) == State::Open);
        assert!(!is_open, "{host}");
    }
}

#[test]
fn one_app_can_neither_use_up_all_lines_nor_touch_the_lines_of_another() {
    let mut home = ready(Habits::GOOD);
    let lines: Vec<_> = (0..MOST_LINES_OF_ONE)
        .map(|_| home.open(APP, SITE).unwrap())
        .collect();
    for line in &lines {
        home.wait(SECOND);
        assert_eq!(home.state(*line), State::Open);
    }
    assert_eq!(home.open(APP, SITE), Err(Problem::TooMany));
    let other = home.open(OTHER_APP, SITE).unwrap();
    assert_eq!(home.phone.state(OTHER_APP, other), Some(State::Open));
    assert_eq!(home.phone.state(OTHER_APP, lines[0]), None);
    home.phone.close(OTHER_APP, lines[0]);
    home.phone.close_all(APP);
    home.exchange();
    assert_eq!(home.phone.state(APP, lines[0]), None);
    assert_eq!(home.phone.state(OTHER_APP, other), Some(State::Open));
    assert_eq!(home.segments(Mark::Reset), MOST_LINES_OF_ONE);
}

#[test]
fn lines_opened_all_at_once_all_open_in_the_end() {
    let mut home = ready(Habits {
        silent_servers: Some(Family::V6),
        ..Habits::GOOD
    });
    let now = Moment(home.now);
    let owners = u64::try_from(MOST_LINES / MOST_LINES_OF_ONE).unwrap();
    let lines: Vec<_> = (0..owners)
        .flat_map(|owner| [owner; MOST_LINES_OF_ONE])
        .map(|owner| (owner, home.phone.open(owner, SITE, now).unwrap()))
        .collect();
    assert_eq!(home.phone.open(owners, SITE, now), Err(Problem::TooMany));
    home.wait(60 * SECOND);
    for (owner, line) in lines {
        assert_eq!(home.phone.state(owner, line), Some(State::Open));
    }
}

#[test]
fn closing_a_line_while_it_opens_leaves_nothing_behind() {
    for habits in [
        Habits {
            answers_names: false,
            ..Habits::GOOD
        },
        Habits {
            silent_servers: Some(Family::V6),
            ..Habits::GOOD
        },
    ] {
        let mut home = ready(habits);
        let line = home.open(APP, SITE).unwrap();
        home.phone.close(APP, line);
        home.exchange();
        home.seen.clear();
        home.wait(120 * SECOND);
        assert!(home.seen.is_empty(), "{:?}", home.seen);
        assert!(!home.has_news());
    }
}

#[test]
fn a_line_that_breaks_says_so() {
    let mut home = ready(Habits::GOOD);
    let line = home.open(APP, SITE).unwrap();
    home.has_news();
    home.habits.silent_servers = Some(Family::V6);
    let connection = home.phone.connection(APP, line).unwrap();
    assert_eq!(connection.write(b"anyone?"), 7);
    home.wait(1_200 * SECOND);
    assert_eq!(home.state(line), State::Ended(End::Lost));
    assert!(home.has_news());
    assert_eq!(home.read(line).0, Read::Ended(End::Lost));
}
