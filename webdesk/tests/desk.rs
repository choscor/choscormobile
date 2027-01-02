use choscormobile_webdesk::{Desk, Moment, Order, Reply};

const PAGE: &str = "<title>A</title><meta name=viewport content='width=device-width'>\
<body style='margin:0;height:2000px;background:#00f'><a href=b>b</a><select><option>1<option>2</select><input name=q>";

fn order(desk: &mut Desk, kind: &str, text: &str, data: &[u8], now: u64) -> Option<Reply> {
    desk.answer(&Order {
        kind,
        text,
        data,
        moment: Moment {
            now,
            unix: now,
            seed: 1,
            secret: [7; 8],
        },
    })
}

fn open(kind: &str, packing: &str, data: &[u8]) -> (Desk, Option<Vec<String>>) {
    let mut desk = Desk::new(1.0);
    let text = format!("100 200\nlight\n0\n{kind}\n{packing}\nhttps://a.example/\n\n0 0");
    let reply = order(&mut desk, "page open", &text, data, 0);
    (desk, reply.map(words))
}

fn words(reply: Reply) -> Vec<String> {
    let parts = reply.parts.into_iter();
    parts.map(|part| String::from_utf8(part).unwrap()).collect()
}

#[test]
fn a_page_opens_plain_or_packed() {
    let (desk, reply) = open("text/html", "", PAGE.as_bytes());
    assert_eq!(reply.unwrap(), ["rests", "drawn", "0", "A"]);
    assert_eq!(desk.canvas().pixel(50, 150), 0xFF00_00FF);
    let packed = [
        31, 139, 8, 0, 0, 0, 0, 0, 0, 3, 75, 76, 74, 6, 0, 194, 65, 36, 53, 3, 0, 0, 0,
    ];
    let (_, reply) = open("text/plain; charset=utf-8", "gzip", &packed);
    assert!(reply.is_some());
    assert_eq!(open("text/plain", "gzip", b"abc").1, None, "not packed");
    assert_eq!(open("text/plain", "zstd", b"abc").1, None);
    assert_eq!(open("application/zip", "", b"PK").1, None);
}

#[test]
fn styles_come_before_the_first_picture() {
    let page = "<link rel=stylesheet href=s.css><body>Hello";
    let (mut desk, reply) = open("text/html", "", page.as_bytes());
    let asked = ["fetch", "sheet", "https://a.example/s.css"];
    let reply = reply.unwrap();
    assert_eq!(reply[1], "kept");
    assert_eq!(reply[4..], asked);
    let sheet = b"body { background: #0f0 }";
    let text = "0\nsheet\n\nhttps://a.example/s.css";
    assert_eq!(order(&mut desk, "page give", text, sheet, 0), None);
    let reply = order(&mut desk, "page draw", "", b"", 0).unwrap();
    assert!(reply.has_drawn);
    assert_eq!(desk.canvas().pixel(50, 150), 0xFF00_FF00);
}

#[test]
fn loads_cookies_and_storage_pass_through() {
    let mut desk = Desk::new(1.0);
    let stored = b"\x01\0\0\0a\x01\0\0\0b";
    let page = b"<script>const all = [localStorage.a, sessionStorage.length, document.cookie];\
        document.cookie = 'c=d'; localStorage.a = 'e';\
        fetch('/x', { method: 'PUT', body: 'hi', headers: { 'X-One': '1' } })\
        .then((answer) => answer.text().then((text) =>\
        { document.title = [...all, answer.status, answer.headers.get('b'), text, document.cookie] }))</script>";
    let text = "100 200\nlight\n0\ntext/html\n\nhttps://a.example/\nk=v\n10 0";
    let data = [&stored[..], page].concat();
    let reply = words(order(&mut desk, "page open", text, &data, 0).unwrap());
    let place = reply.iter().position(|part| part == "ask").unwrap();
    let ask = [
        "ask",
        &reply[place + 1],
        "PUT",
        "https://a.example/x",
        "cors",
        "same-origin",
        "follow",
    ];
    assert_eq!(reply[place..place + 7], ask);
    assert!(
        reply[place + 7].contains("x-one: 1"),
        "{}",
        reply[place + 7]
    );
    assert_eq!(reply[place + 8], "hi");
    assert!(reply.join("\n").contains("cookie\nc=d"));
    let keep = "keep\nlocal\n\u{1}\0\0\0a\u{1}\0\0\0e";
    assert!(reply.join("\n").contains(keep));
    let text = format!(
        "0\n{}\n201\n\nhttps://a.example/x\nbasic\nno\nk=w\n\nb: c",
        reply[place + 1]
    );
    let reply = words(order(&mut desk, "page answer", &text, b"yes", 5).unwrap());
    assert_eq!(reply[3], "b,0,k=v,201,c,yes,k=w");
}

#[test]
fn only_pictures_of_the_site_itself_can_be_read() {
    let page = "<img id=p src=/p.svg><canvas id=c></canvas><script>p.onload = () => {\
        const x = c.getContext('2d'); x.drawImage(p, 0, 0);\
        try { document.title = x.getImageData(1, 1, 1, 1).data.join() }\
        catch (error) { document.title = error.name } }</script>";
    let picture = b"<svg xmlns='http://www.w3.org/2000/svg' width='9' height='9'>\
        <rect width='9' height='9' fill='#0f0'/></svg>";
    let closed = "SecurityError";
    for (owner, title) in [
        ("\nown", "0,255,0,255"),
        ("\nother", closed),
        ("\n", closed),
        ("", closed),
    ] {
        let (mut desk, _) = open("text/html", "", page.as_bytes());
        order(&mut desk, "page draw", "", b"", 0);
        let text = format!("0\npicture\n\nhttps://a.example/p.svg{owner}");
        order(&mut desk, "page give", &text, picture, 5);
        let reply = words(order(&mut desk, "page draw", "", b"", 9).unwrap());
        assert_eq!(reply[3], title, "{owner}");
    }
}

#[test]
fn strange_orders_never_stop_the_desk() {
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let mut dice = |most: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        usize::try_from(state % 1_000_003).unwrap() % most
    };
    let kinds = [
        "open",
        "join",
        "answer",
        "close",
        "frame",
        "size",
        "give",
        "drag",
        "lift",
        "tap",
        "glide",
        "tick",
        "travel",
        "write",
        "enter",
        "stop typing",
        "choose",
        "top",
        "draw",
        "",
        "other",
    ];
    let texts = [
        "",
        "\n",
        "NaN inf",
        "-1 1e30",
        "50 50",
        "10 10 10 -900",
        "1e38 -1e38 1e38 inf",
        "NaN NaN NaN NaN",
        "0",
        "2",
        "99999999999999999999999",
        "120 90",
        "0\npicture\n\nhttps://a.example/p",
        "0\nface\ngzip\nhttps://a.example/f",
        "0\nsheet\nbr\n",
        "https://a.example/\n../x#y",
        "100 200\ndark\nNaN\ntext/html\n\nhttps://a.example/\na=b\n3 1",
        "0\n1\n200\nOK\nhttps://a.example/\nbasic\nno\na=b\ngzip\nx: y",
        "100 200\nlight\n0\ntext/html\n\nhttps://a.example/\n\n9999999999999 9",
        "100 200\nlight\n1e38\nimage/png\n\nhttps://a.example/\n\n0 0",
        "1\n1\ntext/html\n\nhttps://b.example/\n\n0 0",
        "1\n2\n\nfailed\n\n\n0 0",
        "1\ntext\n\n0",
        "4096 1\nlight\n-5\n\n\n",
    ];
    let (mut desk, _) = open("text/html", "", PAGE.as_bytes());
    for turn in 0..4000_u64 {
        let kind = format!("page {}", kinds[dice(kinds.len())]);
        let text = texts[dice(texts.len())];
        let data = [PAGE.as_bytes(), b"", b"\xFF\x00"][dice(3)];
        order(&mut desk, &kind, text, data, turn * 7);
        if dice(40) == 0 {
            (desk, _) = open("text/html", "", PAGE.as_bytes());
        }
    }
}
