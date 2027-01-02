use std::fs;
use std::path::Path;

use choscormobile_apphost::app::{Bundle, Clock};
use choscormobile_apphost::device::Device as _;
use choscormobile_apphost::phone::{Look, Phone};
use choscormobile_apphost::{folder, png};
use choscormobile_shell::Surface;
use choscormobile_ui::{KeyPress, Language, Point, Size, Spoken, Theme, Touch};

const SIZE: Size = Size {
    width: 360.0,
    height: 640.0,
};
const NEW_YEAR: u64 = 1_798_797_060_000;
const PAGE: &str = "<!DOCTYPE html><meta name=viewport content='width=device-width'>\
<title>Chợ nhỏ</title><link rel=stylesheet href=https://styles.example/a.css>\
<body><a href=https://next.example/a?b#c>Next</a>\
<form action=https://find.example/go method=post><input name=q><input type=hidden name=z value=1></form>";
const SHEET: &str = "body { margin: 0; background: #00ff00 } a { display: block; height: 100px; background: #0000ff }\
 input { display: block; width: 200px; height: 60px }";
const GREEN: u32 = 0xFF00_FF00;
const BLUE: u32 = 0xFF00_00FF;

fn phone() -> Phone {
    let system = Path::new(env!("CARGO_MANIFEST_DIR")).join("../system");
    let home = folder::read(&system.join("home.luau")).expect("the home screen");
    let browser = folder::read(&system.join("apps/browser")).expect("the browser");
    let look = Look {
        size: SIZE,
        scale: 2.0,
        theme: Theme::Light,
        language: Language::English,
    };
    let clock = Clock {
        milliseconds: NEW_YEAR,
        ..Clock::default()
    };
    let built_in: [Bundle; 1] = [browser];
    let mut phone = Phone::start(&home, &built_in, look, clock).expect("the phone starts");
    settle(&mut phone);
    phone
}

fn serve(phone: &mut Phone, host: &str, head: &str, body: &str) {
    let answer = format!(
        "HTTP/1.1 {head}\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    phone.internet.serve(host, answer.as_bytes());
}

fn settle(phone: &mut Phone) {
    for _ in 0..40 {
        phone.advance(50).expect("time passes");
    }
}

fn tap(phone: &mut Phone, place: Point) {
    phone.touch(Touch::Down(place)).expect("down");
    phone.touch(Touch::Up(place)).expect("up");
    settle(phone);
}

fn spoken(phone: &Phone) -> Vec<Spoken> {
    let surface = phone.shell().in_front();
    let app = phone.app(surface).expect("what is in front runs");
    app.spoken()
}

fn press(phone: &mut Phone, label: &str) {
    let all = spoken(phone);
    let found = all.iter().find(|item| item.label == label);
    let area = found
        .unwrap_or_else(|| panic!("nothing is called {label}: {all:#?}"))
        .area;
    let top = if phone.shell().in_front() == Surface::Home {
        0.0
    } else {
        BAR
    };
    tap(
        phone,
        Point {
            x: area.origin.x + area.size.width / 2.0,
            y: top + area.origin.y + area.size.height / 2.0,
        },
    );
}

const BAR: f32 = 32.0;

fn address(phone: &Phone) -> String {
    let all = spoken(phone);
    let found = all.iter().find(|item| item.label == "Address");
    found.map_or_else(String::new, |item| item.value.clone())
}

fn write(phone: &mut Phone, text: &str) {
    for letter in text.chars() {
        let key = KeyPress::Text(letter.to_string());
        phone.type_key(&key).expect("a key");
    }
    settle(phone);
}

fn color(phone: &mut Phone, x: i32, y: i32) -> u32 {
    phone.take_damage();
    phone.canvas().pixel(x * 2, y * 2)
}

fn save(phone: &mut Phone, name: &str) {
    phone.take_damage();
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/pictures");
    fs::create_dir_all(&folder).expect("folder");
    fs::write(folder.join(name), png::encode(phone.canvas())).expect("picture");
}

fn opens(phone: &mut Phone, place: &str) {
    press(phone, "Address");
    let old = address_typed(phone);
    for _ in old.chars() {
        phone.type_key(&KeyPress::Delete).expect("delete");
    }
    write(phone, place);
    phone.type_key(&KeyPress::Return).expect("return");
    settle(phone);
}

fn address_typed(phone: &Phone) -> String {
    let all = spoken(phone);
    let found = all.iter().find(|item| item.label == "Address or search");
    found.map_or_else(String::new, |item| item.value.clone())
}

#[test]
fn a_page_opens_with_its_styles_links_forms_and_cookies() {
    let mut phone = phone();
    serve(
        &mut phone,
        "shop.example",
        "200 OK\r\nContent-Type: text/html; charset=utf-8\r\nSet-Cookie: a=1; Path=/; Secure; HttpOnly\r\nSet-Cookie: b=2; Domain=example.com",
        PAGE,
    );
    serve(
        &mut phone,
        "old.example",
        "301 Go\r\nLocation: https://shop.example/",
        "",
    );
    serve(
        &mut phone,
        "styles.example",
        "200 OK\r\nContent-Type: text/css",
        SHEET,
    );
    serve(
        &mut phone,
        "next.example",
        "200 OK\r\nContent-Type: text/plain",
        "a <b> c",
    );
    serve(
        &mut phone,
        "find.example",
        "200 OK\r\nContent-Type: text/html",
        "<title>Found</title>",
    );
    press(&mut phone, "Browser");
    save(&mut phone, "browser-start.png");
    opens(&mut phone, "old.example");
    press(&mut phone, "Allow");
    settle(&mut phone);
    save(&mut phone, "browser-page.png");
    assert_eq!(address(&phone), "https://shop.example/");
    assert_eq!(color(&mut phone, 300, 90), BLUE);
    assert_eq!(color(&mut phone, 300, 300), GREEN);
    assert!(says(&phone, "Chợ nhỏ"));
    assert!(!asked(&phone, "styles.example").contains("Cookie"));

    press(&mut phone, "Load again");
    let again = asked(&phone, "shop.example");
    assert!(again.contains("Cookie: a=1\r\n"), "{again}");

    tap(&mut phone, Point { x: 100.0, y: 160.0 });
    save(&mut phone, "browser-typing.png");
    assert!(says(&phone, "Done"), "{}", phone.take_log());
    write(&mut phone, "phở & bún");
    save(&mut phone, "browser-typing.png");
    phone.type_key(&KeyPress::Return).expect("return");
    settle(&mut phone);
    assert_eq!(address(&phone), "https://find.example/go");
    let sent = asked(&phone, "find.example");
    assert!(sent.starts_with("POST /go HTTP/1.1\r\n"), "{sent}");
    assert!(sent.contains("Content-Type: application/x-www-form-urlencoded\r\n"));
    assert!(
        sent.ends_with("\r\n\r\nq=ph%E1%BB%9F+%26+b%C3%BAn&z=1"),
        "{sent}"
    );
    assert!(!sent.contains("Cookie"));

    press(&mut phone, "Back");
    assert_eq!(address(&phone), "https://shop.example/");
    assert_eq!(color(&mut phone, 300, 90), BLUE);
    tap(&mut phone, Point { x: 100.0, y: 80.0 });
    assert_eq!(address(&phone), "https://next.example/a?b#c");
    assert!(asked(&phone, "next.example").starts_with("GET /a?b HTTP/1.1\r\n"));
    press(&mut phone, "More");
    press(&mut phone, "Add bookmark");
    press(&mut phone, "More");
    press(&mut phone, "Start page");
    assert!(says(&phone, "Bookmarks") && says(&phone, "Recent"));
    save(&mut phone, "browser-places.png");
}

#[test]
fn pages_scroll_and_glide_and_keep_their_place() {
    let mut phone = phone();
    let long = "<!DOCTYPE html><meta name=viewport content='width=device-width'><body style='margin:0'>\
        <div style='height:1000px;background:#00f'></div><div style='height:3000px;background:#0f0'></div>\
        <a href=https://other.example/ style='position:fixed;top:0;left:0;width:60px;height:60px;background:#f00'></a>";
    serve(&mut phone, "long.example", "200 OK", long);
    serve(&mut phone, "other.example", "200 OK", "<body>Other");
    press(&mut phone, "Browser");
    opens(&mut phone, "long.example");
    press(&mut phone, "Allow");
    settle(&mut phone);
    assert_eq!(color(&mut phone, 200, 400), BLUE);
    let place = |y: f32| Point { x: 180.0, y };
    for _ in 0..2 {
        phone.touch(Touch::Down(place(500.0))).expect("down");
        for step in 1..=10_u8 {
            phone.advance(16).expect("time passes");
            let to = place(500.0 - 40.0 * f32::from(step));
            phone.touch(Touch::Move(to)).expect("move");
        }
        phone.touch(Touch::Up(place(100.0))).expect("up");
        settle(&mut phone);
    }
    assert_eq!(color(&mut phone, 200, 400), GREEN, "it scrolled");
    assert_eq!(color(&mut phone, 20, 50), 0xFFFF_0000, "the corner stays");
    tap(&mut phone, Point { x: 20.0, y: 50.0 });
    assert_eq!(address(&phone), "https://other.example/");
    press(&mut phone, "Back");
    assert_eq!(color(&mut phone, 200, 400), GREEN, "back where it was");
}

#[test]
fn scripts_change_pages_and_their_history() {
    let mut phone = phone();
    let page = "<!DOCTYPE html><meta name=viewport content='width=device-width'><body style='margin:0;background:#0f0'>\
        <div id=box style='height:100px;background:#00f'></div><p id=later>Early<script src=https://code.example/app.js></script>";
    let script = "const box = document.getElementById('box');\
        const show = () => { box.style.background = location.pathname === '/two' ? '#f00' : '#00f' };\
        box.addEventListener('click', () => { history.pushState({}, '', '/two'); show() });\
        addEventListener('popstate', show);\
        setTimeout(() => { document.body.style.background = '#ff0' }, 3000);";
    serve(&mut phone, "app.example", "200 OK", page);
    serve(
        &mut phone,
        "code.example",
        "200 OK\r\nContent-Type: text/javascript",
        script,
    );
    press(&mut phone, "Browser");
    opens(&mut phone, "app.example");
    press(&mut phone, "Allow");
    for _ in 0..3 {
        settle(&mut phone);
    }
    let on_box = Point { x: 100.0, y: 80.0 };
    assert_eq!(color(&mut phone, 100, 400), 0xFFFF_FF00, "the timer rang");
    assert_eq!(color(&mut phone, 200, 80), BLUE);
    tap(&mut phone, on_box);
    assert_eq!(color(&mut phone, 200, 80), 0xFFFF_0000, "the tap was heard");
    assert_eq!(address(&phone), "https://app.example/two");
    press(&mut phone, "Back");
    assert_eq!(address(&phone), "https://app.example/");
    assert_eq!(color(&mut phone, 200, 80), BLUE, "the script heard Back");
    assert_eq!(color(&mut phone, 100, 400), 0xFFFF_FF00, "the page stayed");
}

fn script(text: &str) -> String {
    format!(
        "<!DOCTYPE html><body><script>\
        const tell = (word) => history.replaceState({{}}, '', '/told/' + word);\
        {text}</script>"
    )
}

#[test]
fn scripts_read_what_other_sites_allow() {
    let mut phone = phone();
    let page = script(
        "const one = (place, options) => fetch(place, options)\
        .then((answer) => answer.text().then((text) => text + (answer.headers.get('x-more') || '')), () => 'no');\
        (async () => {\
        const found = [await one('/data', { headers: { Cookie: 'fake=1', Origin: 'x', 'Sec-X': 'y', 'X-Own': 'z' } })];\
        found.push(await one('https://open.test/'));\
        found.push(await one('https://open.test/', { credentials: 'include' }));\
        found.push(await one('https://closed.test/'));\
        found.push(await one('https://careful.test/', { method: 'PUT', body: 'new' }));\
        found.push(await one('https://careful.test/', { method: 'DELETE' }));\
        found.push(await one('https://moves.test/'));\
        found.push(await one('https://closed.test/', { mode: 'no-cors', method: 'POST', body: 'plain' }));\
        found.push(await one('https://closed.test/', { mode: 'no-cors', method: 'PUT' }));\
        tell(found.join()) })();",
    );
    serve(
        &mut phone,
        "app.example",
        "200 OK\r\nSet-Cookie: in=1",
        &page,
    );
    serve(&mut phone, "app.example/data", "200 OK\r\nX-More: !", "own");
    let open = "200 OK\r\nAccess-Control-Allow-Origin: *\r\nX-More: !\r\nSet-Cookie: follow=1";
    serve(&mut phone, "open.test", open, "open");
    serve(&mut phone, "closed.test", "200 OK", "closed");
    let careful = "200 OK\r\nAccess-Control-Allow-Origin: https://app.example\r\n\
        Access-Control-Allow-Methods: PUT\r\nAccess-Control-Expose-Headers: X-More\r\nX-More: !";
    serve(&mut phone, "careful.test", careful, "put");
    let moves = "302 Found\r\nAccess-Control-Allow-Origin: *\r\nLocation: https://careful.test/";
    serve(&mut phone, "moves.test", moves, "");
    press(&mut phone, "Browser");
    opens(&mut phone, "app.example");
    press(&mut phone, "Allow");
    for _ in 0..4 {
        settle(&mut phone);
    }
    assert_eq!(
        address(&phone),
        "https://app.example/told/own!,open,no,no,put!,no,no,,no"
    );
    let all = &phone.internet.asked;
    let of = |host: &str| -> Vec<&str> {
        let to_host = all.iter().filter(|(asked, _)| asked == host);
        to_host.map(|(_, text)| text.as_str()).collect()
    };
    let own = of("app.example")[1];
    assert!(
        own.contains("cookie: in=1\r\n") && own.contains("x-own: z\r\n"),
        "{own}"
    );
    assert!(!own.contains("fake") && !own.contains("sec-x") && !own.contains("origin:"));
    for asked in of("open.test") {
        assert!(asked.contains("origin: https://app.example\r\n"), "{asked}");
        assert!(!asked.contains("cookie"), "{asked}");
    }
    let lines: Vec<&str> = of("careful.test")
        .iter()
        .filter_map(|text| text.lines().next())
        .collect();
    let wanted = [
        "OPTIONS / HTTP/1.1",
        "PUT / HTTP/1.1",
        "OPTIONS / HTTP/1.1",
        "GET / HTTP/1.1",
    ];
    assert_eq!(lines, wanted);
    assert!(of("careful.test")[3].contains("origin: null\r\n"));
    assert_eq!(of("closed.test").len(), 2);
}

#[test]
fn a_canvas_keeps_pictures_of_other_sites_to_itself() {
    let mut phone = phone();
    let page = script(
        "const look = (place) => new Promise((done) => {\
        const shown = new Image(); shown.onerror = () => done('lost'); shown.onload = () => {\
        const x = document.createElement('canvas').getContext('2d'); x.drawImage(shown, 0, 0);\
        try { done(x.getImageData(1, 1, 1, 1).data[1]) } catch (error) { done(error.name) } };\
        shown.src = place });\
        (async () => { const found = [];\
        for (const place of ['/p.svg', 'https://other.test/p.svg', '/moves.svg']) found.push(await look(place));\
        tell(found.join()) })();",
    );
    let picture = "<svg xmlns='http://www.w3.org/2000/svg' width='9' height='9'>\
        <rect width='9' height='9' fill='#0f0'/></svg>";
    let head = "200 OK\r\nContent-Type: image/svg+xml";
    serve(&mut phone, "app.example", "200 OK", &page);
    serve(&mut phone, "app.example/p.svg", head, picture);
    serve(&mut phone, "other.test/p.svg", head, picture);
    let moves = "302 Found\r\nLocation: https://other.test/p.svg";
    serve(&mut phone, "app.example/moves.svg", moves, "");
    press(&mut phone, "Browser");
    opens(&mut phone, "app.example");
    press(&mut phone, "Allow");
    for _ in 0..4 {
        settle(&mut phone);
    }
    assert_eq!(
        address(&phone),
        "https://app.example/told/255,SecurityError,SecurityError"
    );
}

#[test]
fn cookies_and_storage_stay_with_their_site() {
    let mut phone = phone();
    let page = script(
        "const before = [localStorage.length, sessionStorage.length, document.cookie];\
        localStorage.setItem('a', 'b'); sessionStorage.setItem('a', 'b');\
        document.cookie = 'mine=1'; document.cookie = 'hidden=0'; document.cookie = 'wide=1; domain=example';\
        document.cookie = 'quiet=1; httponly';\
        fetch('/data').then(() => tell([...before, document.cookie].join()));",
    );
    let head = "200 OK\r\nSet-Cookie: hidden=1; HttpOnly\r\nSet-Cookie: seen=1";
    for host in ["one.example", "two.test"] {
        serve(&mut phone, host, head, &page);
        serve(&mut phone, &format!("{host}/data"), "200 OK", "");
    }
    press(&mut phone, "Browser");
    opens(&mut phone, "one.example");
    press(&mut phone, "Allow");
    settle(&mut phone);
    let first = "told/0,0,seen=1,seen=1;%20mine=1";
    assert_eq!(address(&phone), format!("https://one.example/{first}"));
    let sent = asked(&phone, "one.example");
    assert!(
        sent.contains("cookie: hidden=1; seen=1; mine=1\r\n"),
        "{sent}"
    );
    opens(&mut phone, "two.test");
    assert_eq!(address(&phone), format!("https://two.test/{first}"));
    opens(&mut phone, "one.example");
    let second = "told/1,1,mine=1;%20seen=1,seen=1;%20mine=1";
    assert!(
        address(&phone).starts_with("https://one.example/told/1,1,"),
        "{} {second}",
        address(&phone)
    );
}

#[test]
fn sites_are_kept_apart() {
    let mut phone = phone();
    let bank = "<!DOCTYPE html><meta name=viewport content='width=device-width'><body style=margin:0><a href=/more style='display:block;height:100px'>More</a>";
    let head = "200 OK\r\nSet-Cookie: all=1; SameSite=None\r\nSet-Cookie: usual=2\r\nSet-Cookie: own=3; SameSite=Strict";
    serve(&mut phone, "www.bank.example", head, bank);
    let other = "<!DOCTYPE html><meta name=viewport content='width=device-width'><body style=margin:0>\
        <a href='https://www.bank.example/?utm_source=x&id=7' style='display:block;height:100px'>Bank</a>\
        <form action=https://www.bank.example/pay method=post><input name=q style='display:block;height:60px;width:200px'></form>";
    serve(&mut phone, "shop.test", "200 OK", other);
    press(&mut phone, "Browser");
    opens(&mut phone, "www.bank.example");
    press(&mut phone, "Allow");
    settle(&mut phone);
    let link = Point { x: 100.0, y: 80.0 };
    assert_eq!(phone.fresh_desks, 1);
    tap(&mut phone, link);
    assert_eq!(address(&phone), "https://www.bank.example/more");
    assert_eq!(phone.fresh_desks, 1, "the same site goes on");
    let asked_for = asked(&phone, "www.bank.example");
    assert!(asked_for.contains("Cookie: all=1; usual=2; own=3\r\n"));

    opens(&mut phone, "shop.test");
    assert_eq!(phone.fresh_desks, 2);
    tap(&mut phone, link);
    assert_eq!(phone.fresh_desks, 3);
    let asked_for = asked(&phone, "www.bank.example");
    assert!(
        asked_for.starts_with("GET /?id=7 HTTP/1.1\r\n"),
        "{asked_for}"
    );
    assert!(
        asked_for.contains("Cookie: all=1; usual=2\r\n"),
        "{asked_for}"
    );

    press(&mut phone, "Back");
    tap(&mut phone, Point { x: 100.0, y: 150.0 });
    phone.type_key(&KeyPress::Return).expect("return");
    settle(&mut phone);
    let asked_for = asked(&phone, "www.bank.example");
    assert!(
        asked_for.starts_with("POST /pay HTTP/1.1\r\n"),
        "{asked_for}"
    );
    assert!(asked_for.contains("Cookie: all=1\r\n"), "{asked_for}");
}

#[test]
fn trackers_hear_nothing() {
    let mut phone = phone();
    let page = "<!DOCTYPE html><body><img src=https://ad.doubleclick.net/x.png><img src=https://pictures.test/x.png>";
    serve(&mut phone, "news.test", "200 OK", page);
    serve(&mut phone, "ad.doubleclick.net", "200 OK", "");
    serve(&mut phone, "pictures.test", "200 OK", "");
    press(&mut phone, "Browser");
    opens(&mut phone, "news.test");
    press(&mut phone, "Allow");
    settle(&mut phone);
    let hosts: Vec<&str> = phone
        .internet
        .asked
        .iter()
        .map(|(host, _)| host.as_str())
        .collect();
    assert_eq!(hosts, ["news.test", "pictures.test"]);
    let (_, first) = &phone.internet.asked[0];
    assert!(first.contains("Sec-GPC: 1\r\n"));
    opens(&mut phone, "ad.doubleclick.net");
    assert!(
        !asked(&phone, "ad.doubleclick.net").is_empty(),
        "the person may go there"
    );
}

#[test]
fn a_page_comes_back_after_what_draws_it_stops() {
    let mut phone = phone();
    let blue = "<!DOCTYPE html><body style='margin:0;background:#00f'><div style='height:90px;background:#0f0'>";
    serve(&mut phone, "blue.example", "200 OK", blue);
    press(&mut phone, "Browser");
    opens(&mut phone, "blue.example");
    press(&mut phone, "Allow");
    settle(&mut phone);
    let middle = Point { x: 200.0, y: 400.0 };
    let count = phone.internet.asked.len();
    phone.stop_pages(false);
    tap(&mut phone, middle);
    assert_eq!(phone.internet.asked.len(), count + 1, "it was read again");
    assert_eq!(color(&mut phone, 200, 400), BLUE);
    phone.stop_pages(true);
    tap(&mut phone, middle);
    assert!(says(&phone, "The page needed too much memory or broke"));
    press(&mut phone, "Try again");
    assert_eq!(color(&mut phone, 200, 400), BLUE);
    assert_eq!(phone.internet.asked.len(), count + 2);
}

#[test]
fn going_back_leaves_a_page_that_is_still_loading() {
    let mut phone = phone();
    let blue = "<!DOCTYPE html><body style='margin:0;background:#00f'><div style='height:90px;background:#0f0'>";
    serve(&mut phone, "blue.example", "200 OK", blue);
    phone.internet.serve("slow.example", b"");
    press(&mut phone, "Browser");
    opens(&mut phone, "blue.example");
    press(&mut phone, "Allow");
    settle(&mut phone);
    let count = phone.internet.asked.len();
    opens(&mut phone, "slow.example");
    assert_eq!(address(&phone), "https://slow.example/");
    press(&mut phone, "Back");
    assert_eq!(address(&phone), "https://blue.example/");
    assert!(!says(&phone, "Stop"), "nothing loads any more");
    assert_eq!(phone.internet.asked.len(), count + 1, "it was read again");
}

#[test]
fn what_cannot_be_opened_says_why() {
    let mut phone = phone();
    serve(
        &mut phone,
        "file.example",
        "200 OK\r\nContent-Type: application/zip",
        "PK",
    );
    serve(
        &mut phone,
        "round.example",
        "302 Go\r\nLocation: https://round.example/",
        "",
    );
    serve(
        &mut phone,
        "html.duckduckgo.com",
        "200 OK",
        "<title>Results</title>",
    );
    press(&mut phone, "Browser");
    opens(&mut phone, "file.example");
    press(&mut phone, "Allow");
    settle(&mut phone);
    assert!(says(&phone, "This kind of file can't be shown."));
    opens(&mut phone, "nobody.example");
    assert!(says(&phone, "No site has this address."));
    opens(&mut phone, "round.example");
    assert!(says(&phone, "The site sent an answer that can't be read."));
    opens(&mut phone, "giá vàng");
    assert_eq!(
        address(&phone),
        "https://html.duckduckgo.com/html/?q=gi%C3%A1+v%C3%A0ng"
    );
    assert!(says(&phone, "Results"));
}

fn says(phone: &Phone, words: &str) -> bool {
    spoken(phone).iter().any(|item| item.label.contains(words))
}

fn asked(phone: &Phone, host: &str) -> String {
    let mut all = phone.internet.asked.iter().rev();
    let found = all.find(|(asked, _)| asked == host);
    found.map_or_default(|(_, text)| text.clone())
}

#[test]
fn frames_of_other_sites_know_nothing_about_the_reader() {
    let mut phone = phone();
    let cookies = "200 OK\r\nSet-Cookie: who=me; SameSite=None";
    let inside = "<!DOCTYPE html><body style='margin:0;background:#0f0'><script>\
        let taps = 0; onclick = () => { taps++; document.body.style.background = '#00f' };\
        localStorage.setItem('a', 'b'); document.cookie = 'mine=1';\
        fetch('/data').then((answer) => answer.text()).then((text) =>\
        parent.postMessage([text, localStorage.length, document.cookie].join(), 'https://shop.test'));\
        parent.postMessage('not for you', 'https://other.test');</script>";
    serve(&mut phone, "pay.example", cookies, inside);
    serve(&mut phone, "pay.example/data", "200 OK", "own");
    let no = "200 OK\r\nX-Frame-Options: DENY";
    serve(&mut phone, "never.test", no, inside);
    let some =
        "200 OK\r\nContent-Security-Policy: default-src *; frame-ancestors 'self' *.friend.test";
    serve(&mut phone, "picky.test", some, inside);
    serve(&mut phone, "www.shop.test", cookies, inside);
    serve(&mut phone, "www.shop.test/data", "200 OK", "sister");
    let page = script(
        "document.body.style.margin = 0; document.cookie = 'top=1; domain=shop.test'; const found = [];\
        onmessage = (event) => { found.push(event.origin.slice(8) + '=' + event.data); tell(found.sort().join(';')) };\
        setTimeout(() => { for (const place of ['pay.example', 'never.test', 'picky.test', 'www.shop.test'])\
        document.body.insertAdjacentHTML('beforeend',\
        `<iframe src='https://${place}/' style='display:block;border:0;width:200px;height:60px'></iframe>`) }, 300);",
    );
    let page = format!("<meta name=viewport content='width=device-width'>{page}");
    serve(&mut phone, "shop.test", "200 OK", &page);
    press(&mut phone, "Browser");
    opens(&mut phone, "pay.example");
    press(&mut phone, "Allow");
    settle(&mut phone);
    opens(&mut phone, "shop.test");
    for _ in 0..4 {
        settle(&mut phone);
    }
    assert_eq!(
        address(&phone),
        "https://shop.test/told/pay.example=own,1,;www.shop.test=sister,1,top=1;%20who=me;%20mine=1"
    );
    let all = &phone.internet.asked;
    let of = |host: &str| -> Vec<&str> {
        let to_host = all.iter().filter(|(asked, _)| asked == host);
        to_host.map(|(_, text)| text.as_str()).collect()
    };
    let paid = of("pay.example");
    assert!(
        paid[1].to_lowercase().contains("cookie: who=me"),
        "{}",
        paid[1]
    );
    assert_eq!(paid.len(), 4);
    for asked in &paid[2..] {
        assert!(!asked.to_lowercase().contains("cookie"), "{asked}");
    }
    assert!(
        paid[2].contains("Referer: https://shop.test/\r\n"),
        "{}",
        paid[2]
    );
    assert!(
        paid[3].contains("referer: https://pay.example/\r\n"),
        "{}",
        paid[3]
    );
    assert!(of("www.shop.test")[0].contains("Cookie: top=1\r\n"));
    assert_eq!((of("never.test").len(), of("picky.test").len()), (1, 1));
    save(&mut phone, "browser-frames.png");
    let first = Point { x: 50.0, y: 60.0 };
    assert_eq!(color(&mut phone, 50, 60), GREEN);
    tap(&mut phone, first);
    assert_eq!(color(&mut phone, 50, 60), BLUE);
    assert_eq!(
        color(&mut phone, 50, 120),
        0xFFFF_FFFF,
        "a refused frame stays empty"
    );
    opens(&mut phone, "pay.example");
}
