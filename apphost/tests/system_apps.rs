use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use choscormobile_apphost::app::{App, Bundle, Clock, KIT, Request, Saved, Widget, build, open};
use choscormobile_apphost::texts::SimulatedTexts;
use choscormobile_apphost::{folder, png};
use choscormobile_shell::Preferences;
use choscormobile_ui::{KeyPress, Language, Point, Screen, Size, Spoken, Theme, Touch};

const SIZE: Size = Size {
    width: 360.0,
    height: 800.0,
};
const SMALL: Size = Size {
    width: 360.0,
    height: 640.0,
};
const NEW_YEAR: u64 = 1_798_794_000_000;
const MOST_ANSWERS: usize = 200;
const DAY: u32 = 86_400_000;
const APPS: [&str; 10] = [
    "calculator",
    "clock",
    "notes",
    "contacts",
    "calendar",
    "messages",
    "photos",
    "files",
    "settings",
    "browser",
];

fn apps() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../system/apps")
}

struct Person {
    app: App,
    texts: Option<Network>,
    name: &'static str,
    kept: Saved,
    files: BTreeMap<String, Vec<u8>>,
    asked: Vec<Request>,
    preferences: Option<Preferences>,
    space: Option<&'static str>,
}

struct Network {
    now: u64,
    texts: SimulatedTexts,
    has_news: bool,
}

impl Person {
    fn opens(name: &'static str) -> Self {
        Self::opens_with(name, Saved::new(), NEW_YEAR, SIZE, Theme::Light)
    }

    fn opens_with(
        name: &'static str,
        saved: Saved,
        milliseconds: u64,
        size: Size,
        theme: Theme,
    ) -> Self {
        let bundle = Self::bundle(name, None, saved, milliseconds);
        Self::starts(name, &bundle, size, theme)
    }

    fn bundle(name: &str, main: Option<&str>, saved: Saved, milliseconds: u64) -> Bundle {
        let mut bundle = folder::read(&apps().join(name)).expect("the app's folder");
        if let Some(main) = main {
            main.clone_into(&mut bundle.main);
        }
        bundle.saved = saved;
        bundle.clock = Clock {
            milliseconds,
            ..Clock::default()
        };
        bundle
    }

    fn starts(name: &'static str, bundle: &Bundle, size: Size, theme: Theme) -> Self {
        let app = open(bundle, Screen::new(size, 2.0, theme)).expect("the app should start");
        let mut person = Self {
            app,
            texts: None,
            name,
            kept: bundle.saved.clone(),
            files: BTreeMap::new(),
            asked: Vec::new(),
            preferences: Some(Preferences::default()),
            space: None,
        };
        person.waits(1000);
        person
    }

    fn opens_it_again(mut self, later: u32) -> Self {
        if let Some(saved) = self.app.take_saved() {
            self.kept.clone_from(saved);
        }
        let now = NEW_YEAR + u64::from(later);
        Self::opens_with(self.name, self.kept, now, SIZE, Theme::Light)
    }

    fn speaks_vietnamese(&mut self) {
        self.app
            .set_language(Language::Vietnamese)
            .expect("language");
    }

    fn shows_outside(&mut self, kind: &str) -> Vec<Widget> {
        let requests = core::mem::take(&mut self.asked);
        let sent = requests.iter().rfind(|request| request.kind == kind);
        let data = &sent.unwrap_or_else(|| panic!("no {kind}")).data;
        let read = if kind == "live" {
            Widget::read_live
        } else {
            Widget::read_all
        };
        read(data).expect("what the home screen can read")
    }

    fn waits(&mut self, milliseconds: u32) {
        self.app.advance(milliseconds).expect("time passes");
        self.answer_about_files();
        let Some(mut network) = self.texts.take() else {
            return;
        };
        network.now += u64::from(milliseconds);
        network.has_news |= network.texts.pass_time(network.now);
        loop {
            let next = self.asked.iter().position(|request| {
                request.is_about_texts() && (network.has_news || !request.waits_for_texts())
            });
            let Some(next) = next else {
                break;
            };
            let request = self.asked.remove(next);
            network.has_news &= !request.waits_for_texts();
            self.app
                .answer_about_texts(&request, &mut network.texts)
                .expect("an answer");
            self.answer_about_files();
        }
        self.texts = Some(network);
    }

    fn answer_about_files(&mut self) {
        for _ in 0..MOST_ANSWERS {
            let (files, others): (Vec<_>, Vec<_>) = self
                .app
                .take_requests()
                .into_iter()
                .partition(|request| request.is_about_files() || request.is_about_settings());
            self.asked.extend(others);
            if files.is_empty() {
                return;
            }
            for request in files {
                if request.is_about_settings() {
                    self.answer_about_settings(&request);
                    continue;
                }
                let answered = self.app.answer_about_files(&request, &mut self.files, true);
                answered.expect("an answer");
            }
        }
        panic!("{} never stops asking for files", self.name);
    }

    fn answer_about_settings(&mut self, request: &Request) {
        if request.kind == "settings apps" {
            let parts = self.space.map(str::as_bytes);
            let answered = self.app.answer(request.number, parts.as_slice());
            return answered.expect("an answer");
        }
        let found = match request.kind.as_str() {
            "settings change" => self.preferences.and_then(|before| request.changed(before)),
            _ => self.preferences,
        };
        if matches!(
            request.kind.as_str(),
            "settings passcode" | "settings remove" | "settings internet"
        ) {
            self.asked.push(request.clone());
        }
        if let Some(preferences) = found {
            self.preferences = Some(preferences);
            self.app.set_preferences(preferences).expect("settings");
        }
        self.app
            .answer_about_settings(request, found)
            .expect("an answer");
    }

    fn joins_the_network(&mut self) {
        self.texts = Some(Network {
            now: NEW_YEAR,
            texts: SimulatedTexts::new(NEW_YEAR),
            has_news: true,
        });
        self.waits(0);
    }

    fn asks_for_dark_bars(&self) -> bool {
        let mut asked = self.asked.iter().rev();
        asked
            .find(|request| request.kind == "dark bars")
            .is_some_and(|request| request.text == "1")
    }

    fn words(&self) -> Vec<String> {
        let spoken = self.app.spoken().into_iter();
        spoken
            .map(|item| format!("{} {}", item.label, item.value).trim().to_owned())
            .collect()
    }

    fn sees(&self, words: &str) -> bool {
        self.words().iter().any(|found| found.contains(words))
    }

    fn finds(&self, label: &str) -> Spoken {
        let items = self.app.spoken();
        let exact = items.iter().rfind(|item| item.label == label);
        let close = || items.iter().rfind(|item| item.label.starts_with(label));
        let found = exact.or_else(close).cloned();
        found.unwrap_or_else(|| panic!("{}: no '{label}' in {:#?}", self.name, self.words()))
    }

    fn middle_of(&self, label: &str) -> Point {
        let area = self.finds(label).area;
        Point {
            x: area.origin.x + area.size.width / 2.0,
            y: area.origin.y + area.size.height / 2.0,
        }
    }

    fn taps(&mut self, label: &str) {
        let point = self.middle_of(label);
        self.app.touch(Touch::Down(point)).expect("down");
        self.app.touch(Touch::Up(point)).expect("up");
        self.waits(1000);
    }

    fn taps_all(&mut self, labels: &[&str]) {
        for label in labels {
            self.taps(label);
        }
    }

    fn types(&mut self, text: &str) {
        for letter in text.chars() {
            let key = KeyPress::Text(letter.to_string());
            self.app.type_key(&key).expect("a key");
        }
        self.waits(1000);
    }

    fn writes(&mut self, field: &str, text: &str) {
        self.taps(field);
        self.types(text);
    }
}

#[test]
fn every_app_opens_in_both_languages_and_themes() {
    let titles = [
        "Xóa hết",
        "Đồng hồ",
        "Ghi chú",
        "Danh bạ",
        "Lịch",
        "Tin nhắn",
        "Ảnh",
        "Tệp",
        "Cài đặt",
        "Bạn muốn đi đâu?",
    ];
    for (name, title) in APPS.into_iter().zip(titles) {
        for (size, theme) in [(SIZE, Theme::Light), (SMALL, Theme::Dark)] {
            let mut person = Person::opens_with(name, Saved::new(), NEW_YEAR, size, theme);
            person.speaks_vietnamese();
            assert!(person.sees(title), "{name}: {:#?}", person.words());
        }
    }
}

#[test]
fn nothing_on_the_first_screen_leaves_it() {
    for name in APPS {
        let person = Person::opens_with(name, Saved::new(), NEW_YEAR, SMALL, Theme::Light);
        for item in person.app.spoken() {
            let right = item.area.origin.x + item.area.size.width;
            assert!(
                item.area.origin.x >= 0.0 && right <= SMALL.width + 0.5,
                "{name}: {item:?}"
            );
        }
    }
}

fn calculates(keys: &str) -> Person {
    let mut person = Person::opens("calculator");
    for key in keys.chars() {
        let label = match key {
            '+' => "Plus",
            '-' => "Minus",
            '*' => "Times",
            '/' => "Divide",
            '=' => "Equals",
            '.' => "Point",
            '%' => "Percent",
            '~' => "Change sign",
            '<' => "Erase",
            'C' => "Clear",
            _ => &key.to_string(),
        };
        person.taps(label);
    }
    person
}

#[test]
fn the_calculator_is_right() {
    for (keys, result) in [
        ("2+3*4=", "14"),
        ("2*3+4*5=", "26"),
        ("9-2-3=", "4"),
        ("100/8/5=", "2.5"),
        ("0.1+0.2=", "0.3"),
        ("1234567*2=", "2,469,134"),
        ("200+10%=", "220"),
        ("50*10%=", "5"),
        ("5~+8=", "3"),
        ("5+~8=", "13"),
        ("2+*3=", "6"),
        ("12<+1=", "2"),
        ("2+3=*4=", "20"),
        ("2+3=~", "−5"),
        ("200+50=10%", "0.1"),
        ("200+50=%", "2.5"),
        ("2+3=7", "7"),
        ("2+3=C", "0"),
        ("1/3=", "0.333333333333"),
        ("1/0=", "Can't be worked out"),
        ("0/0=", "Can't be worked out"),
        ("1/0=5", "5"),
        ("1234567890123456789", "123,456,789,012,345"),
        ("-5=", "−5"),
    ] {
        let person = calculates(keys);
        assert!(
            person.words().iter().any(|word| word == result),
            "{keys} should be {result}: {:#?}",
            person.words()
        );
    }
}

#[test]
fn the_calculator_keeps_its_sum_and_lists_earlier_ones() {
    let mut person = calculates("6*7=8+1").opens_it_again(DAY);
    assert!(person.sees("8 +"), "{:#?}", person.words());
    person.taps("Earlier sums");
    assert!(person.sees("6 × 7"), "{:#?}", person.words());
    person.taps("6 × 7");
    person.taps("Equals");
    assert!(person.sees("50"), "{:#?}", person.words());
}

#[test]
fn the_stopwatch_goes_on_while_the_app_is_closed() {
    let mut person = Person::opens("clock");
    person.taps("Stopwatch");
    person.taps("Start");
    person.waits(59_000);
    person.taps("Lap");
    let mut person = person.opens_it_again(3_600_000);
    assert!(
        person.sees("59:5") || person.sees("1:00:0"),
        "{:#?}",
        person.words()
    );
    assert!(person.sees("Lap 1"), "{:#?}", person.words());
    person.taps("Stop");
    let stopped = person.words();
    person.waits(30_000);
    assert_eq!(person.words(), stopped);
    person.taps("Go on");
    assert!(
        person.sees("59:5") || person.sees("1:00:0"),
        "{:#?}",
        person.words()
    );
    person.taps("Stop");
    person.taps("Reset");
    assert!(person.sees("00:00.0"), "{:#?}", person.words());
}

#[test]
fn the_timer_ends_on_time() {
    let mut person = Person::opens("clock");
    person.taps_all(&["Timer", "1 min", "Start"]);
    person.waits(50_000);
    assert!(!person.sees("Time is up"), "{:#?}", person.words());
    person.waits(12_000);
    assert!(person.sees("Time is up"), "{:#?}", person.words());
    person.taps_all(&["OK", "Start", "Pause"]);
    person.waits(120_000);
    assert!(!person.sees("Time is up"), "{:#?}", person.words());
    person.taps("Go on");
    let person = person.opens_it_again(DAY);
    assert!(person.sees("Time is up"), "{:#?}", person.words());
}

fn write_note(person: &mut Person, text: &str) {
    person.taps("New note");
    person.types(text);
    person.taps("Back");
}

#[test]
fn notes_are_kept_found_and_deleted() {
    let mut person = Person::opens("notes");
    write_note(&mut person, "Đi chợ mua phở");
    write_note(&mut person, "Call the bank");
    write_note(&mut person, "  ");
    let mut person = person.opens_it_again(DAY);
    let rows = person.words();
    let bank = rows.iter().position(|row| row.contains("Call the bank"));
    let market = rows.iter().position(|row| row.contains("Đi chợ"));
    assert!(bank.is_some() && market.is_some(), "{rows:#?}");
    assert!(!person.sees("New note,"), "an empty note stayed: {rows:#?}");
    person.writes("Search notes", "di cho");
    assert!(person.sees("Đi chợ") && !person.sees("Call the bank"));
    person.taps_all(&["Đi chợ", "Delete", "Delete", "Clear"]);
    let person = person.opens_it_again(DAY);
    assert!(person.sees("Call the bank") && !person.sees("Đi chợ"));
}

#[test]
fn a_contact_is_added_found_changed_and_deleted() {
    let mut person = Person::opens("contacts");
    person.taps("New contact");
    person.writes("Name", "Đặng Thị Lan");
    person.writes("Number", "+84901234567");
    person.taps_all(&["Save", "Back"]);
    person.taps("New contact");
    person.writes("Company", "An Bình");
    person.taps_all(&["Save", "Back"]);
    let mut person = person.opens_it_again(DAY);
    person.writes("Name or number", "dang");
    assert!(person.sees("Đặng Thị Lan") && !person.sees("An Bình"));
    person.taps("Clear");
    person.writes("Name or number", "0901 234");
    assert!(person.sees("Đặng Thị Lan") && !person.sees("An Bình"));
    person.taps("Đặng Thị Lan");
    assert!(person.sees("+84 901 234 567"), "{:#?}", person.words());
    person.taps("Edit");
    person.writes("Email", "lan@example.com");
    person.taps("Cancel");
    assert!(!person.sees("lan@example.com"));
    person.taps("Edit");
    person.writes("Email", "lan@example.com");
    person.taps("Save");
    assert!(person.sees("lan@example.com"), "{:#?}", person.words());
    person.taps_all(&["Delete contact", "Delete", "Clear"]);
    let person = person.opens_it_again(DAY);
    assert!(person.sees("An Bình") && !person.sees("Đặng Thị Lan"));
}

const PICKING: &str = r#"
local look = require("./shared/look")
local picking = require("./picking")
local ui = require("@choscormobile/ui")
return function()
	local answer = ui.state("")
	local pick = picking(function(name, number)
		answer.value = `picked {name} {number}`
	end, function()
		answer.value = "cancelled"
	end)
	return function()
		return look.app(ui.Column({ ui.Text(answer.value), pick() }), "accent")
	end
end"#;

#[test]
fn picking_a_contact_gives_one_name_and_one_number() {
    let mut person = Person::opens("contacts");
    person.taps("New contact");
    person.writes("Name", "Lan");
    person.writes("Number", "0901234567");
    person.taps_all(&["Save", "Back", "New contact"]);
    person.writes("Name", "Minh");
    person.writes("Number", "0911111111");
    person.taps("Add a number");
    person.writes("Number", "0922222222");
    person.taps_all(&["Save", "Back"]);
    let saved = person.app.take_saved().expect("saved contacts").clone();
    let bundle = Person::bundle("contacts", Some(PICKING), saved, NEW_YEAR);
    let mut person = Person::starts("contacts", &bundle, SIZE, Theme::Light);
    person.taps("Lan");
    assert!(
        person.sees("picked Lan 0901234567"),
        "{:#?}",
        person.words()
    );
    person.taps("Minh");
    assert!(!person.sees("picked Minh"), "{:#?}", person.words());
    person.taps("Mobile: 0922 222 222");
    assert!(
        person.sees("picked Minh 0922222222"),
        "{:#?}",
        person.words()
    );
    person.taps("Cancel");
    assert!(person.sees("cancelled"), "{:#?}", person.words());
}

#[test]
fn a_weekly_event_returns_every_week() {
    let mut person = Person::opens("calendar");
    person.taps("New event");
    person.writes("Title", "Ăn phở");
    person.taps_all(&["Save", "Ăn phở", "Week", "Save"]);
    let mut person = person.opens_it_again(0);
    for (day, is_planned) in [
        ("Friday 8 January", true),
        ("Saturday 9 January", false),
        ("Friday 29 January", true),
    ] {
        person.taps(day);
        assert_eq!(person.sees("Ăn phở"), is_planned, "{day}");
    }
    person.taps_all(&["Later month", "Friday 26 February"]);
    assert!(person.sees("Ăn phở"));
    person.taps_all(&["Ăn phở", "Month", "Save"]);
    assert!(!person.sees("Ăn phở"), "{:#?}", person.words());
    person.taps("Monday 1 February");
    assert!(person.sees("Ăn phở"), "{:#?}", person.words());
}

fn shows(view: &[u8], words: &str) -> bool {
    view.windows(words.len())
        .any(|part| part == words.as_bytes())
}

#[test]
fn the_calendar_widget_moves_on_when_an_event_ends() {
    let mut person = Person::opens("calendar");
    let empty = person.shows_outside("widgets");
    assert!(shows(&empty[0].faces[0].moments[0].view, "Nothing"));
    person.taps("New event");
    person.writes("Title", "Ăn phở");
    person.taps_all(&["Save", "Ăn phở", "Week", "Save"]);
    let widgets = person.shows_outside("widgets");
    for face in &widgets[0].faces {
        let moments = &face.moments;
        assert_eq!(moments.len(), 3, "now and after each of two weeks");
        assert!(moments.iter().all(|moment| shows(&moment.view, "Ăn phở")));
        assert_eq!(moments[2].minute - moments[1].minute, 7 * 24 * 60);
        let links: Vec<_> = moments.iter().map(|moment| moment.link.as_str()).collect();
        assert_eq!(links, ["2027-1-1", "2027-1-8", "2027-1-15"]);
    }
    person.taps("Saturday 9 January");
    assert!(!person.sees("Ăn phở"), "{:#?}", person.words());
    person.app.open_link("2027-1-15").expect("link");
    person.waits(1000);
    assert!(person.sees("Ăn phở"), "{:#?}", person.words());
    let mut person = person.opens_it_again(DAY / 2);
    let later = person.shows_outside("widgets");
    let last = later[0].faces[0].moments.last().expect("a moment");
    assert_eq!(last.link, "2027-1-22", "events beyond two weeks");
    assert!(shows(&last.view, "Ăn phở"));
}

#[test]
fn a_running_timer_and_stopwatch_have_live_cards() {
    let mut person = Person::opens("clock");
    person.taps_all(&["Timer", "1 min", "Start"]);
    let running = person.shows_outside("live");
    let count = |card: &Widget| card.faces.iter().map(|face| face.moments.len()).sum();
    let counts: Vec<usize> = running.iter().map(count).collect();
    assert_eq!(counts, [2, 0], "the timer alone, in both sizes");
    assert!(shows(&running[0].faces[0].moments[0].view, "until "));
    person.waits(10_000);
    assert!(person.asked.is_empty(), "no work each second");
    person.taps("Pause");
    let paused = person.shows_outside("live");
    assert!(shows(&paused[0].faces[0].moments[0].view, "paused "));
    person.taps("Go on");
    person.waits(62_000);
    let ended = person.shows_outside("live");
    assert_eq!(ended.iter().map(count).sum::<usize>(), 0);
    person.taps_all(&["OK", "Stopwatch", "Start"]);
    let watching = person.shows_outside("live");
    assert!(shows(&watching[1].faces[0].moments[0].view, "since "));
    assert_eq!(count(&watching[0]), 0);
}

#[test]
fn a_row_reacts_to_taps_up_to_its_edges() {
    let reacts = |name, setup: &[&str], title: &str, words: &str, row: &str, opened: &str| {
        for (right, down) in [(0.5, 0.05), (0.5, 0.95), (0.02, 0.5), (0.98, 0.5)] {
            let mut person = Person::opens(name);
            person.taps(setup[0]);
            person.writes(title, words);
            person.taps_all(&setup[1..]);
            assert!(!person.sees(opened), "{name}: {:#?}", person.words());
            let area = person.finds(row).area;
            assert!(area.size.height >= 52.0, "{name}: {area:?}");
            let point = Point {
                x: area.origin.x + area.size.width * right,
                y: area.origin.y + area.size.height * down,
            };
            person.app.touch(Touch::Down(point)).expect("down");
            person.app.touch(Touch::Up(point)).expect("up");
            person.waits(1000);
            assert!(person.sees(opened), "{name} at {right}, {down}");
        }
    };
    let contact = ["New contact", "Save", "Back"];
    reacts("contacts", &contact, "Name", "Lan", "Lan", "Delete contact");
    let event = ["New event", "Save"];
    reacts(
        "calendar",
        &event,
        "Title",
        "Lunch",
        "Lunch",
        "Delete event",
    );
}

fn photo(width: usize, height: usize, color: [u8; 3]) -> Vec<u8> {
    png::encode_pixels(width, &vec![color; width * height])
}

#[derive(Clone, Copy)]
enum AskedBy {
    Nobody,
    Picking,
    Saving(&'static str),
}

fn opens_with_files(name: &'static str, files: &[(&str, Vec<u8>)], asked_by: AskedBy) -> Person {
    let bundle = Person::bundle(name, None, Saved::new(), NEW_YEAR);
    let mut program = build(&bundle, &KIT).expect("the app's code");
    program.is_picking = !matches!(asked_by, AskedBy::Nobody);
    if let AskedBy::Saving(name) = asked_by {
        program.offered = Some(name.to_owned());
    }
    let app = App::open(&program, Screen::new(SIZE, 1.0, Theme::Light)).expect("the app");
    let files = files
        .iter()
        .map(|(name, file)| ((*name).to_owned(), file.clone()));
    let mut person = Person {
        app,
        texts: None,
        name,
        kept: Saved::new(),
        files: files.collect(),
        asked: Vec::new(),
        preferences: Some(Preferences::default()),
        space: None,
    };
    person.waits(1000);
    person.waits(1000);
    person
}

fn area_of(person: &Person, [red, green, blue]: [u8; 3]) -> usize {
    let wanted = u32::from_be_bytes([0xFF, red, green, blue]);
    let pixels = person.app.canvas().pixels().iter();
    pixels.filter(|pixel| **pixel == wanted).count()
}

fn swipes(person: &mut Person, from: Point, to: Point) {
    person.app.touch(Touch::Down(from)).expect("down");
    for step in 1..=8_u8 {
        let part = f32::from(step) / 8.0;
        let point = Point {
            x: from.x + (to.x - from.x) * part,
            y: from.y + (to.y - from.y) * part,
        };
        person.app.touch(Touch::Move(point)).expect("move");
        person.waits(16);
    }
    person.app.touch(Touch::Up(to)).expect("up");
    person.waits(1000);
}

fn answer(person: &mut Person) -> (String, String, Vec<u8>) {
    let asked = core::mem::take(&mut person.asked);
    let [request] = &asked[..] else {
        panic!("one answer, not {asked:?}")
    };
    let (kind, text) = (request.kind.clone(), request.text.clone());
    (kind, text, request.data.clone())
}

const RED: [u8; 3] = [200, 10, 20];
const GREEN: [u8; 3] = [10, 200, 30];
const BLUE: [u8; 3] = [20, 30, 200];
const BLACK: [u8; 3] = [0, 0, 0];
const LEFT: Point = Point { x: 60.0, y: 400.0 };
const RIGHT: Point = Point { x: 300.0, y: 400.0 };

#[test]
fn photos_are_shown_turned_and_deleted() {
    let files = [
        ("ant.png", photo(400, 300, RED)),
        ("bee.png", photo(300, 400, GREEN)),
        ("cat.jpg", photo(50, 50, BLUE)),
        ("damaged.png", vec![1, 2, 3]),
    ];
    let mut person = opens_with_files("photos", &files, AskedBy::Nobody);
    for color in [RED, GREEN, BLUE] {
        let area = area_of(&person, color);
        assert!((13_000..15_000).contains(&area), "a square: {area}");
    }
    person.taps("ant");
    assert!(area_of(&person, RED) > 90_000, "the whole photo");
    let around = area_of(&person, BLACK);
    assert!(around > 150_000, "black around the photo: {around}");
    assert!(person.asks_for_dark_bars(), "{:#?}", person.asked);
    swipes(&mut person, RIGHT, LEFT);
    assert!(area_of(&person, GREEN) > 90_000, "the next photo");
    assert_eq!(area_of(&person, RED), 0);
    swipes(&mut person, LEFT, RIGHT);
    assert!(area_of(&person, RED) > 90_000, "the photo before");
    swipes(&mut person, LEFT, RIGHT);
    assert!(area_of(&person, RED) > 90_000, "nothing before the first");
    person.taps("Delete");
    assert_eq!(person.files.len(), 4, "asks first");
    person.taps("Delete photo");
    person.waits(1000);
    assert!(!person.files.contains_key("ant.png"));
    assert_eq!(person.files.len(), 3);
    assert!(!person.sees("ant"), "{:#?}", person.words());
    assert!(!person.asks_for_dark_bars(), "{:#?}", person.asked);
    assert!(area_of(&person, BLACK) < 10_000, "the grid is not black");
    assert!(area_of(&person, GREEN) > 13_000);
    person.taps("damaged");
    assert!(person.sees("Can't show"), "{:#?}", person.words());
}

#[test]
fn hundreds_of_photos_can_be_scrolled_and_opened() {
    let names: Vec<String> = (0..240).map(|number| format!("{number:03}.png")).collect();
    let red = photo(8, 8, RED);
    let files: Vec<_> = names
        .iter()
        .map(|name| (name.as_str(), red.clone()))
        .collect();
    let mut person = opens_with_files("photos", &files, AskedBy::Nobody);
    let full = area_of(&person, RED);
    assert!(full > 200_000, "{full}");
    let (low, high) = (Point { x: 180.0, y: 700.0 }, Point { x: 180.0, y: 200.0 });
    for _ in 0..10 {
        swipes(&mut person, low, high);
    }
    assert!(!person.sees("000"), "{:#?}", person.words());
    for _ in 0..300 {
        person.waits(16);
    }
    assert!(area_of(&person, RED) > 200_000);
    let label = person.words().swap_remove(12);
    for _ in 0..70 {
        person.taps(&label);
        person.waits(1000);
        assert!(area_of(&person, RED) > 100_000, "the whole photo");
        person.taps("Back");
    }
    person.waits(1000);
    assert!(area_of(&person, RED) > 200_000);
}

#[test]
fn a_large_photo_opens_beside_a_full_grid() {
    let names: Vec<String> = (0..30).map(|number| format!("{number:02}.png")).collect();
    let small = photo(300, 300, RED);
    let mut files: Vec<_> = names
        .iter()
        .map(|name| (name.as_str(), small.clone()))
        .collect();
    files.push(("00 large.png", photo(4000, 3480, GREEN)));
    let mut person = opens_with_files("photos", &files, AskedBy::Nobody);
    person.taps("00 large");
    person.waits(1000);
    assert!(area_of(&person, GREEN) > 90_000, "the whole photo");
    person.taps("Back");
    person.waits(1000);
    assert!(area_of(&person, RED) > 200_000, "the grid is there again");
}

#[test]
fn another_app_gets_the_one_photo_or_file_that_was_chosen() {
    let files = [
        ("ant.png", photo(4, 4, RED)),
        ("bee.png", photo(4, 4, BLUE)),
    ];
    for (name, label, called) in [("photos", "bee", "bee"), ("files", "bee.png", "bee.png")] {
        let mut person = opens_with_files(name, &files, AskedBy::Picking);
        person.taps(label);
        let wanted = ("picked file".into(), called.into(), b"bee.png".to_vec());
        assert_eq!(answer(&mut person), wanted);
        let mut person = opens_with_files(name, &files, AskedBy::Picking);
        person.taps("Cancel");
        assert_eq!(
            answer(&mut person),
            ("picked".into(), String::new(), vec![])
        );
    }
}

#[test]
fn another_app_saves_only_after_a_yes() {
    for name in ["photos", "files"] {
        for (choice, told) in [("Save", "keep"), ("Don't save", "picked")] {
            let mut person = opens_with_files(name, &[], AskedBy::Saving("Lan.png"));
            assert!(person.sees("Lan.png"), "{:#?}", person.words());
            assert!(person.asked.is_empty(), "nothing before the answer");
            person.taps(choice);
            assert_eq!(answer(&mut person), (told.into(), String::new(), vec![]));
        }
    }
}

#[test]
fn files_are_listed_found_read_and_deleted() {
    let files = [
        ("Hóa đơn.txt", "Tiền điện: 200 nghìn".into()),
        ("bee.png", photo(400, 300, GREEN)),
        ("long.txt", vec![b'a'; 70_000]),
        ("zeros", vec![0; 2_000]),
    ];
    let mut person = opens_with_files("files", &files, AskedBy::Nobody);
    assert!(area_of(&person, GREEN) > 1_000, "a small picture");
    assert!(person.sees("2 KB"), "{:#?}", person.words());
    person.taps("bee.png");
    assert!(area_of(&person, GREEN) > 90_000, "the whole picture");
    person.taps("Back");
    for unknown in ["long.txt", "zeros"] {
        person.taps(unknown);
        assert!(person.sees("Can't show"), "{unknown}");
        person.taps("Back");
    }
    person.writes("File name", "hoa don");
    assert!(!person.sees("zeros"), "{:#?}", person.words());
    person.taps("Hóa đơn.txt");
    assert!(person.sees("Tiền điện: 200 nghìn"), "{:#?}", person.words());
    person.taps_all(&["Delete", "Delete file"]);
    assert!(person.sees("Nothing found"), "{:#?}", person.words());
    assert_eq!(person.files.len(), 3);
    assert!(!person.files.contains_key("Hóa đơn.txt"));
}

#[test]
fn settings_change_the_whole_phone() {
    let mut person = Person::opens("settings");
    person.waits(1000);
    let before = person.preferences.expect("settings");
    person.taps_all(&["Colors", "Dark"]);
    person.taps_all(&["Text size", "115%"]);
    person.taps_all(&["Bold text", "Less motion"]);
    person.taps_all(&["Screen off after", "1 min"]);
    let wanted = [
        ("colors", "dark"),
        ("textSize", "115"),
        ("boldText", "true"),
        ("reduceMotion", "true"),
        ("screenOffAfter", "60"),
    ];
    let wanted = wanted
        .into_iter()
        .try_fold(before, |all, (name, value)| all.with(name, value));
    assert_eq!(person.preferences, wanted);
    person.taps("Language");
    person.taps("Tiếng Việt");
    assert!(person.sees("Cài đặt"), "{:#?}", person.words());
    assert!(person.asked.is_empty(), "the passcode only when asked");
    let (low, high) = (Point { x: 180.0, y: 600.0 }, Point { x: 180.0, y: 100.0 });
    swipes(&mut person, low, high);
    person.taps("Đổi mật mã");
    assert!(person.asked.is_empty(), "asks first");
    person.taps("Khóa và đổi");
    assert_eq!(person.asked.len(), 1);
}

#[test]
fn settings_show_what_the_system_kept() {
    let mut person = Person::opens("settings");
    person.waits(1000);
    person.preferences = None;
    person.taps("Bold text");
    person.waits(1000);
    assert!(person.sees("can't be read"), "{:#?}", person.words());
}

#[test]
fn settings_list_the_apps_and_ask_to_remove_only_what_was_installed() {
    let mut person = Person::opens("settings");
    let (low, high) = (Point { x: 180.0, y: 700.0 }, Point { x: 180.0, y: 200.0 });
    swipes(&mut person, low, high);
    person.taps("Apps and storage");
    assert!(person.sees("can't be read"), "{:#?}", person.words());
    person.taps("Back");
    person.space = Some(concat!(
        "space\t60817408\t67108864\t0.1.0\n",
        "builtin\t2\t900\tedit\t#C98A12\tNotes\tGhi chú\t\n",
        "installed\t1000\t5242880\tpicture\t#3A6EA5\tGuest\t\tallowed\n",
    ));
    person.app.set_active(false).expect("background");
    person.waits(1000);
    person.app.set_active(true).expect("active");
    person.waits(1000);
    person.taps("Apps and storage");
    for words in ["58.0 MB", "64.0 MB", "0.1.0", "900 B", "5.0 MB"] {
        assert!(person.sees(words), "{words}: {:#?}", person.words());
    }
    assert!(!person.sees("Remove Notes"), "{:#?}", person.words());
    let (guest, notes) = (person.middle_of("Guest").y, person.middle_of("Notes").y);
    assert!(guest < notes, "the largest comes first");
    assert!(!person.sees("Internet for Notes"), "it never asked");
    person.taps("Internet for Guest");
    let asked = person.asked.pop().expect("a change");
    assert_eq!(asked.kind, "settings internet");
    assert_eq!(asked.text, "1000 0");
    person.taps("Remove Guest");
    let asked = person.asked.pop().expect("a question");
    assert_eq!(asked.kind, "settings remove");
    assert_eq!(asked.text, "1000");
    person.speaks_vietnamese();
    person.waits(1000);
    assert!(person.sees("Ghi chú"), "{:#?}", person.words());
    assert!(person.sees("Gỡ Guest"), "{:#?}", person.words());
    assert!(person.sees("58,0 MB"), "{:#?}", person.words());
}

#[test]
fn settings_show_the_address_of_the_phone() {
    let mut person = Person::opens("settings");
    person.taps("Internet");
    assert!(person.sees("can't be read"), "{:#?}", person.words());
    person.taps("Back");
    for (space, status, v4, v6) in [
        ("addresses\t\t\n", "Not connected", "None", "None"),
        ("addresses\t10.0.2.15\t\n", "Connected", "10.0.2.15", "None"),
        ("addresses\t\tfd00::5\n", "Connected", "None", "fd00::5"),
    ] {
        person.space = Some(space);
        person.taps("Internet");
        let words = person.words();
        for pair in [
            ["Status", status],
            ["IPv4 address", v4],
            ["IPv6 address", v6],
        ] {
            assert!(words.windows(2).any(|near| near == pair), "{words:#?}");
        }
        person.taps("Back");
    }
}

fn starts_message(person: &mut Person, number: &str) {
    person.taps("New message");
    person.writes("Phone number", number);
    person.taps("Continue");
}

#[test]
fn messages_stay_and_are_never_called_sent() {
    let mut person = Person::opens("messages");
    starts_message(&mut person, "0901234567");
    person.writes("Message", "Chào bạn");
    assert!(person.sees("8/70"), "{:#?}", person.words());
    person.taps("Send");
    assert!(person.sees("Not sent"), "{:#?}", person.words());
    person.writes("Message", "wait");
    assert!(person.sees("4/160"), "{:#?}", person.words());
    let mut person = person.opens_it_again(DAY);
    assert!(person.sees("Draft: wait"), "{:#?}", person.words());
    starts_message(&mut person, "+84 901 234 567");
    assert!(
        person.sees("Chào bạn"),
        "the same number: {:#?}",
        person.words()
    );
    person.taps_all(&["Delete conversation", "Delete"]);
    let person = person.opens_it_again(DAY);
    assert!(person.sees("No messages yet"), "{:#?}", person.words());
}

#[test]
fn a_message_is_sent_delivered_and_answered() {
    let mut person = Person::opens("messages");
    person.joins_the_network();
    starts_message(&mut person, "0900000001");
    person.writes("Message", "Chào bạn");
    person.taps("Send");
    assert!(person.sees("· Sen"), "{:#?}", person.words());
    for _ in 0..10 {
        person.waits(1000);
    }
    assert!(person.sees("Delivered"), "{:#?}", person.words());
    let echoes = |person: &Person| {
        let words = person.words();
        words.iter().filter(|word| *word == "Chào bạn").count()
    };
    assert_eq!(echoes(&person), 2, "{:#?}", person.words());
    let person = person.opens_it_again(DAY);
    assert!(!person.sees(", New"), "{:#?}", person.words());
    assert!(person.sees("Chào bạn"), "{:#?}", person.words());
}

#[test]
fn a_message_to_nobody_is_called_not_sent() {
    let mut person = Person::opens("messages");
    person.joins_the_network();
    starts_message(&mut person, "0900000002");
    person.writes("Message", "a");
    person.taps("Send");
    person.waits(2000);
    assert!(person.sees("Not sent"), "{:#?}", person.words());
}

#[test]
fn long_messages_are_counted_like_the_network_counts_them() {
    for (text, count) in [
        ("a".repeat(160), "160/160"),
        ("a".repeat(161), "161/306 · 2 SMS"),
        ("€".repeat(80), "160/160"),
        ("€".repeat(153), "306/459 · 3 SMS"),
        ("ế".repeat(70), "70/70"),
        ("ế".repeat(71), "71/134 · 2 SMS"),
        ("😀".repeat(35), "70/70"),
    ] {
        let mut person = Person::opens("messages");
        starts_message(&mut person, "0901234567");
        person.writes("Message", &text);
        assert!(person.sees(count), "{count}: {:#?}", person.words());
    }
}

#[test]
fn an_app_gets_the_shared_folder_but_cannot_have_its_own_too() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("shared-folder");
    drop(fs::remove_dir_all(&root));
    fs::create_dir_all(root.join("one")).expect("folder");
    fs::create_dir_all(root.join("shared")).expect("folder");
    fs::write(root.join("one/main.luau"), "return {}").expect("file");
    fs::write(root.join("shared/look.luau"), "return {}").expect("file");
    let bundle = folder::read(&root.join("one")).expect("the app");
    assert_eq!(bundle.modules[0].0, "shared/look");
    assert!(
        folder::read(&root.join("shared")).is_err(),
        "shared is no app"
    );
    fs::write(root.join("one/shared.luau"), "return {}").expect("file");
    let problem = folder::read(&root.join("one")).expect_err("two shared folders");
    assert!(problem.to_string().contains("has its own 'shared'"));
}
