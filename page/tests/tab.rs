use choscormobile_page::page::Kind;
use choscormobile_page::tab::{Opening, Tab, Wish, read};
use choscormobile_ui::Canvas;

const RED: u32 = 0xFF_0000;
const BLUE: u32 = 0x00_00FF;
const WHITE: u32 = 0xFF_FFFF;
const PLAIN: &str = "<!DOCTYPE html><meta name=viewport content='width=device-width'>
<style>* { margin: 0 } .tall { height: 1000px } .red { background: red } .blue { background: blue }</style>";

struct Trial {
    tab: Tab,
    canvas: Canvas,
    now: u64,
}

impl Trial {
    fn new(text: &str) -> Self {
        Self::with(text, Opening::default())
    }

    fn with(text: &str, opening: Opening<'_>) -> Self {
        let text = format!("{PLAIN}{text}");
        let tab = Tab::open(Opening {
            address: "https://example.test/a/b?c=d",
            file: text.as_bytes(),
            size: (100, 200),
            ..opening
        });
        let mut trial = Self {
            tab,
            canvas: Canvas::new(100, 200),
            now: 1000,
        };
        trial.tab.draw(&mut trial.canvas);
        trial
    }

    fn color(&self, x: i32, y: i32) -> u32 {
        self.canvas.pixel(x, y) & 0xFF_FFFF
    }

    fn drag(&mut self, from: (f32, f32), to: (f32, f32)) {
        self.tab.press(from, self.now);
        for step in 1_u8..=10 {
            self.now += 16;
            let share = f32::from(step) / 10.0;
            let at = (
                from.0 + (to.0 - from.0) * share,
                from.1 + (to.1 - from.1) * share,
            );
            self.tab.drag(at, self.now);
            self.tab.draw(&mut self.canvas);
        }
        self.now += 500;
        self.tab.lift(self.now);
        self.tab.draw(&mut self.canvas);
    }

    fn tap(&mut self, at: (f32, f32)) -> Vec<Wish> {
        self.tab.press(at, self.now);
        self.now += 50;
        self.tab.lift(self.now);
        self.tab.draw(&mut self.canvas);
        self.tab.wishes()
    }
}

#[test]
fn a_page_scrolls_with_the_finger_and_looks_the_same_as_when_drawn_at_once() {
    let text = "<div style='height:150px' class=red></div><p>word word word word</p>
        <div class='tall' style='background:linear-gradient(red,blue)'></div><p>end</p>";
    let mut trial = Trial::new(text);
    assert_eq!(trial.color(50, 100), RED);
    trial.drag((50.0, 180.0), (50.0, 30.0));
    assert_ne!(trial.color(50, 100), RED);
    let mut again = Trial::new(text);
    again.drag((50.0, 180.0), (50.0, 30.0));
    let slid = again.canvas.pixels().to_vec();
    again.tab.give(Kind::Picture, "nothing", None);
    again.tab.draw(&mut again.canvas);
    assert_eq!(slid, again.canvas.pixels());
    trial.drag((50.0, 10.0), (50.0, 190.0));
    assert_eq!(trial.color(50, 100), RED);
}

#[test]
fn a_quick_finger_lets_the_page_glide_until_it_stops() {
    let mut trial = Trial::new("<div class=tall></div><div class='tall red'></div>");
    trial.tab.press((50.0, 190.0), 0);
    for (now, y) in [(16, 150.0), (32, 100.0), (48, 50.0)] {
        trial.tab.drag((50.0, y), now);
    }
    trial.tab.lift(50);
    assert!(trial.tab.is_gliding());
    let mut now = 50;
    while trial.tab.is_gliding() {
        now += 16;
        trial.tab.glide(now);
        assert!(now < 10_000);
    }
    trial.tab.draw(&mut trial.canvas);
    assert_eq!(trial.color(50, 190), RED);
}

#[test]
fn fixed_and_sticky_parts_stay_and_inner_boxes_scroll_first() {
    let mut trial = Trial::new(
        "<div style='position:fixed;top:0;left:0;width:20px;height:20px' class=red></div>
        <div style='height:50px'></div>
        <div style='height:300px'><div style='position:sticky;top:0;height:20px;margin-left:40px;width:20px' class=blue></div></div>
        <div class=tall></div>",
    );
    assert_eq!((trial.color(10, 10), trial.color(50, 60)), (RED, BLUE));
    trial.drag((50.0, 190.0), (50.0, 40.0));
    assert_eq!((trial.color(10, 10), trial.color(50, 10)), (RED, BLUE));
    trial.drag((50.0, 190.0), (50.0, 0.0));
    trial.drag((50.0, 190.0), (50.0, 0.0));
    assert_eq!((trial.color(10, 10), trial.color(50, 10)), (RED, WHITE));
    let mut inner = Trial::new(
        "<div style='height:100px;overflow:auto'><div style='height:100px' class=red></div><div class='blue' style='height:100px'></div></div><div class=tall></div>",
    );
    inner.drag((50.0, 90.0), (50.0, -10.0));
    assert_eq!((inner.color(50, 50), inner.color(50, 150)), (BLUE, WHITE));
    inner.drag((50.0, 90.0), (50.0, 40.0));
    assert_eq!((inner.color(50, 45), inner.color(50, 55)), (BLUE, WHITE));
}

#[test]
fn links_are_found_where_they_are_drawn() {
    let mut trial = Trial::new(
        "<a href='next?x=1#y' style='display:block;height:40px'>one</a>
        <div style='height:40px;position:relative'><a href=/under style='display:block;height:40px'></a><div style='position:absolute;inset:0' onclick=x></div></div>
        <div style='transform:translateX(50px) rotate(90deg);transform-origin:0 0;width:30px;height:20px'><a href='//other.test' style='display:block;height:20px'></a></div>
        <a href='#far' style='display:block;height:30px;margin-top:30px'></a><div class=tall></div><div id=far class='tall blue'></div>",
    );
    let open = |address: &str| vec![Wish::Open(address.into())];
    assert_eq!(
        trial.tap((10.0, 10.0)),
        open("https://example.test/a/next?x=1#y")
    );
    assert_eq!(trial.tap((50.0, 62.0)), []);
    assert_eq!(trial.tap((40.0, 95.0)), open("https://other.test/"));
    let inside = Wish::Rename {
        address: "https://example.test/a/b?c=d#far".into(),
        is_new: true,
    };
    assert_eq!(trial.tap((50.0, 145.0)), [inside]);
    assert_eq!(trial.color(50, 5), BLUE);
}

#[test]
fn forms_send_what_was_typed_and_chosen() {
    let text = |method: &str| {
        format!(
            "<style>input,select,button{{display:block;height:20px;width:80px;padding:0;border:0}}</style>
            <form action='/s' {method}><input name=q required><input type=checkbox name=on><input type=hidden name=h value='a&b'>
            <select name=s><option value=1>One<option>Two words</select><button name=go value=1>Go</button></form>"
        )
    };
    let mut trial = Trial::new(&text(""));
    let typing = Wish::Type {
        text: String::new(),
        is_secret: false,
        is_long: false,
        kind: "text".into(),
    };
    assert_eq!(trial.tap((40.0, 72.0)), std::slice::from_ref(&typing));
    trial.tab.write("xin chào");
    trial.tab.draw(&mut trial.canvas);
    assert_eq!(trial.tap((5.0, 30.0)), []);
    let chosen = trial.tap((40.0, 50.0));
    let offered = Wish::Choose {
        options: vec!["One".into(), "Two words".into()],
        chosen: 0,
    };
    assert_eq!(chosen, [Wish::StopTyping, offered]);
    trial.tab.choose(1);
    let sent = trial.tap((40.0, 72.0));
    let address = "https://example.test/s?q=xin+ch%C3%A0o&on=on&h=a%26b&s=Two+words&go=1";
    assert_eq!(sent, [Wish::Open(address.into())]);

    let mut trial = Trial::new(&text("method=post"));
    assert_eq!(trial.tap((40.0, 10.0)), [typing]);
    trial.tab.write("x");
    trial.tab.enter();
    let sent = Wish::Send {
        address: "https://example.test/s".into(),
        kind: "application/x-www-form-urlencoded".into(),
        body: b"q=x&h=a%26b&s=1&go=1".to_vec(),
    };
    assert_eq!(trial.tab.wishes(), [Wish::StopTyping, sent]);
}

#[test]
fn old_encodings_and_split_letters_are_read() {
    assert_eq!(read(b"caf\xE9 \x93x\x94", Some("ISO-8859-1")), "café “x”");
    assert_eq!(
        read(b"<meta charset=windows-1258>Vi\xEA\xF2t \xD0", None),
        "<meta charset=windows-1258>Việt Đ"
    );
    assert_eq!(
        read(
            "Tie\u{302}\u{301}ng Vie\u{323}\u{302}t U\u{31B}\u{301}".as_bytes(),
            None
        ),
        "Tiếng Việt Ứ"
    );
    assert_eq!(read(b"\xFF\xFEa\0", None), "a");
}

const BUTTON: &str =
    "<style>button,input,a{display:block;height:40px;width:100px;border:0;padding:0}</style>";

fn page(text: &str) -> Trial {
    Trial::new(&format!("{BUTTON}{text}"))
}

fn says(trial: &mut Trial, source: &str) -> String {
    trial.tab.run(source).unwrap_or_else(|| "stopped".into())
}

#[test]
fn scripts_hear_taps_and_change_the_page() {
    let mut trial = page(
        "<button id=b>Go</button><a id=l href=/next>Next</a><div id=d class=tall></div>
        <script>
        const log = [];
        for (const name of ['pointerdown', 'touchstart', 'mousedown', 'pointerup', 'touchend', 'mouseup', 'click'])
            b.addEventListener(name, (event) => log.push(event.type + event.isTrusted));
        b.onclick = () => { d.className = 'tall blue'; document.title = 'Tapped'; };
        l.addEventListener('click', (event) => { if (!d.ready) event.preventDefault(); d.ready = true; });
        </script>",
    );
    assert_eq!(trial.color(50, 150), WHITE);
    assert_eq!(trial.tap((50.0, 20.0)), []);
    assert_eq!(trial.color(50, 150), BLUE);
    assert_eq!(trial.tab.title(), "Tapped");
    assert_eq!(
        says(&mut trial, "log.join()"),
        "pointerdowntrue,touchstarttrue,pointeruptrue,touchendtrue,mousedowntrue,mouseuptrue,clicktrue"
    );
    assert_eq!(trial.tap((50.0, 60.0)), [], "the page said no");
    let next = Wish::Open("https://example.test/next".into());
    assert_eq!(trial.tap((50.0, 60.0)), [next]);
}

#[test]
fn a_page_that_follows_the_finger_does_not_scroll() {
    let mut trial = page(
        "<div id=d class='tall red'></div><div class='tall blue'></div><script>
        d.addEventListener('touchmove', (event) => { d.textContent = event.touches[0].clientY; event.preventDefault(); });
        </script>",
    );
    trial.drag((50.0, 150.0), (50.0, 20.0));
    assert_eq!(trial.tab.place_down(), 0.0);
    assert_eq!(says(&mut trial, "d.textContent"), "20");
    let mut trial = page(
        "<div class='tall red'></div><div class='tall blue'></div><script>
        let told = 0; addEventListener('scroll', () => told += 1);</script>",
    );
    trial.drag((50.0, 150.0), (50.0, 20.0));
    assert!(trial.tab.place_down() > 100.0);
    assert!(trial.tab.wakes_in().is_some(), "the page hears about it");
    trial.now += 100;
    trial.tab.set_time(trial.now);
    trial.tab.tick();
    assert_eq!(says(&mut trial, "told > 0 && scrollY > 100"), "true");
}

#[test]
fn timers_run_when_the_phone_wakes_the_page() {
    let mut trial = page(
        "<div id=d class=tall></div><script>
        setTimeout(() => requestAnimationFrame(() => d.className = 'tall red'), 500);</script>",
    );
    assert_eq!(trial.tab.wakes_in(), Some(500));
    assert_eq!(trial.color(50, 150), WHITE);
    while let Some(wait) = trial.tab.wakes_in() {
        trial.now += wait;
        trial.tab.set_time(trial.now);
        trial.tab.tick();
        trial.tab.draw(&mut trial.canvas);
    }
    assert_eq!(trial.color(50, 150), RED);
    assert!(
        (1500..1600).contains(&trial.now),
        "then the phone may sleep"
    );
}

#[test]
fn scripts_run_in_order_and_wait_for_styles() {
    let mut trial = page(
        "<script>let log = 'a'; const see = () => getComputedStyle(document.documentElement).color;</script>
        <link rel=stylesheet href=s.css><script>log += see() === 'rgb(1, 2, 3)' ? 'b' : '?'</script>
        <script src=late.js defer></script><script src=now.js></script><script>log += 'd'</script>
        <script type=module>import { e } from './e.js'; log += e;</script>
        <script>document.addEventListener('DOMContentLoaded', () => log += 'g'); onload = () => log += 'h';</script>",
    );
    let files = [
        (Kind::Sheet, "s.css", "html { color: rgb(1 2 3) }"),
        (Kind::Script, "late.js", "log += 'e'"),
        (Kind::Script, "now.js", "log += 'c'"),
        (Kind::Script, "e.js", "export const e = 'f';"),
    ];
    for _ in 0..6 {
        trial.tab.draw(&mut trial.canvas);
        for wish in trial.tab.wishes() {
            if let Wish::Fetch { kind, address } = wish {
                let known = files
                    .iter()
                    .find(|(wanted, name, _)| *wanted == kind && address.ends_with(name));
                let text = known.expect("a file that the page names").2;
                trial.tab.give(kind, &address, Some(text.as_bytes()));
            }
        }
    }
    assert_eq!(says(&mut trial, "log"), "abcdefgh");
}

#[test]
fn what_is_typed_reaches_scripts_and_scripts_change_it() {
    let mut trial = page(
        "<form action=/find><input id=q name=q></form><script>
        const log = [];
        q.oninput = (event) => { log.push(event.inputType); q.value = q.value.toUpperCase(); };
        q.onchange = () => log.push('change');
        q.form.onsubmit = (event) => { log.push('submit'); if (q.value === 'NO') event.preventDefault(); };</script>",
    );
    let typing = |text: &str| Wish::Type {
        text: text.into(),
        is_secret: false,
        is_long: false,
        kind: "text".into(),
    };
    assert_eq!(trial.tap((50.0, 20.0)), [typing("")]);
    trial.tab.write("no");
    assert_eq!(trial.tab.wishes(), [typing("NO")]);
    trial.tab.enter();
    assert_eq!(trial.tab.wishes(), [Wish::StopTyping]);
    assert_eq!(says(&mut trial, "log.join()"), "insertText,change,submit");
    trial.tap((50.0, 20.0));
    trial.tab.write("yes");
    trial.tab.wishes();
    trial.tab.enter();
    let open = Wish::Open("https://example.test/find?q=YES".into());
    assert_eq!(trial.tab.wishes(), [Wish::StopTyping, open]);
}

#[test]
fn a_page_can_keep_its_own_history() {
    let mut trial = page(
        "<script>const log = []; onpopstate = (event) => log.push(JSON.stringify(event.state) + location.pathname);
        history.replaceState(1, ''); history.pushState({ two: 2 }, '', '/two');</script>",
    );
    let first = "https://example.test/a/b?c=d";
    let wishes = trial.tab.wishes();
    let rename = |address: &str, is_new: bool| Wish::Rename {
        address: address.into(),
        is_new,
    };
    let second = "https://example.test/two";
    assert_eq!(wishes, [rename(first, false), rename(second, true)]);
    trial.tab.travel(-1, first, 0.0);
    trial.tab.tick();
    trial.tab.travel(1, second, 0.0);
    trial.tab.tick();
    assert_eq!(says(&mut trial, "log.join()"), "1/a/b,{\"two\":2}/two");
    let wrong = "try { history.pushState(0, '', 'https://bank.test/'); 'moved' } catch (error) { error.name }";
    assert_eq!(says(&mut trial, wrong), "SecurityError");
    trial.tab.run("history.back()");
    assert_eq!(trial.tab.wishes(), [Wish::Go(-1)]);
}

#[test]
fn text_from_others_runs_nothing_until_the_page_takes_it() {
    let mut trial = page("<div id=d></div><script>let ran = 0;</script>");
    let source = "
        const text = '<img src=x onerror=ran++><b onclick=ran++>x</b><script>ran++</scr' + 'ipt>';
        const other = new DOMParser().parseFromString(text, 'text/html');
        other.querySelector('b').click();
        other.querySelector('img').dispatchEvent(new Event('error'));
        const template = document.createElement('template');
        template.innerHTML = text;
        template.content.querySelector('b').click();
        d.innerHTML = '<script>ran++</scr' + 'ipt>';
        ran";
    assert_eq!(says(&mut trial, source), "0");
    assert_eq!(trial.tab.wishes(), [], "and loads nothing");
    assert_eq!(
        says(
            &mut trial,
            "d.innerHTML = text; d.querySelector('b').click(); ran"
        ),
        "1"
    );
}

#[test]
fn a_page_that_never_ends_is_stopped_and_stays_readable() {
    for source in [
        "while (true) {}",
        "const all = []; while (true) all.push(new Array(1000).fill(0))",
        "while (true) document.body.append(document.createElement('p'))",
        "(function again() { queueMicrotask(again) })()",
        "onscroll = null; for (;;) document.body.getBoundingClientRect(), document.body.append('x')",
    ] {
        let text = format!("{BUTTON}<a href=/next>Next</a><script>{source}</script><p>End");
        let limits = Opening {
            most_steps: 5_000_000,
            most_bytes: 4 << 20,
            ..Opening::default()
        };
        let mut trial = Trial::with(&text, limits);
        assert!(!trial.tab.logs().is_empty(), "{source}");
        assert_eq!(says(&mut trial, "1"), "stopped", "{source}");
        let next = Wish::Open("https://example.test/next".into());
        assert_eq!(trial.tap((50.0, 20.0)), [next], "{source}");
    }
}
