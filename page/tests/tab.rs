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

#[test]
fn changed_scripts_and_styles_are_refused() {
    let right = "sha384-ywB1P0WjXou1oD1pmsZQBycsMqsO3tFjGotgWkP/W+2AhgcroefMI1i67KE0yCWn";
    let text = format!(
        "<script>const log = []</script>\
        <script src=/one.js integrity='{right}' onerror='log.push(1)'></script>\
        <script src=/two.js integrity='{right}' onerror='log.push(2)'></script>\
        <link rel=stylesheet href=/s.css integrity='{right}' onerror='log.push(3)'><div class=tall></div>"
    );
    let mut trial = page(&text);
    let give = |trial: &mut Trial, kind: Kind, name: &str, data: &[u8]| {
        let address = format!("https://example.test/{name}");
        trial.tab.give(kind, &address, Some(data));
    };
    give(&mut trial, Kind::Script, "one.js", b"abc");
    give(&mut trial, Kind::Script, "two.js", b"log.push('bad')");
    give(
        &mut trial,
        Kind::Sheet,
        "s.css",
        b".tall { background: red }",
    );
    trial.tab.tick();
    trial.tab.draw(&mut trial.canvas);
    assert_eq!(says(&mut trial, "log.sort().join()"), "2,3");
    assert_eq!(trial.color(50, 50), WHITE);
}

#[test]
fn scripts_make_addresses_files_and_copies() {
    let mut trial = page("<script>let all</script>");
    let steps = [
        (
            "const u = new URL('../x y?a=1&b=%C3%A9#z', location); u.searchParams.append('c', 'ă&'); u.href",
            "https://example.test/x%20y?a=1&b=%C3%A9&c=%C4%83%26#z",
        ),
        (
            "new URL('http://user:pa@Bücher.Example:80/').href",
            "http://user:pa@xn--bcher-kva.example/",
        ),
        (
            "new URL('https://tênmiền.vn').host",
            "xn--tnmin-hsa0954c.vn",
        ),
        (
            "[URL.canParse('https://a b/'), URL.canParse('//x')].join()",
            "false,false",
        ),
        ("new URL('http://0x7f.1/').host", "127.0.0.1"),
        ("new URL('http://[1:0::0:2]/').host", "[1::2]"),
        (
            "const copy = structuredClone({ a: [1, new Date(5)], m: new Map([[1, 2]]) }); copy.a[1].getTime() + copy.m.get(1)",
            "7",
        ),
        (
            "new TextDecoder().decode(new TextEncoder().encode('Chợ'))",
            "Chợ",
        ),
        ("new Headers({ 'X-A': '1' }).get('x-a')", "1"),
        (
            "const b = crypto.randomUUID(); [b.length, b[14], crypto.randomUUID() === b].join()",
            "36,4,false",
        ),
        (
            "let heard = ''; (async () => { const part = new Blob(['ab', 'cd']).slice(1, 3);\
            heard += await part.text();\
            const reader = new Response('xy').body.getReader(); heard += (await reader.read()).value.length;\
            const hash = await crypto.subtle.digest('SHA-256', new Uint8Array()); heard += new Uint8Array(hash)[0];\
            const place = URL.createObjectURL(new Blob(['in'])); heard += await (await fetch(place)).text();\
            heard += await (await fetch('data:,out')).text() })(); ''",
            "",
        ),
    ];
    for (source, wanted) in steps {
        assert_eq!(says(&mut trial, source), wanted, "{source}");
    }
    for _ in 0..3 {
        trial.now += 50;
        trial.tab.set_time(trial.now);
        trial.tab.tick();
    }
    assert_eq!(says(&mut trial, "heard"), "bc2227inout");
}

#[test]
fn scripts_find_parts_by_their_path() {
    let mut trial = page(
        "<ul id=list title=Chợ><li>1<li class=on>2<li>3</ul><p hx-on:click=go>Giá <b>25</b> đ</p>
        <script>const find = (path, kind = 0, from = document) => document.evaluate(path, from, null, kind, null);
        const all = (path, from) => { const found = find(path, 7, from);
            return Array.from({ length: found.snapshotLength }, (_, at) => found.snapshotItem(at).textContent).join() };
        const fails = (run) => { try { run() } catch (error) { return error.name } };</script>",
    );
    let steps = [
        ("all('//li')", "1,2,3"),
        ("all('//LI[@class=\"on\"]/preceding-sibling::*')", "1"),
        ("all('li[last()] | li[1]', list)", "1,3"),
        ("all('.//@*[starts-with(name(), \"hx-on:\")]')", "go"),
        ("find('//li[2]', 9).singleNodeValue.className", "on"),
        ("find('count(//li) * 2 - 1').numberValue", "5"),
        ("find('normalize-space(//p)').stringValue", "Giá 25 đ"),
        ("find('sum(//li) = 6 and not(//i)').booleanValue", "true"),
        ("find('string(-0 div 1)').stringValue", "0"),
        ("find('substring(\"12345\", 1.5, 2.6)').stringValue", "234"),
        ("fails(() => find('//li['))", "SyntaxError"),
        ("fails(() => find('//x:li'))", "NamespaceError"),
        ("fails(() => find('1', 7))", "TypeError"),
        (
            "const walk = find('//li', 4); walk.iterateNext(); list.append('x'); fails(() => walk.iterateNext())",
            "InvalidStateError",
        ),
        ("fails(() => find('('.repeat(1e5)))", "SyntaxError"),
        ("fails(() => find('1' + '+1'.repeat(1e5)))", "SyntaxError"),
        ("fails(() => find('-'.repeat(1e5) + '1'))", "SyntaxError"),
    ];
    for (source, wanted) in steps {
        assert_eq!(says(&mut trial, source), wanted, "{source}");
    }
    let slow = "//li[count(//li[count(//li) > 1]) > 1]";
    says(
        &mut trial,
        "for (let i = 0; i < 3000; i++) list.append(document.createElement('li'))",
    );
    let stopped = trial.tab.run(&format!("find('{slow}')"));
    assert_eq!(stopped, None, "a search counts as work of the script");
}

#[test]
fn scripts_are_told_when_parts_come_into_view_or_change_size() {
    let mut trial = page(
        "<div class=tall></div><div id=low style='height:50px'></div><script>const log = [];
        new IntersectionObserver((all) => log.push(all[0].isIntersecting)).observe(low);
        new ResizeObserver((all) => log.push(all[0].contentRect.height)).observe(low);</script>",
    );
    assert_eq!(says(&mut trial, "log.sort().join()"), "50,false");
    says(
        &mut trial,
        "log.length = 0; scrollTo(0, 900); low.style.height = '60px'",
    );
    trial.tab.draw(&mut trial.canvas);
    assert_eq!(says(&mut trial, "log.sort().join()"), "60,true");
}

#[test]
fn a_shadow_tree_keeps_its_styles_and_parts_to_itself() {
    let mut trial = page(
        "<style>p{color:rgb(1,1,1)} b{color:rgb(2,2,2)} #host::part(top){color:rgb(3,3,3)}</style>
        <div id=host><b>given</b><i slot=end>last</i></div><p id=outer>out</p>
        <div id=ready><template shadowrootmode=open><em>written</em></template></div>
        <div id=shut></div><script>
        const root = host.attachShadow({ mode: 'open' });
        root.innerHTML = `<style>:host{display:block;color:rgb(9,9,9)} button{display:block;width:100px;height:40px} p{color:rgb(4,4,4)}
            ::slotted(b){color:rgb(5,5,5)} ::slotted(i){color:rgb(6,6,6)}</style>
            <button id=inner part=top>Tap</button><p>in</p><slot></slot><slot name=end>none</slot>`;
        const hidden = shut.attachShadow({ mode: 'closed' });
        hidden.innerHTML = '<p>closed</p>';
        const color = (part) => getComputedStyle(part).color.match(/\\d+/)[0];
        const log = [];
        root.addEventListener('click', (event) => log.push('in ' + event.target.id));
        document.addEventListener('click', (event) =>
            log.push('out ' + event.target.id + ' ' + event.composedPath()[0].id));
        root.addEventListener('slotchange', (event) => log.push('slot ' + event.target.name));
        const fails = (run) => { try { run() } catch (error) { return error.name } };</script>",
    );
    let steps = [
        ("color(outer) + color(root.querySelector('p'))", "14"),
        ("color(root.querySelector('button'))", "3"),
        ("color(host)", "9"),
        ("color(host.querySelector('b'))", "2"),
        ("color(host.querySelector('i'))", "6"),
        ("document.querySelectorAll('p').length", "1"),
        (
            "ready.shadowRoot.textContent + ready.childNodes.length",
            "written0",
        ),
        ("String(shut.shadowRoot)", "null"),
        ("host.querySelector('i').assignedSlot.name", "end"),
        ("root.querySelector('p').getRootNode() === root", "true"),
        (
            "fails(() => host.attachShadow({ mode: 'open' }))",
            "NotSupportedError",
        ),
        (
            "fails(() => document.createElement('a').attachShadow({ mode: 'open' }))",
            "NotSupportedError",
        ),
        ("log.length = 0", "0"),
    ];
    for (source, wanted) in steps {
        assert_eq!(says(&mut trial, source), wanted, "{source}");
    }
    trial.tap((50.0, 20.0));
    assert_eq!(
        says(&mut trial, "log.splice(0).join()"),
        "in inner,out host inner"
    );
    says(&mut trial, "host.querySelector('i').slot = ''");
    assert_eq!(says(&mut trial, "log.sort().join()"), "slot ,slot end");
    says(
        &mut trial,
        "shut.addEventListener('click', (event) => log.push(event.composedPath()[0].id));
        log.length = 0; hidden.querySelector('p').dispatchEvent(new Event('click', { bubbles: true, composed: true }))",
    );
    assert_eq!(says(&mut trial, "log[0]"), "shut");
}

#[test]
fn pages_make_their_own_elements() {
    let mut trial = page(
        "<my-part id=early size=1></my-part><script>
        const log = [];
        class Part extends HTMLElement {
            static observedAttributes = ['size'];
            constructor() { super(); log.push('made'); }
            connectedCallback() { log.push('in'); }
            disconnectedCallback() { log.push('out'); }
            attributeChangedCallback(name, old, now) { log.push(`${name} ${old} ${now}`); }
        }
        const said = () => log.splice(0).join();
        const fails = (run) => { try { run() } catch (error) { return error.name } };</script>",
    );
    let steps = [
        ("early.matches(':defined')", "false"),
        (
            "customElements.define('my-part', Part); said()",
            "made,size null 1,in",
        ),
        ("early instanceof Part && early.matches(':defined')", "true"),
        ("early.setAttribute('size', 2); said()", "size 1 2"),
        ("early.setAttribute('color', 2); said()", ""),
        (
            "const late = document.createElement('my-part'); said()",
            "made",
        ),
        (
            "document.body.append(late); late.remove(); said()",
            "in,out",
        ),
        (
            "document.body.insertAdjacentHTML('beforeend', '<my-part size=3>'); said()",
            "made,size null 3,in",
        ),
        ("new Part().localName", "my-part"),
        (
            "fails(() => customElements.define('my-part', class extends HTMLElement {}))",
            "NotSupportedError",
        ),
        (
            "fails(() => customElements.define('part', class extends HTMLElement {}))",
            "SyntaxError",
        ),
        (
            "fails(() => new (class extends HTMLElement {}))",
            "TypeError",
        ),
    ];
    for (source, wanted) in steps {
        assert_eq!(says(&mut trial, source), wanted, "{source}");
    }
    says(
        &mut trial,
        "customElements.define('my-nest', class extends HTMLElement {
            connectedCallback() { this.append(document.createElement('my-nest')); } });
        document.body.append(document.createElement('my-nest'))",
    );
    trial.tab.draw(&mut trial.canvas);
    assert_eq!(
        says(&mut trial, "early.localName"),
        "my-part",
        "nesting ends"
    );
}

#[test]
fn modules_are_looked_up_from_where_the_script_was_written() {
    let mut trial = page(
        "<base href=one/><script type=module>
        document.querySelector('base').href = '/two/';
        eval(\"import('./a.js')\");
        Function(\"import('./b.js')\")();
        document.querySelector('base').remove();
        d.onclick();</script><div id=d onclick=\"import('./c.js')\"></div>",
    );
    let asked: Vec<String> = trial
        .tab
        .wishes()
        .into_iter()
        .filter_map(|wish| match wish {
            Wish::Fetch { address, .. } => Some(address.to_string()),
            _ => None,
        })
        .collect();
    let folder = "https://example.test/a/";
    let wanted = ["one/a.js", "one/b.js", "c.js"].map(|name| format!("{folder}{name}"));
    assert_eq!(asked, wanted);
}

const GREEN: &[u8] = b"<svg xmlns='http://www.w3.org/2000/svg' width='9' height='9'>\
    <rect width='9' height='9' fill='#0f0'/></svg>";

const DRAWS: &str = "<canvas id=c width=100 height=60></canvas>\
    <script>const x = c.getContext('2d');\
    const at = (left, top) => x.getImageData(left, top, 1, 1).data.join();</script>";

#[test]
fn a_canvas_shows_what_scripts_draw() {
    let mut trial = page(&format!(
        "<style>canvas {{ display: block }}</style>{DRAWS}"
    ));
    let steps = [
        (
            "x.fillStyle = '#f00'; x.fillRect(0, 0, 50, 60); at(10, 10)",
            "255,0,0,255",
        ),
        (
            "x.fillStyle = 'rgb(0 255 0 / 50%)'; x.fillRect(0, 0, 10, 10); at(5, 5)",
            "127,128,0,255",
        ),
        (
            "x.save(); x.translate(60, 10); x.scale(2, 2); x.beginPath(); x.rect(0, 0, 5, 5);\
            x.clip(); x.fillStyle = '#00f'; x.fillRect(-50, -50, 99, 99); x.restore();\
            [at(65, 15), at(75, 15)].join(' ')",
            "0,0,255,255 0,0,0,0",
        ),
        (
            "x.globalCompositeOperation = 'destination-out'; x.fillRect(0, 50, 9, 9);\
            x.globalCompositeOperation = 'source-over'; at(5, 55)",
            "255,0,0,127",
        ),
        (
            "const g = x.createLinearGradient(0, 0, 100, 0); g.addColorStop(0, '#000');\
            g.addColorStop(1, '#fff'); x.fillStyle = g; x.fillRect(0, 30, 100, 10); at(50, 35)",
            "129,129,129,255",
        ),
        (
            "const dot = new OffscreenCanvas(2, 1); const d = dot.getContext('2d');\
            d.fillStyle = '#0ff'; d.fillRect(0, 0, 1, 1); x.clearRect(0, 40, 100, 20);\
            x.fillStyle = x.createPattern(dot, 'repeat'); x.fillRect(0, 40, 100, 20);\
            [at(40, 45), at(41, 45)].join(' ')",
            "0,255,255,255 0,0,0,0",
        ),
        (
            "x.clearRect(0, 0, 100, 60); x.fillStyle = '#f00'; x.shadowColor = '#0f0';\
            x.shadowOffsetX = 20; x.fillRect(0, 0, 10, 10); x.shadowOffsetX = 0;\
            [at(5, 5), at(25, 5), at(15, 5)].join(' ')",
            "255,0,0,255 0,255,0,255 0,0,0,0",
        ),
        (
            "x.font = 'bold 20px Arial, sans-serif'; [x.font, x.measureText('mm').width > 20].join()",
            "bold 20px Arial, sans-serif,true",
        ),
        ("c.toDataURL().slice(0, 22)", "data:image/png;base64,"),
        ("c.width = 100; at(5, 5)", "0,0,0,0"),
        (
            "x.fillStyle = '#f0f'; x.fillRect(0, 0, 100, 60); c.getContext('webgl')",
            "null",
        ),
    ];
    for (source, wanted) in steps {
        assert_eq!(says(&mut trial, source), wanted, "{source}");
    }
    trial.tab.draw(&mut trial.canvas);
    assert_eq!(trial.color(50, 30), 0xFF_00FF);
}

#[test]
fn a_canvas_with_a_picture_from_another_site_can_not_be_read() {
    let (own, other) = ("https://example.test/own.png", "https://other.test/p.png");
    let text = format!("<img id=own src={own}><img id=other src={other}>{DRAWS}");
    let tries = "const tries = { at: () => at(5, 5), text: () => c.toDataURL().slice(0, 5),\
        file: () => c.toBlob(() => {}) };\
        const all = () => Object.values(tries).map((work) => {\
        try { return String(work()) } catch (error) { return error.name } }).join(' ');\
        const over = (way) => { c.width = 100; x.fillStyle = '#00f'; x.fillRect(0, 0, 9, 9);\
        way(); return all() }; ''";
    let closed = "SecurityError SecurityError SecurityError";
    let mut trial = page(&text);
    trial.tab.trust(own);
    for address in [own, other] {
        trial.tab.give(Kind::Picture, address, Some(GREEN));
    }
    trial.tab.draw(&mut trial.canvas);
    says(&mut trial, tries);
    let ways = [
        (
            "x.drawImage(own, 0, 0, 9, 9)",
            "0,255,0,255 data: undefined",
        ),
        ("x.drawImage(other, 0, 0, 9, 9)", closed),
        ("x.drawImage(other, 0, 0, 1, 1)", closed),
        (
            "x.fillStyle = x.createPattern(other, 'repeat'); x.fillRect(0, 0, 9, 9)",
            closed,
        ),
        (
            "const two = new OffscreenCanvas(9, 9); two.getContext('2d').drawImage(other, 0, 0);\
            x.drawImage(two, 0, 0)",
            closed,
        ),
    ];
    for (way, wanted) in ways {
        let source = format!("over(() => {{ {way} }})");
        assert_eq!(says(&mut trial, &source), wanted, "{way}");
    }
    says(
        &mut trial,
        "let heard = ''; c.width = 100; createImageBitmap(other).then((copy) =>\
        { x.drawImage(copy, 0, 0); heard = all() }); ''",
    );
    trial.now += 50;
    trial.tab.set_time(trial.now);
    trial.tab.tick();
    assert_eq!(says(&mut trial, "heard"), closed);
    assert_eq!(
        says(&mut trial, "over(() => x.drawImage(own, 0, 0, 9, 9))"),
        ways[0].1
    );
}

#[test]
fn the_page_has_loaded_only_when_its_last_picture_is_there() {
    let source = "https://example.test/late.png";
    let mut trial = page(&format!(
        "<script>let heard = ''; onload = () => heard = late.naturalWidth</script>\
        <script src=slow.js></script><img id=late src={source}>"
    ));
    let slow = "https://example.test/a/slow.js";
    trial.tab.give(Kind::Script, slow, Some(b"heard = 'slow'"));
    trial.tab.draw(&mut trial.canvas);
    assert_eq!(says(&mut trial, "heard"), "slow");
    trial.tab.give(Kind::Picture, source, Some(GREEN));
    assert_eq!(says(&mut trial, "heard"), "9");
}

const SHEET: &str = "<style id=own media=screen>@import url(a.css) layer(base) screen;\
    @layer one, two; @media (min-width: 10px) { .box { color: red } .box { width: 5px; } }\
    @keyframes go { from { left: 0 } 50% { left: 5px } to { left: 9px } }\
    @container side (min-width: 9px) { p { color: red } }\
    .box { height: 20px; & i { color: blue } }</style><div class=box id=box></div><script></script>";

#[test]
fn rules_inside_rules_can_be_read_and_changed() {
    let mut trial = Trial::new(SHEET);
    let mut is = |source: &str, wanted: &str| assert_eq!(says(&mut trial, source), wanted);
    is(
        "var rules = own.sheet.cssRules; Array.from(rules, (rule) => rule.constructor.name + rule.type).join()",
        "CSSImportRule3,CSSLayerStatementRule0,CSSMediaRule4,CSSKeyframesRule7,CSSContainerRule0,CSSStyleRule1",
    );
    is(
        "[rules[0].href, rules[0].layerName, rules[0].media.mediaText, rules[1].nameList].join()",
        "a.css,base,screen,one,two",
    );
    is(
        "var media = rules[2]; [media.conditionText, media.cssRules.length, media.cssRules[0].selectorText,\
            media.cssRules[0].parentRule === media, media instanceof CSSGroupingRule].join()",
        "(min-width: 10px),2,.box,true,true",
    );
    is("getComputedStyle(box).width", "5px");
    is(
        "media.cssRules[1].style.width = '30px'; getComputedStyle(box).width",
        "30px",
    );
    is(
        "media.insertRule('.box { width: 40px }', 2); getComputedStyle(box).width + media.cssRules.length",
        "40px3",
    );
    is("media.deleteRule(2); getComputedStyle(box).width", "30px");
    is(
        "media.media.mediaText = '(min-width: 9999px)'; getComputedStyle(box).color + own.sheet.media[0]",
        "rgb(0, 0, 0)undefined",
    );
    is(
        "Array.from(rules[3].cssRules, (rule) => rule.keyText + rule.style.left).join()",
        "0%0px,50%5px,100%9px",
    );
    is(
        "rules[3].deleteRule('50%'); [rules[3].name, rules[3].cssRules.length, rules[3].findRule('to').style.left].join()",
        "go,2,9px",
    );
    is(
        "[rules[4].containerName, rules[4].containerQuery].join()",
        "side,(min-width: 9px)",
    );
    is(
        "var style = own.sheet.cssRules[5]; style.style.height = '25px'; \
            [getComputedStyle(box).height, style.cssRules.length, style.cssRules[0].selectorText].join()",
        "25px,1,& i",
    );
    is(
        "try { media.insertRule('.a {} .b {}') } catch (error) { error.name }",
        "SyntaxError",
    );
}

#[test]
fn pages_time_their_own_work() {
    let mut trial = Trial::new("<p>x</p><script></script>");
    let source = "var seen = []; new PerformanceObserver((list, own) => {\
            seen.push(list.getEntriesByType('measure').map((entry) => entry.name + entry.duration)) })\
            .observe({ entryTypes: ['measure', 'paint'] });\
        performance.mark('a', { startTime: 10, detail: { n: 1 } }); performance.mark('b', { startTime: 25 });\
        var whole = performance.measure('whole', 'a', 'b');\
        performance.measure('part', { start: 'a', duration: 5 });\
        [whole.startTime, whole.duration, performance.getEntriesByName('a')[0].detail.n,\
            performance.getEntriesByType('mark').length, JSON.stringify(whole)].join()";
    assert_eq!(
        says(&mut trial, source),
        "10,15,1,2,{\"name\":\"whole\",\"entryType\":\"measure\",\"startTime\":10,\"duration\":15,\"detail\":null}"
    );
    assert_eq!(says(&mut trial, "seen.length"), "0");
    trial.now += 20;
    trial.tab.set_time(trial.now);
    trial.tab.tick();
    assert_eq!(says(&mut trial, "seen.join()"), "whole15,part5");
    let source = "performance.clearMarks('a'); try { performance.measure('x', 'a') } catch (error) {\
        error.name + performance.getEntries().length }";
    assert_eq!(says(&mut trial, source), "SyntaxError3");
}

#[test]
fn planned_tasks_run_later_and_can_be_stopped() {
    let mut trial = Trial::new("<p>x</p><script></script>");
    let source = "var log = []; var stop = new AbortController();\
        scheduler.postTask(() => { log.push('one'); return 5 }).then((value) => log.push(value));\
        scheduler.postTask(() => log.push('never'), { signal: stop.signal }).catch((error) => log.push(error.name));\
        scheduler.postTask(() => { throw 'bad' }).catch((error) => log.push(error));\
        stop.abort(); (async () => { await scheduler.yield(); log.push('end') })();\
        requestIdleCallback((time) => log.push(time instanceof IdleDeadline && time.timeRemaining() > 0)); log.length";
    assert_eq!(says(&mut trial, source), "0");
    for _ in 0..3 {
        trial.now += 20;
        trial.tab.set_time(trial.now);
        trial.tab.tick();
    }
    assert_eq!(
        says(&mut trial, "log.join()"),
        "one,5,AbortError,bad,end,true"
    );
}

#[test]
fn a_page_decides_how_a_finger_scrolls() {
    let scrolled = |style: &str| {
        let text = format!("<div class=tall style='{style}'></div><script></script>");
        let mut trial = Trial::new(&text);
        trial.drag((50.0, 180.0), (50.0, 30.0));
        says(&mut trial, "scrollY > 50")
    };
    for style in ["", "touch-action:pan-y", "touch-action:manipulation"] {
        assert_eq!(scrolled(style), "true", "{style}");
    }
    for style in ["touch-action:none", "touch-action:pan-x pinch-zoom"] {
        assert_eq!(scrolled(style), "false", "{style}");
    }
}

#[test]
fn ranges_matrices_and_switches_answer_like_other_browsers() {
    let mut trial = Trial::new(
        "<p id=one>abcd</p><p id=two spellcheck=false style='cursor:url(x.png) 2 2, grab'>efgh</p><script></script>",
    );
    let mut is = |source: &str, wanted: &str| assert_eq!(says(&mut trial, source), wanted);
    is(
        "var range = new Range(); range.setStart(one.firstChild, 1); range.setEnd(one.firstChild, 3);\
            var other = new Range(); other.selectNodeContents(one);\
            [0, 1, 2, 3].map((how) => range.compareBoundaryPoints(how, other)).join()",
        "1,1,-1,-1",
    );
    is(
        "[range.comparePoint(one.firstChild, 0), range.comparePoint(one.firstChild, 2), range.comparePoint(two, 0),\
            range.isPointInRange(one.firstChild, 3), range.intersectsNode(one), range.intersectsNode(two)].join()",
        "-1,0,1,true,true,false",
    );
    is(
        "var matrix = new DOMMatrix(); matrix.translateSelf(3, 4).scaleSelf(2); matrix.m42 = 9; matrix.b = 1;\
            [matrix.a, matrix.m11, matrix.e, matrix.f, matrix.m12].join()",
        "2,2,3,9,1",
    );
    is(
        "[getComputedStyle(two).cursor, two.spellcheck, one.spellcheck, CSS.supports('cursor', 'hand'),\
            CSS.supports('scrollbar-gutter', 'stable both-edges'), getComputedStyle(one).touchAction].join()",
        "grab,false,true,false,true,auto",
    );
    is(
        "two.style = 'transform:translate(30px, 7px)'; \
            [two.offsetLeft, two.offsetTop - one.offsetHeight, two.getBoundingClientRect().left].join()",
        "0,0,30",
    );
}
