use choscormobile_page::tab::{Opening, Tab, Wish};
use choscormobile_ui::Canvas;

const SITE: &str = "https://example.test/";
const PLAIN: &str = "<!DOCTYPE html><meta name=viewport content='width=device-width'><style>\
    body{margin:0} iframe{display:block;border:0;width:100px;height:60px} .tall{height:900px}\
    input,a{display:block;width:100px;height:40px;border:0;padding:0}</style>";

struct Trial {
    tab: Tab,
    canvas: Canvas,
    now: u64,
    documents: u32,
    asked: Vec<String>,
}

impl Trial {
    fn new(text: &str) -> Self {
        let file = format!("{PLAIN}{text}");
        let tab = Tab::open(Opening {
            address: SITE,
            file: file.as_bytes(),
            size: (100, 200),
            ..Opening::default()
        });
        Self {
            tab,
            canvas: Canvas::new(100, 200),
            now: 0,
            documents: 0,
            asked: Vec::new(),
        }
    }

    fn settle(&mut self, pages: &[(&str, &str)]) -> Vec<Wish> {
        let mut left = Vec::new();
        for _ in 0..40 {
            self.now += 20;
            self.tab.set_time(self.now);
            self.tab.tick();
            self.tab.draw(&mut self.canvas);
            for wish in self.tab.wishes() {
                let Wish::Load { frame, address, .. } = &wish else {
                    left.push(wish);
                    continue;
                };
                self.asked.push(address.clone());
                let Some((_, text)) = pages.iter().find(|(known, _)| known == address) else {
                    self.tab.fail_frame(*frame);
                    continue;
                };
                self.documents += 1;
                let file = format!("{PLAIN}{text}");
                let opening = Opening {
                    address,
                    file: file.as_bytes(),
                    now: self.now,
                    ..Opening::default()
                };
                assert!(self.tab.open_frame(*frame, self.documents, opening));
            }
        }
        left
    }

    fn says(&mut self, source: &str) -> String {
        self.tab.run(source).unwrap_or_else(|| "stopped".into())
    }

    fn color(&self, x: i32, y: i32) -> u32 {
        self.canvas.pixel(x, y) & 0xFF_FFFF
    }

    fn drag(&mut self, from: f32, to: f32) {
        self.tab.press((50.0, from), self.now);
        for step in 1_u8..=10 {
            self.now += 16;
            let at = from + (to - from) * f32::from(step) / 10.0;
            self.tab.drag((50.0, at), self.now);
        }
        self.now += 500;
        self.tab.lift(self.now);
        self.tab.draw(&mut self.canvas);
    }

    fn tap(&mut self, at: f32) -> Vec<Wish> {
        self.tab.press((50.0, at), self.now);
        self.now += 50;
        self.tab.lift(self.now);
        self.settle(&[])
    }
}

const HEARS: &str = "<script>const heard = []; onmessage = (event) => {\
    heard.push(`${event.origin} ${JSON.stringify(event.data)}`); window.last = event; };</script>";

#[test]
fn a_page_and_its_frames_exchange_messages() {
    let mut trial = Trial::new(&format!(
        "{HEARS}<iframe id=a name=first src=https://other.test/in></iframe>"
    ));
    let inside = "<script>onmessage = (event) => { const [port] = event.ports;\
        port.onmessage = (again) => port.postMessage(again.data * 2);\
        event.source.postMessage([event.data.map.get('k'), event.data.list[1], event.data.me === event.data], event.origin) };\
        parent.postMessage('lost', 'https://third.test');\
        parent.postMessage(parent !== window && top === parent && location.href, '*');</script>";
    let pages = [("https://other.test/in", inside)];
    trial.settle(&pages);
    assert_eq!(
        trial.says("heard.splice(0).join()"),
        "https://other.test \"https://other.test/in\""
    );
    let same = "last.source === a.contentWindow && frames[0] === first && length";
    assert_eq!(trial.says(same), "1");
    trial.says(
        "const channel = new MessageChannel(); channel.port1.onmessage = (event) => heard.push(event.data);\
        const data = { map: new Map([['k', 7]]), list: new Uint8Array([3, 4]) }; data.me = data;\
        a.contentWindow.postMessage(data, '*', [channel.port2]); channel.port1.postMessage(21)",
    );
    trial.settle(&pages);
    assert_eq!(
        trial.says("heard.sort().join()"),
        "42,https://other.test [7,4,true]"
    );
    for (source, wanted) in [
        ("String(a.contentDocument)", "null"),
        (
            "try { a.contentWindow.document } catch (error) { error.name }",
            "SecurityError",
        ),
        (
            "try { a.contentWindow.location.href } catch (error) { error.name }",
            "SecurityError",
        ),
        (
            "try { a.contentWindow.postMessage(() => 1, '*') } catch (error) { error.name }",
            "DataCloneError",
        ),
    ] {
        assert_eq!(trial.says(source), wanted, "{source}");
    }
}

#[test]
fn a_sandbox_takes_rights_away() {
    let asks = "<script>parent.postMessage([origin, document.baseURI], '*')</script>";
    let mut trial = Trial::new(&format!(
        "{HEARS}<iframe srcdoc=\"{asks}\"></iframe>\
        <iframe sandbox srcdoc=\"{asks}\"></iframe>\
        <iframe sandbox=allow-scripts srcdoc=\"{asks}<iframe srcdoc='{}'></iframe>\"></iframe>\
        <iframe src=\"data:text/html,{asks}\"></iframe>",
        asks.replace("parent.", "top.").replace("'*'", "`*`")
    ));
    trial.settle(&[]);
    assert_eq!(
        trial.says("heard.sort().join('\\n')"),
        [
            "https://example.test [\"https://example.test\",\"https://example.test/\"]",
            "null [\"null\",\"https://example.test/\"]",
            "null [\"null\",\"https://example.test/\"]",
            "null [\"null\",\"https://example.test/\"]",
        ]
        .join("\n")
    );
}

#[test]
fn a_finger_scrolls_the_frame_that_can_and_then_the_page() {
    let mut trial = Trial::new(
        "<iframe srcdoc=\"<body style='background:#00f'><div style='height:900px'></div>\"></iframe>\
        <iframe srcdoc=\"<body style='background:#0f0'>\"></iframe><div class=tall></div>",
    );
    trial.settle(&[]);
    assert_eq!(
        (trial.color(50, 30), trial.color(50, 90)),
        (0x00_00FF, 0x00_FF00)
    );
    trial.drag(50.0, 10.0);
    assert_eq!(
        trial.tab.place_down().to_bits(),
        0,
        "the first frame scrolls"
    );
    trial.drag(110.0, 70.0);
    assert!(
        trial.tab.place_down() > 30.0,
        "the second has nothing to scroll"
    );
}

#[test]
fn a_frame_takes_taps_and_typing_but_moves_the_page_only_when_tapped() {
    let inside = "<input id=q oninput='parent.postMessage(q.value, `*`)'>\
        <a href=https://far.test/ target=_top>Go</a>\
        <script>open('https://ad.test/'); top.location = 'https://ad.test/';\
        parent.location.href = 'https://ad.test/'</script>";
    let mut trial = Trial::new(&format!(
        "{HEARS}<iframe style=height:90px src=https://other.test/in></iframe>"
    ));
    let pages = [("https://other.test/in", inside)];
    assert_eq!(trial.settle(&pages), [], "nothing moves by itself");
    let wishes = trial.tap(20.0);
    assert!(matches!(&wishes[..], [Wish::Type { text, .. }] if text.is_empty()));
    trial.tab.write("xin");
    trial.settle(&[]);
    assert_eq!(trial.says("heard.join()"), "https://other.test \"xin\"");
    let leave = Wish::Leave(Box::new(Wish::Open("https://far.test/".into())));
    assert!(trial.tap(60.0).contains(&leave));
}

#[test]
fn frames_inside_frames_and_endless_messages_have_an_end() {
    let itself = "<iframe src=https://example.test/again></iframe>\
        <script>onmessage = (event) => event.source.postMessage(event.data + 1, '*');\
        parent.postMessage(1, '*')</script>";
    let mut trial = Trial::new(itself);
    trial.settle(&[("https://example.test/again", itself)]);
    assert_eq!(trial.asked.len(), 3);
    assert_eq!(trial.says("1 + 1"), "2");
    let many = "<iframe src=https://other.test/></iframe>".repeat(50);
    let mut trial = Trial::new(&many);
    trial.settle(&[]);
    assert_eq!(trial.asked.len(), 8);
}
