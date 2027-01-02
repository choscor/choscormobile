use alloc::borrow::Cow;
use alloc::format;
use alloc::string::{String, ToString as _};
use alloc::vec::Vec;

use choscormobile_page::family::TOP;
use choscormobile_page::page::Kind;
use choscormobile_page::tab::{Answer, Opening, Question, Tab, Wish};
use choscormobile_ui::{Canvas, Rect, Size};
use choscormobile_unpack::{brotli, gzip};

pub const MOST_UNPACKED: usize = 8 << 20;
const LARGEST_SIDE: f32 = 4096.0;
const KINDS: [(Kind, &str); 5] = [
    (Kind::Sheet, "sheet"),
    (Kind::Picture, "picture"),
    (Kind::Face, "face"),
    (Kind::Sprite, "sprite"),
    (Kind::Script, "script"),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Moment {
    pub now: u64,
    pub unix: u64,
    pub seed: u64,
    pub secret: [u32; 8],
}

#[derive(Clone, Copy, Debug)]
pub struct Order<'a> {
    pub kind: &'a str,
    pub text: &'a str,
    pub data: &'a [u8],
    pub moment: Moment,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reply {
    pub parts: Vec<Vec<u8>>,
    pub has_drawn: bool,
}

pub struct Desk {
    scale: f32,
    canvas: Canvas,
    tab: Option<Tab>,
}

enum Shape {
    Page,
    Words,
    Picture,
}

fn kind_named(name: &str) -> Option<Kind> {
    let mut kinds = KINDS.into_iter();
    kinds.find_map(|(kind, known)| (known == name).then_some(kind))
}

fn name_of(kind: Kind) -> &'static str {
    let mut kinds = KINDS.into_iter();
    kinds
        .find_map(|(known, name)| (known == kind).then_some(name))
        .unwrap_or_default()
}

fn unpacked<'a>(packing: &str, data: &'a [u8]) -> Option<Cow<'a, [u8]>> {
    let mut plain = Cow::Borrowed(data);
    for name in packing.rsplit(',').map(str::trim) {
        plain = match name.to_ascii_lowercase().as_str() {
            "" | "identity" => plain,
            "gzip" | "x-gzip" => Cow::Owned(gzip(&plain, MOST_UNPACKED)?),
            "br" => Cow::Owned(brotli(&plain, MOST_UNPACKED)?),
            _ => return None,
        };
    }
    Some(plain)
}

fn shape(kind: &str) -> Option<Shape> {
    let name = kind.split(';').next().unwrap_or_default().trim();
    let name = name.to_ascii_lowercase();
    match name.as_str() {
        "" | "text/html" | "application/xhtml+xml" => Some(Shape::Page),
        "application/json" | "application/javascript" | "application/xml" => Some(Shape::Words),
        _ if name.starts_with("text/") => Some(Shape::Words),
        _ if name.starts_with("image/") => Some(Shape::Picture),
        _ => None,
    }
}

impl Shape {
    const fn charset<'a>(&self, given: Option<&'a str>) -> Option<&'a str> {
        match self {
            Self::Page => given,
            Self::Words | Self::Picture => Some("utf-8"),
        }
    }
}

fn shaped<'a>(
    shape: &Shape,
    data: &'a [u8],
    (charset, address): (Option<&str>, &str),
) -> Cow<'a, [u8]> {
    let inside = match shape {
        Shape::Page => return Cow::Borrowed(data),
        Shape::Words => format!(
            "<pre style=\"white-space:pre-wrap;overflow-wrap:anywhere\">{}</pre>",
            escaped(&choscormobile_page::tab::read(data, charset))
        ),
        Shape::Picture => format!(
            "<body style=\"margin:0\"><img style=\"max-width:100%\" src=\"{}\">",
            escaped(address)
        ),
    };
    Cow::Owned(around(&inside).into_bytes())
}

fn charset(kind: &str) -> Option<&str> {
    kind.split(';').find_map(|part| {
        let (name, value) = part.split_once('=')?;
        let is_it = name.trim().eq_ignore_ascii_case("charset");
        is_it.then(|| value.trim().trim_matches('"'))
    })
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
}

fn around(inside: &str) -> String {
    format!("<!DOCTYPE html><meta name=viewport content=\"width=device-width\">{inside}")
}

fn size(text: &str) -> Option<(f32, f32)> {
    let (width, height) = text.split_once(' ')?;
    let side = |text: &str| {
        let side: f32 = text.parse().ok()?;
        (1.0..=LARGEST_SIDE).contains(&side).then_some(side)
    };
    Some((side(width)?, side(height)?))
}

fn tell_ask(question: Question, parts: &mut Vec<Vec<u8>>) {
    let headers: Vec<String> = question
        .headers
        .iter()
        .map(|(name, value)| format!("{name}: {value}"))
        .collect();
    for part in [
        "ask",
        &question.id.to_string(),
        &question.method,
        &question.address,
        &question.mode,
        &question.credentials,
        &question.redirect,
        &headers.join("\n"),
    ] {
        parts.push(part.as_bytes().to_vec());
    }
    parts.push(question.body);
}

fn tell_choice(options: &[String], chosen: usize, parts: &mut Vec<Vec<u8>>) {
    let counts = [(chosen + 1).to_string(), options.len().to_string()];
    parts.push(b"choose".to_vec());
    parts.extend(
        counts
            .iter()
            .chain(options)
            .map(|part| part.clone().into_bytes()),
    );
}

fn tell(wish: Wish, parts: &mut Vec<Vec<u8>>) {
    let yes_or_no = |is_so: bool| if is_so { "yes" } else { "no" };
    let mut add = |part: &str| parts.push(part.as_bytes().to_vec());
    match wish {
        Wish::Fetch { kind, address } => {
            add("fetch");
            add(name_of(kind));
            add(&address);
        }
        Wish::Open(address) => {
            add("open");
            add(&address);
        }
        Wish::Send {
            address,
            kind,
            body,
        } => {
            add("send");
            add(&address);
            add(&kind);
            parts.push(body);
        }
        Wish::Type {
            text,
            is_secret,
            is_long,
            kind,
        } => {
            add("type");
            add(&text);
            add(yes_or_no(is_secret));
            add(yes_or_no(is_long));
            add(&kind);
        }
        Wish::StopTyping => add("stop typing"),
        Wish::Rename { address, is_new } => {
            add("rename");
            add(&address);
            add(yes_or_no(is_new));
        }
        Wish::Ask(question) => tell_ask(question, parts),
        Wish::Keep { is_session, data } => {
            add("keep");
            add(if is_session { "session" } else { "local" });
            parts.push(data);
        }
        Wish::Cookie(text) => {
            add("cookie");
            add(&text);
        }
        Wish::Leave(wish) => {
            add("leave");
            tell(*wish, parts);
        }
        Wish::Load {
            frame,
            speaker,
            is_opaque,
            address,
            sending,
        } => {
            add("load");
            for part in [
                &frame.to_string(),
                &speaker.to_string(),
                yes_or_no(is_opaque),
            ] {
                add(part);
            }
            add(&address);
            let (kind, body) = sending.unwrap_or_default();
            add(&kind);
            parts.push(body);
        }
        Wish::Inside {
            document,
            speaker,
            is_opaque,
            wish,
        } => {
            add("inside");
            for part in [
                &document.to_string(),
                &speaker.to_string(),
                yes_or_no(is_opaque),
            ] {
                add(part);
            }
            tell(*wish, parts);
        }
        Wish::Reload => add("reload"),
        Wish::Go(by) => {
            add("go");
            add(&by.to_string());
        }
        Wish::Choose { options, chosen } => tell_choice(&options, chosen, parts),
    }
}

impl Desk {
    #[must_use]
    pub fn new(scale: f32) -> Self {
        Self {
            scale,
            canvas: Canvas::new(0, 0),
            tab: None,
        }
    }

    #[must_use]
    pub const fn canvas(&self) -> &Canvas {
        &self.canvas
    }

    pub fn answer(&mut self, order: &Order<'_>) -> Option<Reply> {
        let Order {
            kind,
            text,
            data,
            moment,
        } = *order;
        match kind {
            "page open" => self.open(text, data, moment)?,
            "page close" => {
                self.tab = None;
                self.canvas = Canvas::new(0, 0);
                return None;
            }
            _ if self.tab.is_none() && kind != "page give" => {
                return Some(Reply {
                    parts: [b"gone".to_vec()].into(),
                    has_drawn: false,
                });
            }
            "page give" => return self.give(text, data, moment.now),
            "page answer" => self.take(text, data, moment.now)?,
            "page frame" => self.open_frame(text, data, moment)?,
            _ => self.change(text, kind, moment.now)?,
        }
        self.show()
    }

    fn pixels(&self, (width, height): (f32, f32)) -> (i32, i32) {
        let area = Rect {
            size: Size { width, height },
            ..Rect::default()
        };
        let pixels = area.to_pixels(self.scale);
        (pixels.width(), pixels.height())
    }

    fn open(&mut self, text: &str, data: &[u8], moment: Moment) -> Option<()> {
        let mut lines = text.split('\n');
        let mut line = || lines.next();
        let (size, look, place) = (size(line()?)?, line()?, line()?.parse().ok()?);
        let (kind, packing, address) = (line()?, line()?, line()?);
        let (cookies, (local, session)) = (line()?, line()?.split_once(' ')?);
        let (local, data) = data.split_at_checked(local.parse().ok()?)?;
        let (session, data) = data.split_at_checked(session.parse().ok()?)?;
        let mut looks = look.split(' ');
        let is_dark = looks.next() == Some("dark");
        let zone_minutes = looks.next().and_then(|zone| zone.parse().ok());
        let language = looks.next().unwrap_or("en");
        let size = self.pixels(size);
        let data = unpacked(packing, data)?;
        let (shape, charset) = (shape(kind)?, charset(kind));
        let opening = Opening {
            address,
            size,
            scale: self.scale,
            is_dark,
            language,
            zone_minutes: zone_minutes.unwrap_or(0.0),
            now: moment.now,
            unix: moment.unix,
            seed: moment.seed,
            secret: moment.secret,
            cookies,
            stored: [local, session],
            ..Opening::default()
        };
        let mut tab = Tab::open(Opening {
            file: &shaped(&shape, &data, (charset, address)),
            charset: shape.charset(charset),
            ..opening
        });
        if matches!(shape, Shape::Picture) {
            tab.give(Kind::Picture, address, Some(&data));
        }
        tab.return_to(place);
        self.canvas = Canvas::new(size.0, size.1);
        self.tab = Some(tab);
        Some(())
    }

    fn open_frame(&mut self, text: &str, data: &[u8], moment: Moment) -> Option<()> {
        let tab = self.tab.as_mut()?;
        tab.set_time(moment.now);
        let mut lines = text.split('\n');
        let mut line = || lines.next();
        let (frame, document) = (line()?.parse().ok()?, line()?.parse().ok()?);
        let (kind, packing, address) = (line()?, line()?, line()?);
        let (cookies, (local, session)) = (line()?, line()?.split_once(' ')?);
        let (local, data) = data.split_at_checked(local.parse().ok()?)?;
        let (session, data) = data.split_at_checked(session.parse().ok()?)?;
        let shape = shape(kind).filter(|_| packing != "failed");
        let (Some(shape), Some(data)) = (shape, unpacked(packing, data)) else {
            tab.fail_frame(frame);
            return Some(());
        };
        let charset = charset(kind);
        let opening = Opening {
            address,
            file: &shaped(&shape, &data, (charset, address)),
            charset: shape.charset(charset),
            now: moment.now,
            unix: moment.unix,
            seed: moment.seed,
            secret: moment.secret,
            cookies,
            stored: [local, session],
            ..Opening::default()
        };
        tab.open_frame(frame, document, opening);
        if matches!(shape, Shape::Picture)
            && let Some(tab) = tab.at_document(document)
        {
            tab.give(Kind::Picture, address, Some(&data));
        }
        Some(())
    }

    fn give(&mut self, text: &str, data: &[u8], now: u64) -> Option<Reply> {
        let tab = self.tab.as_mut()?;
        let (document, text) = text.split_once('\n')?;
        let document: u32 = document.parse().ok()?;
        tab.set_time(now);
        let tab = tab.at_document(document)?;
        let mut lines = text.split('\n');
        let (kind, packing, address) = (lines.next()?, lines.next()?, lines.next()?);
        let data = if packing == "failed" {
            None
        } else {
            unpacked(packing, data)
        };
        tab.set_time(now);
        if lines.next() == Some("own") {
            tab.trust(address);
        }
        tab.give(kind_named(kind)?, address, data.as_deref());
        if document != TOP {
            return None;
        }
        let wishes = tab.wishes();
        (!wishes.is_empty()).then(|| Reply {
            parts: told(tab, false, wishes),
            has_drawn: false,
        })
    }

    fn take(&mut self, text: &str, data: &[u8], now: u64) -> Option<()> {
        let tab = self.tab.as_mut()?;
        let mut lines = text.split('\n');
        let document = lines.next()?.parse().ok()?;
        let (id, status) = (lines.next()?.parse().ok()?, lines.next()?.parse().ok()?);
        let (reason, address, kind) = (lines.next()?, lines.next()?, lines.next()?);
        let was_moved = lines.next()? == "yes";
        let (cookies, packing) = (lines.next()?, lines.next()?);
        let headers = lines
            .filter_map(|line| line.split_once(": "))
            .map(|(name, value)| (name.into(), value.into()))
            .collect();
        let body = unpacked(packing, data).filter(|_| status != 0);
        let answer = body.map(|body| Answer {
            status,
            reason: reason.into(),
            address: address.into(),
            kind: kind.into(),
            was_moved,
            headers,
            body: body.into_owned(),
        });
        tab.set_time(now);
        if let Some(tab) = tab.at_document(document) {
            tab.set_time(now);
            tab.answer(id, cookies, answer);
        }
        Some(())
    }

    fn change(&mut self, text: &str, kind: &str, now: u64) -> Option<()> {
        let scale = self.scale;
        if kind == "page size" {
            let size = self.pixels(size(text)?);
            self.canvas = Canvas::new(size.0, size.1);
            let tab = self.tab.as_mut()?;
            tab.set_time(now);
            tab.resize(size);
            return Some(());
        }
        let tab = self.tab.as_mut()?;
        tab.set_time(now);
        match kind {
            "page drag" => {
                let mut numbers = text.split(' ').map(|part| part.parse::<f32>().ok());
                let mut number = || Some(numbers.next()?? * scale);
                let (start, at) = ((number()?, number()?), (number()?, number()?));
                if !tab.is_held() {
                    tab.press(start, now);
                }
                tab.drag(at, now);
            }
            "page lift" => tab.lift(now),
            "page tap" => {
                let (across, down) = text.split_once(' ')?;
                let side = |text: &str| Some(text.parse::<f32>().ok()? * scale);
                tab.press((side(across)?, side(down)?), now);
                tab.lift(now);
            }
            "page glide" => {
                tab.glide(now);
                tab.tick();
            }
            "page tick" => tab.tick(),
            "page travel" => {
                let mut lines = text.split('\n');
                let (by, place) = (lines.next()?.parse().ok()?, lines.next()?.parse().ok()?);
                tab.travel(by, lines.next()?, place);
            }
            "page write" => tab.write(text),
            "page enter" => tab.enter(),
            "page stop typing" => tab.stop_typing(),
            "page choose" => tab.choose(text.parse::<usize>().ok()?.checked_sub(1)?),
            "page top" => tab.go_to_top(),
            "page draw" => {}
            _ => return None,
        }
        Some(())
    }

    fn show(&mut self) -> Option<Reply> {
        let tab = self.tab.as_mut()?;
        tab.arrange();
        let mut wishes = tab.wishes();
        let is_bare = wishes.iter().any(|wish| {
            matches!(
                wish,
                Wish::Fetch {
                    kind: Kind::Sheet,
                    ..
                }
            )
        });
        let has_drawn = !is_bare && tab.draw(&mut self.canvas);
        wishes.extend(tab.wishes());
        let parts = told(tab, has_drawn, wishes);
        Some(Reply { parts, has_drawn })
    }
}

fn told(tab: &mut Tab, has_drawn: bool, wishes: Vec<Wish>) -> Vec<Vec<u8>> {
    let state = if tab.is_gliding() {
        "glides".into()
    } else {
        tab.wakes_in()
            .map_or_else(|| "rests".into(), |wait| format!("wakes {wait}"))
    };
    let mut parts = Vec::new();
    let picture = if has_drawn { "drawn" } else { "kept" };
    for part in [&state, picture, &tab.place_down().to_string()] {
        parts.push(part.as_bytes().to_vec());
    }
    parts.push(tab.title().into_bytes());
    for wish in wishes {
        tell(wish, &mut parts);
    }
    parts
}
