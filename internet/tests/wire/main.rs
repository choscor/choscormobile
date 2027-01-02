use choscormobile_internet::connection::{End, Read};
use choscormobile_internet::internet::{Addresses, Reach};
use choscormobile_internet::lines::{Problem, State};
use choscormobile_internet::places::Ticket;
use choscormobile_internet::wire::{
    LONGEST_HOST, MOST_BYTES_AT_ONCE, Request, addresses_from_words, addresses_to_words,
    count_from_words, count_to_words, opened_from_words, opened_to_words, read_from_words,
    read_to_words, state_from_words, state_to_words,
};
use std::net::{Ipv4Addr, Ipv6Addr};

const ENDS: [End; 6] = [
    End::Finished,
    End::Refused,
    End::NoAnswer,
    End::Reset,
    End::Lost,
    End::Abandoned,
];
const PROBLEMS: [Problem; 7] = [
    Problem::NoSuchName,
    Problem::NoNameServer,
    Problem::NoNetwork,
    Problem::NotAllowed,
    Problem::TooMany,
    Problem::NoAnswer,
    Problem::Refused,
];

#[test]
fn every_request_arrives_as_it_was_sent() {
    let (owner, line) = (u64::MAX, Ticket(u32::MAX));
    let open = |port, reach| Request::Open {
        owner,
        port,
        reach,
        host_bytes: LONGEST_HOST,
    };
    for request in [
        Request::Describe,
        open(u16::MAX, Reach::Internet),
        open(443, Reach::NearbyToo),
        Request::State { owner, line },
        Request::Write {
            owner,
            line,
            count: MOST_BYTES_AT_ONCE,
        },
        Request::Read {
            owner,
            line,
            room: 1,
        },
        Request::Finish { owner, line },
        Request::Close { owner, line },
        Request::CloseAll { owner },
    ] {
        assert_eq!(Request::from_words(request.to_words()), Some(request));
    }
}

#[test]
fn every_answer_arrives_as_it_was_sent() {
    let states = [State::Opening, State::Open]
        .into_iter()
        .chain(PROBLEMS.map(State::Failed))
        .chain(ENDS.map(State::Ended));
    for state in states.map(Some).chain([None]) {
        assert_eq!(state_from_words(state_to_words(state)), state);
    }
    let reads = [Read::Bytes(0), Read::Bytes(MOST_BYTES_AT_ONCE)]
        .into_iter()
        .chain([Read::NothingYet, Read::Finished])
        .chain(ENDS.map(Read::Ended));
    for read in reads.map(Some).chain([None]) {
        assert_eq!(read_from_words(read_to_words(read)), read);
    }
    for opened in PROBLEMS.map(Err).into_iter().chain([Ok(Ticket(7))]) {
        assert_eq!(opened_from_words(opened_to_words(opened)), Some(opened));
    }
    for count in [None, Some(0), Some(900)] {
        assert_eq!(count_from_words(count_to_words(count)), count);
    }
}

#[test]
fn requests_beyond_a_limit_are_refused() {
    let too_many = MOST_BYTES_AT_ONCE as u64 + 1;
    for words in [
        [0, 0, 0, 0],
        [9, 0, 0, 0],
        [2, 1, 443, LONGEST_HOST as u64 + 1],
        [2, 1, 1 << 17, 4],
        [3, 1, 1 << 32, 0],
        [4, 1, 1, too_many],
        [5, 1, 1, too_many],
        [5, 1, 1, u64::MAX],
    ] {
        assert_eq!(Request::from_words(words), None, "{words:?}");
    }
    assert_eq!(read_from_words([1, too_many, 0, 0]), None);
    assert_eq!(state_from_words([3, 7, 0, 0]), None);
}

#[test]
fn addresses_arrive_as_they_were_sent() {
    let edges = [0, 1, u32::MAX].map(Ipv4Addr::from).map(Some);
    let wide = [0, 1, 1 << 64, u128::MAX].map(Ipv6Addr::from).map(Some);
    for v4 in edges.into_iter().chain([None]) {
        for v6 in wide.into_iter().chain([None]) {
            let sent = Addresses { v4, v6 };
            assert_eq!(addresses_from_words(addresses_to_words(sent)), sent);
        }
    }
    assert_eq!(addresses_from_words([0; 3]), Addresses::default());
}
