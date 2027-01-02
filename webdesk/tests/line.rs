use core::cell::RefCell;

use choscormobile_webdesk::{
    Client, Counter, FRESH, Finished, Line, Moment, Request, WINDOW_BYTES, Window, Words,
    answer_at_home,
};

const SCALE: f32 = 2.0;
const PAGE: &str = "<title>A</title><body style='margin:0;background:#00f'><a href=b>b</a>";

struct Memory {
    bytes: RefCell<Vec<u8>>,
    finished: u64,
}

impl Memory {
    fn new() -> Self {
        Self {
            bytes: RefCell::new(vec![0; WINDOW_BYTES]),
            finished: FRESH,
        }
    }
}

impl Window for Memory {
    fn load(&self, into: &mut [u8]) {
        into.copy_from_slice(&self.bytes.borrow()[..into.len()]);
    }

    fn store(&mut self, from: &[u8]) {
        self.bytes.borrow_mut()[..from.len()].copy_from_slice(from);
    }

    fn store_pixels(&mut self, from: &[u32]) {
        let bytes: Vec<u8> = from.iter().flat_map(|pixel| pixel.to_le_bytes()).collect();
        self.store(&bytes);
    }

    fn finished(&mut self, number: u64) {
        self.finished = number;
    }
}

struct Wire<'a> {
    badge: u64,
    counter: &'a mut Counter,
    memory: &'a mut Memory,
    starts: &'a mut u32,
    is_cut: bool,
}

impl Line for Wire<'_> {
    fn start_afresh(&mut self) -> bool {
        *self.counter = Counter::new(SCALE);
        *self.memory = Memory::new();
        *self.starts += 1;
        true
    }

    fn call(&mut self, words: Words) -> Option<Words> {
        (!self.is_cut).then(|| self.counter.answer(self.badge, words, self.memory))
    }

    fn load(&self, into: &mut [u8]) {
        self.memory.load(into);
    }

    fn store(&mut self, from: &[u8]) {
        self.memory.store(from);
    }

    fn load_pixels(&self, into: &mut [u32]) {
        let mut bytes = vec![0; into.len() * 4];
        self.memory.load(&mut bytes);
        for (pixel, bytes) in into.iter_mut().zip(bytes.as_chunks().0) {
            *pixel = u32::from_le_bytes(*bytes);
        }
    }

    fn finished(&self) -> u64 {
        self.memory.finished
    }
}

struct Place {
    badge: u64,
    client: Client,
    memory: Memory,
    starts: u32,
}

impl Place {
    fn new(badge: u64) -> Self {
        Self {
            badge,
            client: Client::new([badge * 1000, badge]),
            memory: Memory::new(),
            starts: 0,
        }
    }

    fn step(&mut self, counter: &mut Counter, is_cut: bool) -> Option<Finished> {
        self.client.step(&mut Wire {
            badge: self.badge,
            counter,
            memory: &mut self.memory,
            starts: &mut self.starts,
            is_cut,
        })
    }

    fn orders(&mut self, counter: &mut Counter, kind: &str, text: &str, data: &[u8]) -> Finished {
        self.client.add(7, kind, text, data.to_vec());
        assert_eq!(self.step(counter, false), None, "it is under way");
        assert_eq!(counter.client_to_serve(), Some(self.badge));
        assert_eq!(self.step(counter, false), None, "nobody waits in a call");
        counter.work(Moment::default(), &mut self.memory);
        self.step(counter, false).expect("it is finished")
    }

    fn hears_at_once(&mut self, counter: &mut Counter) -> Finished {
        self.client
            .add(7, "page write", "a secret", b"more".to_vec());
        self.step(counter, false).expect("nothing is sent")
    }

    fn opens(&mut self, counter: &mut Counter, page: &str) -> Finished {
        let text = "300 400\nlight\n0\ntext/html\n\nhttps://a.example/\n\n0 0";
        self.orders(counter, "page open", text, page.as_bytes())
    }
}

fn words(finished: &Finished) -> Vec<&str> {
    let parts = finished.parts.iter();
    parts.map(|part| str::from_utf8(part).unwrap()).collect()
}

#[test]
fn a_page_and_its_picture_come_over_in_parts() {
    let mut counter = Counter::new(SCALE);
    let mut place = Place::new(1);
    let long = format!("{PAGE}{}", "<p>word".repeat(60_000));
    let finished = place.opens(&mut counter, &long);
    assert_eq!(words(&finished), ["rests", "drawn", "0", "A"]);
    assert_eq!((finished.asked, finished.has_drawn), (7, true));
    let canvas = place.client.canvas();
    assert_eq!(
        (canvas.bounds().width(), canvas.bounds().height()),
        (600, 800)
    );
    assert_eq!(canvas.pixel(599, 799), 0xFF00_00FF);
    let finished = place.orders(&mut counter, "page tap", "5 8", b"");
    assert_eq!(words(&finished)[4..], ["open", "https://a.example/b"]);
}

#[test]
fn another_app_starts_afresh_and_sees_nothing_of_the_first() {
    let mut counter = Counter::new(SCALE);
    let (mut one, mut other) = (Place::new(1), Place::new(2));
    one.opens(&mut counter, PAGE);
    for request in [Request::Take { offset: 0 }, Request::Pixels { first: 0 }] {
        for (badge, session) in [(2, 1000), (1, 1001), (2, 2000)] {
            let answer = counter.answer(badge, request.to_words(session), &mut other.memory);
            assert_eq!(answer, [0; 4]);
        }
    }
    assert!(other.memory.bytes.borrow().iter().all(|byte| *byte == 0));
    assert_eq!(words(&other.hears_at_once(&mut counter)), ["gone"]);
    assert!(other.opens(&mut counter, PAGE).has_drawn);
    one.memory = Memory::new();
    assert_eq!(words(&one.hears_at_once(&mut counter)), ["gone"]);
    let bytes = one.memory.bytes.borrow();
    assert!(bytes.iter().all(|byte| *byte == 0), "it told nothing");
    drop(bytes);
    assert!(one.opens(&mut counter, PAGE).has_drawn);
}

#[test]
fn another_site_gets_a_fresh_service_and_the_same_one_keeps_it() {
    let mut counter = Counter::new(SCALE);
    let mut place = Place::new(1);
    place.opens(&mut counter, PAGE);
    let before = place.starts;
    place.opens(&mut counter, PAGE);
    assert_eq!(place.starts, before);
    let text = "300 400\nlight\n0\ntext/html\n\nhttps://b.example/\n\n0 0";
    let finished = place.orders(&mut counter, "page open elsewhere", text, PAGE.as_bytes());
    assert!(finished.has_drawn);
    assert_eq!(place.starts, before + 1);
}

#[test]
fn addresses_are_read_without_the_service() {
    let join = answer_at_home("page join", "https://a.example/b/c\n../d");
    assert_eq!(join, Some(vec![b"https://a.example/d".to_vec()]));
    let clean = answer_at_home("page clean", "https://a.example/?utm_source=x&b=1");
    assert_eq!(clean, Some(vec![b"https://a.example/?b=1".to_vec()]));
    let whole = answer_at_home("page clean", "https://a.example");
    assert_eq!(whole, Some(vec![b"https://a.example/".to_vec()]));
    assert_eq!(answer_at_home("page open", ""), None);
}

#[test]
fn a_service_that_stops_loses_what_was_asked() {
    let mut counter = Counter::new(SCALE);
    let mut place = Place::new(1);
    place.opens(&mut counter, PAGE);
    place.client.add(9, "page draw", "", Vec::new());
    assert_eq!(place.step(&mut counter, false), None);
    place.memory.finished = FRESH;
    let lost = place.step(&mut counter, false).unwrap();
    assert_eq!((lost.asked, words(&lost)), (9, vec!["lost"]));
    place.client.add(10, "page open", "", Vec::new());
    let lost = place.step(&mut counter, true).unwrap();
    assert_eq!((lost.asked, words(&lost)), (10, vec!["lost"]));
}

#[test]
fn strange_words_never_stop_the_counter() {
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let mut dice = |most: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state % most
    };
    let mut counter = Counter::new(SCALE);
    let mut memory = Memory::new();
    let numbers = [0, 1, 2, 9, 200, 1 << 17, (1 << 17) + 1, 1 << 32, u64::MAX];
    for _ in 0..3000 {
        let text = format!("page open50 50\nlight\n0\n\n\nhttps://a.example/\n\n0 0{PAGE}");
        memory.store(text.as_bytes());
        let mut number = || numbers[usize::try_from(dice(9)).unwrap()];
        let words = [number(), 1, number(), number()];
        let words = if dice(4) == 0 {
            [2, 1, 1, 9 | 41 << 32]
        } else {
            words
        };
        counter.answer(1 + dice(50) / 49, words, &mut memory);
        if dice(3) == 0 {
            counter.work(Moment::default(), &mut memory);
        }
    }
}

struct Liar {
    number: u64,
    state: RefCell<u64>,
}

impl Liar {
    fn word(&self) -> u64 {
        let mut state = self.state.borrow_mut();
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        let words = [
            0,
            1,
            4,
            9,
            1 << 17,
            (1 << 17) + 1,
            2 | 2 << 32,
            0x12C | 0x12C << 32,
            1 << 62,
            u64::MAX,
        ];
        words[usize::try_from(*state >> 32).unwrap() % words.len()]
    }
}

impl Line for Liar {
    fn start_afresh(&mut self) -> bool {
        true
    }

    fn call(&mut self, words: Words) -> Option<Words> {
        if let Some((Request::Run { number, .. }, _)) = Request::from_words(words) {
            self.number = number;
        }
        Some([1, self.word(), self.word(), self.word()])
    }

    fn load(&self, into: &mut [u8]) {
        into.fill_with(|| self.word().to_le_bytes()[0]);
    }

    fn store(&mut self, _: &[u8]) {}

    fn load_pixels(&self, into: &mut [u32]) {
        into.fill_with(|| u32::try_from(self.word() >> 32).unwrap());
    }

    fn finished(&self) -> u64 {
        self.number
    }
}

#[test]
fn a_service_that_lies_never_stops_the_app() {
    let mut liar = Liar {
        number: 0,
        state: RefCell::new(0x9E37_79B9_7F4A_7C15),
    };
    let mut client = Client::new([1, 1]);
    let mut finished = 0;
    for asked in 0..3000 {
        client.add(asked, "page draw", "", Vec::new());
        for _ in 0..50 {
            finished += u32::from(client.step(&mut liar).is_some());
        }
        let bounds = client.canvas().bounds();
        assert!(bounds.width() * bounds.height() <= 1 << 22);
        let opaque = |pixel: &u32| pixel >> 24 == 0xFF;
        assert!(client.canvas().pixels().iter().take(50).all(opaque));
    }
    assert!(finished > 100, "{finished} orders ended");
}
