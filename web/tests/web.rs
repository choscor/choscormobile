use choscormobile_web::{
    Address, Answer, Damage, Fetch, MOST_BODY_BYTES, MOST_BROWSED_BYTES, MOST_FIELDS,
    MOST_HEAD_BYTES, MOST_MOVES, Method, Next, Problem, Question, Reader, Refused, Unfit,
    is_tracker, without_codes,
};

fn read(method: Method, bytes: &[u8]) -> Result<Answer, Damage> {
    let mut reader = Reader::new(method);
    reader.receive(bytes)?;
    reader.finish()
}

fn get(bytes: &[u8]) -> Result<Answer, Damage> {
    read(Method::Get, bytes)
}

fn address(text: &str) -> Address {
    Address::read(text).unwrap()
}

fn question(method: Method, fields: &[(&str, &str)], body: &[u8]) -> Result<Question, Unfit> {
    let fields = fields
        .iter()
        .map(|(name, value)| ((*name).into(), (*value).into()));
    Question::new(method, fields.collect(), body.to_vec())
}

#[test]
fn addresses_are_read_and_open_ones_are_refused() {
    for (text, host, port, path) in [
        ("https://example.vn", "example.vn", 443, "/"),
        (
            "HTTPS://Example.VN/a/b?c=d#e",
            "example.vn",
            443,
            "/a/b?c=d",
        ),
        ("https://example.vn:8443?q", "example.vn", 8443, "/?q"),
        ("https://[2001:db8::1]:9/x", "2001:db8::1", 9, "/x"),
        ("https://10.0.2.101/", "10.0.2.101", 443, "/"),
    ] {
        let read = address(text);
        assert_eq!((read.host(), read.port(), read.path()), (host, port, path));
        assert_eq!(address(&read.to_text()), read);
    }
    for text in ["http://example.vn/", "HTTP://example.vn"] {
        assert_eq!(Address::read(text), Err(Refused::NotEncrypted));
    }
    for text in [
        "",
        "https://",
        "https:///path",
        "ftp://example.vn",
        "example.vn",
        "https://user@example.vn/",
        "https://user:word@example.vn/",
        "https://example.vn:0/",
        "https://example.vn:65536/",
        "https://example.vn:/",
        "https://example.vn:+1/",
        "https://[2001:db8::1/",
        "https://[example.vn]/",
        "https://example.vn\\@evil.vn/",
        "https://example.vn/a b",
        "https://example.vn/a\r\nHost: evil.vn",
        "https://ví-dụ.vn/",
    ] {
        assert_eq!(Address::read(text), Err(Refused::Malformed), "{text}");
    }
}

#[test]
fn a_move_is_followed_from_where_it_was_said() {
    let from = address("https://example.vn/a/b?c");
    for (target, to) in [
        ("/x", "https://example.vn/x"),
        ("x", "https://example.vn/a/x"),
        ("?x", "https://example.vn/a/b?x"),
        ("", "https://example.vn/a/b?c"),
        ("//other.vn/x", "https://other.vn/x"),
        ("https://other.vn:1", "https://other.vn:1/"),
        ("x?to=https://y", "https://example.vn/a/x?to=https://y"),
    ] {
        assert_eq!(from.moved_to(target).unwrap().to_text(), to);
    }
    assert_eq!(
        from.moved_to("http://example.vn/"),
        Err(Refused::NotEncrypted)
    );
    for target in ["javascript:x", "/a b", "//"] {
        assert_eq!(from.moved_to(target), Err(Refused::Malformed));
    }
}

#[test]
fn a_question_is_written_whole_and_nothing_can_be_slipped_in() {
    let asked = question(Method::Post, &[("Content-Type", "text/plain")], b"hi").unwrap();
    let expected = "POST /a?b HTTP/1.1\r\nHost: example.vn:8443\r\nUser-Agent: ChoscorMobile\r\nAccept-Encoding: identity\r\nConnection: close\r\nContent-Length: 2\r\nContent-Type: text/plain\r\n\r\nhi";
    let written = asked.to_bytes(&address("https://example.vn:8443/a?b"));
    assert_eq!(String::from_utf8(written).unwrap(), expected);
    for (name, value) in [
        ("Host", "evil.vn"),
        ("content-length", "9"),
        ("Transfer-Encoding", "chunked"),
        ("", "x"),
        ("a b", "x"),
        ("a:", "x"),
        ("a", "x\r\nb: c"),
        ("a", "x\n"),
        ("a", "\0"),
    ] {
        assert_eq!(
            question(Method::Get, &[(name, value)], b""),
            Err(Unfit::Field)
        );
    }
    assert_eq!(question(Method::Get, &[], b"x"), Err(Unfit::Body));
    let large = "x".repeat(40_000);
    assert_eq!(
        question(Method::Get, &[("a", &large)], b""),
        Err(Unfit::Field)
    );
}

#[test]
fn every_way_to_end_a_body_is_read_in_pieces_of_every_size() {
    let head = "HTTP/1.1 200 OK\r\nX-Name:  a b \r\n";
    for (rest, body) in [
        ("Content-Length: 5\r\n\r\nhello", "hello"),
        (
            "Content-Length: 5\r\nContent-Length: 5\r\n\r\nhelloEXTRA",
            "hello",
        ),
        ("Content-Length: 0\r\n\r\n", ""),
        ("\r\nhello", "hello"),
        (
            "Transfer-Encoding: chunked\r\n\r\n3\r\nhel\r\n2;a=b\r\nlo\r\n0\r\n\r\n",
            "hello",
        ),
        (
            "Transfer-Encoding: Chunked\r\n\r\n05\r\nhello\r\n0\r\nA: b\r\n\r\nX",
            "hello",
        ),
    ] {
        let bytes = format!("HTTP/1.1 103 Early\r\nA: b\r\n\r\n{head}{rest}");
        for size in 1..=bytes.len() {
            let mut reader = Reader::new(Method::Get);
            for part in bytes.as_bytes().chunks(size) {
                reader.receive(part).unwrap();
            }
            let answer = reader.finish().unwrap();
            assert_eq!(
                (answer.status, answer.body.as_slice()),
                (200, body.as_bytes())
            );
            assert_eq!(answer.field("x-name"), Some("a b"));
            assert_eq!(answer.field("a"), None);
        }
    }
    let only_head = b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\n";
    assert_eq!(read(Method::Head, only_head).unwrap().body, b"");
    assert_eq!(
        get(b"HTTP/1.1 304 \r\nContent-Length: 9\r\n\r\n")
            .unwrap()
            .status,
        304
    );
}

#[test]
fn an_answer_that_is_cut_off_never_looks_whole() {
    for whole in [
        "HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello",
        "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n0\r\nA: b\r\n\r\n",
    ] {
        assert!(get(whole.as_bytes()).is_ok());
        for length in 0..whole.len() {
            assert_eq!(
                get(&whole.as_bytes()[..length]),
                Err(Damage::CutOff),
                "{length}"
            );
        }
    }
}

#[test]
fn answers_that_can_be_read_in_two_ways_are_refused() {
    for rest in [
        "Content-Length: 5\r\nContent-Length: 6\r\n\r\nhello",
        "Content-Length: 5\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n",
        "Transfer-Encoding: gzip, chunked\r\n\r\n0\r\n\r\n",
        "Transfer-Encoding: chunked\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n",
        "Content-Length: +5\r\n\r\nhello",
        "Content-Length: 5, 5\r\n\r\nhello",
        "Content-Length:\r\n\r\nhello",
        "Content-Length : 5\r\n\r\nhello",
        "A: b\r\n c\r\n\r\n",
        "A: b\nC: d\r\n\r\n",
        "no colon\r\n\r\n",
        "Transfer-Encoding: chunked\r\n\r\n\r\nx",
        "Transfer-Encoding: chunked\r\n\r\n-1\r\nx",
        "Transfer-Encoding: chunked\r\n\r\n1\nx\r\n0\r\n\r\n",
        "Transfer-Encoding: chunked\r\n\r\n1\r\nxy\r\n0\r\n\r\n",
        "Transfer-Encoding: chunked\r\n\r\n000000001\r\nx\r\n0\r\n\r\n",
    ] {
        let bytes = format!("HTTP/1.1 200 OK\r\n{rest}");
        assert_eq!(get(bytes.as_bytes()), Err(Damage::Malformed), "{rest}");
    }
    for line in [
        "HTTP/2 200 OK",
        "HTTP/1.1 20 OK",
        "HTTP/1.1 2000",
        "HTTP/1.1 999 ?",
        "HTTP/1.1  200",
        "ICY 200 OK",
        "HTTP/1.1 101 Switching",
        "",
    ] {
        let bytes = format!("{line}\r\nA: b\r\n\r\n");
        assert_eq!(get(bytes.as_bytes()), Err(Damage::Malformed), "{line}");
    }
}

#[test]
fn every_size_has_a_limit() {
    let many = "A: b\r\n".repeat(MOST_FIELDS + 1);
    let long = "x".repeat(MOST_HEAD_BYTES);
    for head in [many, format!("A: {long}\r\n")] {
        let bytes = format!("HTTP/1.1 200 OK\r\n{head}\r\n");
        assert_eq!(get(bytes.as_bytes()), Err(Damage::TooLarge));
    }
    let length = MOST_BODY_BYTES + 1;
    for head in [
        format!("Content-Length: {length}"),
        format!("Content-Length: {}", "9".repeat(40)),
        "A: b".to_owned(),
        format!("Transfer-Encoding: chunked\r\n\r\n{length:x}\r\n"),
    ] {
        let separator = if head.contains("chunked") {
            ""
        } else {
            "\r\n\r\n"
        };
        let mut bytes = format!("HTTP/1.1 200 OK\r\n{head}{separator}").into_bytes();
        bytes.resize(bytes.len() + length, b'x');
        assert_eq!(get(&bytes), Err(Damage::TooLarge), "{head}");
    }
    let early = "HTTP/1.1 100 Continue\r\n\r\n".repeat(50);
    assert_eq!(get(early.as_bytes()), Err(Damage::Malformed));
    let trailer = "x".repeat(20_000);
    for part in [format!("0\r\n{trailer}"), format!("1;{trailer}")] {
        let bytes = format!("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n{part}");
        assert_eq!(get(bytes.as_bytes()), Err(Damage::Malformed));
    }
}

fn moved(status: u16, to: &str) -> Vec<u8> {
    format!("HTTP/1.1 {status} Moved\r\nLocation: {to}\r\nContent-Length: 0\r\n\r\n").into_bytes()
}

fn sent(fetch: &mut Fetch) -> String {
    let bytes = fetch.to_send().to_vec();
    fetch.sent(3);
    assert_eq!(fetch.to_send(), &bytes[3..]);
    fetch.sent(usize::MAX);
    assert_eq!(fetch.to_send(), b"");
    String::from_utf8(bytes).unwrap()
}

#[test]
fn a_move_to_another_server_takes_no_secrets_along() {
    let fields = [
        ("Authorization", "secret"),
        ("cookie", "secret"),
        ("A", "b"),
    ];
    let asked = question(Method::Get, &fields, b"").unwrap();
    let mut fetch = Fetch::new(address("https://example.vn/a"), asked);
    assert!(sent(&mut fetch).contains("secret"));
    assert_eq!(fetch.receive(&moved(302, "/b")), Ok(Next::Connect));
    let again = sent(&mut fetch);
    assert!(again.starts_with("GET /b ") && again.contains("secret"));
    assert_eq!(
        fetch.receive(&moved(302, "https://example.vn:444/c")),
        Ok(Next::Connect)
    );
    let elsewhere = sent(&mut fetch);
    assert!(elsewhere.contains("A: b") && !elsewhere.contains("secret"));
    assert_eq!(fetch.address().port(), 444);
    assert_eq!(
        fetch.receive(&moved(302, "https://example.vn/d")),
        Ok(Next::Connect)
    );
    assert!(!sent(&mut fetch).contains("secret"));
    let open = fetch.receive(&moved(302, "http://example.vn/"));
    assert_eq!(open, Err(Problem::MovedToOpenAddress));
}

#[test]
fn what_was_posted_is_sent_again_only_when_the_server_says_so() {
    for (status, method, has_body) in [
        (302, "GET", false),
        (303, "GET", false),
        (307, "POST", true),
        (308, "POST", true),
    ] {
        let asked = question(Method::Post, &[("Content-Type", "a/b")], b"word").unwrap();
        let mut fetch = Fetch::new(address("https://example.vn/"), asked);
        assert_eq!(fetch.receive(&moved(status, "/x")), Ok(Next::Connect));
        let again = sent(&mut fetch);
        assert!(again.starts_with(&format!("{method} /x ")));
        assert_eq!(again.ends_with("word"), has_body);
        assert_eq!(again.contains("Content-Type"), has_body);
    }
}

#[test]
fn a_browser_hears_of_every_move_and_takes_packed_answers() {
    let asked = question(Method::Get, &[], b"").unwrap().browsing();
    let mut fetch = Fetch::new(address("https://example.vn/"), asked);
    assert!(sent(&mut fetch).contains("\r\nAccept-Encoding: gzip, br\r\n"));
    let Ok(Next::Answered(answer)) = fetch.receive(&moved(302, "http://other.vn/")) else {
        panic!("the move itself is the answer");
    };
    assert_eq!(answer.field("location"), Some("http://other.vn/"));
}

#[test]
fn a_browser_takes_smaller_answers_than_an_app() {
    for (is_browsing, most) in [(false, MOST_BODY_BYTES), (true, MOST_BROWSED_BYTES)] {
        for length in [most, most + 1] {
            let asked = question(Method::Get, &[], b"").unwrap();
            let asked = if is_browsing { asked.browsing() } else { asked };
            let mut fetch = Fetch::new(address("https://example.vn/"), asked);
            let mut bytes =
                format!("HTTP/1.1 200 OK\r\nContent-Length: {length}\r\n\r\n").into_bytes();
            bytes.resize(bytes.len() + length, b'x');
            let heard = fetch.receive(&bytes);
            if length == most {
                assert!(matches!(heard, Ok(Next::Answered(_))));
            } else {
                assert_eq!(heard, Err(Problem::Damaged(Damage::TooLarge)));
            }
        }
    }
}

#[test]
fn trackers_are_known_with_all_their_hosts() {
    for host in [
        "doubleclick.net",
        "ad.DoubleClick.net",
        "www.google-analytics.com.",
        "mc.yandex.ru",
    ] {
        assert!(is_tracker(host), "{host}");
    }
    for host in ["example.vn", "notdoubleclick.net", "yandex.ru", "net", ""] {
        assert!(!is_tracker(host), "{host}");
    }
}

#[test]
fn every_tracker_and_code_is_found() {
    let source = include_str!("../src/trackers.rs");
    let words: Vec<&str> = source
        .lines()
        .filter_map(|line| line.trim().strip_prefix('"')?.strip_suffix("\","))
        .collect();
    assert!(words.len() > 180);
    for word in words {
        if word.contains('.') {
            assert!(is_tracker(word), "{word}");
        } else {
            let address = format!("https://a.vn/?{word}=1");
            assert_eq!(without_codes(&address), "https://a.vn/", "{word}");
        }
    }
}

#[test]
fn links_lose_only_their_tracking_codes() {
    for (before, after) in [
        ("https://a.vn/b?utm_source=x&UTM_medium=y", "https://a.vn/b"),
        (
            "https://a.vn/b?id=7&fbclid=z&c#d?gclid=1",
            "https://a.vn/b?id=7&c#d?gclid=1",
        ),
        ("https://a.vn/?q=utm_source", "https://a.vn/?q=utm_source"),
        (
            "https://a.vn/#a?utm_source=1",
            "https://a.vn/#a?utm_source=1",
        ),
        ("https://a.vn/", "https://a.vn/"),
    ] {
        assert_eq!(without_codes(before), after);
    }
}

#[test]
fn endless_moves_end() {
    let asked = question(Method::Get, &[], b"").unwrap();
    let mut fetch = Fetch::new(address("https://example.vn/"), asked);
    for _ in 0..MOST_MOVES {
        assert_eq!(fetch.receive(&moved(301, "/")), Ok(Next::Connect));
    }
    assert_eq!(fetch.receive(&moved(301, "/")), Err(Problem::MovedTooOften));
}

#[test]
fn random_and_damaged_answers_never_stop_the_reader() {
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let mut dice = |most: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        usize::try_from(state >> 33).unwrap() % most
    };
    let start =
        b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nA: b\r\n\r\n3\r\nabc\r\n0\r\n\r\n";
    let pieces: [&[u8]; 10] = [
        b"\r\n",
        b"\r\n\r\n",
        b"Content-Length: ",
        b"HTTP/1.1 ",
        b"Transfer-Encoding: chunked",
        b"ffffffff\r\n",
        b"0\r\n",
        b":",
        b"\xFF",
        b"100 \r\n",
    ];
    for _ in 0..200_000 {
        let mut bytes = start.to_vec();
        for _ in 0..=dice(4) {
            let place = dice(bytes.len());
            match dice(3) {
                0 => bytes[place] = u8::try_from(dice(256)).unwrap(),
                1 => bytes.truncate(place + 1),
                _ => {
                    let piece = pieces[dice(pieces.len())];
                    bytes.splice(place..place, piece.iter().copied());
                }
            }
        }
        let whole = get(&bytes);
        let mut reader = Reader::new(Method::Get);
        let size = 1 + dice(20);
        let in_parts = bytes
            .chunks(size)
            .try_for_each(|part| reader.receive(part).map(drop))
            .and_then(|()| reader.finish());
        assert_eq!(in_parts, whole);
    }
}
