use choscormobile_internet::internet::Reach;
use choscormobile_internet::lines::Problem;
use choscormobile_internet::places::Ticket;
use choscormobile_internet::wire::PROBLEMS;
use choscormobile_tls::channel::Failure;
use choscormobile_tls::lines::{MOST_PLACES, Pass, Read, Reason, State};
use choscormobile_tls::wire::{
    LONGEST_HOST, MOST_BYTES_AT_ONCE, Permission, Request, opened_from_words, opened_to_words,
    read_from_words, read_to_words, state_from_words, state_to_words,
};

const PASS: Pass = Pass(u64::MAX);
const LINE: Ticket = Ticket(u32::MAX);

fn reasons() -> Vec<Reason> {
    let failures = [
        Failure::NotTrusted,
        Failure::WrongName,
        Failure::OutOfDate,
        Failure::TooOld,
        Failure::Broken,
        Failure::CutOff,
    ];
    let problems = PROBLEMS.map(Reason::Network);
    problems
        .into_iter()
        .chain(failures.map(Reason::Encryption))
        .collect()
}

#[test]
fn every_request_arrives_as_it_was_sent() {
    for request in [
        Request::Open {
            port: u16::MAX,
            host_bytes: LONGEST_HOST,
        },
        Request::State { line: LINE },
        Request::Write {
            line: LINE,
            count: MOST_BYTES_AT_ONCE,
        },
        Request::Read {
            line: LINE,
            room: 0,
        },
        Request::Finish { line: LINE },
        Request::Close { line: LINE },
        Request::CloseAll,
    ] {
        assert_eq!(
            Request::from_words(request.to_words(PASS)),
            Some((request, PASS))
        );
    }
    for permission in [
        Permission::Allow {
            place: 0,
            reach: Reach::Internet,
            pass: PASS,
        },
        Permission::Allow {
            place: MOST_PLACES - 1,
            reach: Reach::NearbyToo,
            pass: PASS,
        },
        Permission::Forbid { place: 1 },
    ] {
        assert_eq!(
            Permission::from_words(permission.to_words()),
            Some(permission)
        );
    }
}

#[test]
fn every_answer_arrives_as_it_was_sent() {
    let failed = reasons().into_iter().map(State::Failed);
    for state in [State::Opening, State::Open].into_iter().chain(failed) {
        assert_eq!(state_from_words(state_to_words(Some(state))), Some(state));
    }
    let failed = reasons().into_iter().map(Read::Failed);
    let most = Read::Bytes(MOST_BYTES_AT_ONCE);
    for read in [most, Read::NothingYet, Read::Finished]
        .into_iter()
        .chain(failed)
    {
        assert_eq!(read_from_words(read_to_words(Some(read))), Some(read));
    }
    for opened in [Ok(LINE), Err(Problem::NotAllowed), Err(Problem::TooMany)] {
        assert_eq!(opened_from_words(opened_to_words(opened)), Some(opened));
    }
    assert_eq!(state_from_words(state_to_words(None)), None);
    assert_eq!(read_from_words(read_to_words(None)), None);
}

#[test]
fn sizes_and_places_beyond_the_limits_are_refused() {
    let long = MOST_BYTES_AT_ONCE + 1;
    for request in [
        Request::Open {
            port: 1,
            host_bytes: LONGEST_HOST + 1,
        },
        Request::Write {
            line: LINE,
            count: long,
        },
        Request::Read {
            line: LINE,
            room: long,
        },
    ] {
        assert_eq!(Request::from_words(request.to_words(PASS)), None);
    }
    assert_eq!(
        read_from_words(read_to_words(Some(Read::Bytes(long)))),
        None
    );
    assert_eq!(Request::from_words([2, 1 << 32, 0, 0]), None);
    assert_eq!(Request::from_words([1, 1 << 16, 3, 0]), None);
    let place = MOST_PLACES;
    let reach = Reach::Internet;
    for permission in [
        Permission::Allow {
            place,
            reach,
            pass: PASS,
        },
        Permission::Forbid { place },
    ] {
        assert_eq!(Permission::from_words(permission.to_words()), None);
    }
    assert_eq!(Permission::from_words([1, 0, 2, 0]), None);
    for kind in [0, 8, u64::MAX] {
        assert_eq!(Request::from_words([kind; 4]), None);
        assert_eq!(Permission::from_words([kind, 0, 0, 0]), None);
    }
}
