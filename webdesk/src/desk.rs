use alloc::borrow::Cow;
use alloc::format;
use alloc::string::{String, ToString as _};
use alloc::vec::Vec;

use choscormobile_page::page::Kind;
use choscormobile_page::tab::{Opening, Tab, Wish};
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
        Wish::Reload => add("reload"),
        Wish::Go(by) => {
            add("go");
            add(&by.to_string());
        }
        Wish::Choose { options, chosen } => {
            add("choose");
            add(&(chosen + 1).to_string());
            add(&options.len().to_string());
            for option in &options {
                add(option);
            }
        }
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
        let mut looks = look.split(' ');
        let is_dark = looks.next() == Some("dark");
        let zone_minutes = looks.next().and_then(|zone| zone.parse().ok());
        let language = looks.next().unwrap_or("en");
        let size = self.pixels(size);
        let data = unpacked(packing, data)?;
        let (shape, charset) = (shape(kind)?, charset(kind));
        let begin = |file: &[u8], charset: Option<&str>| {
            Tab::open(Opening {
                address,
                file,
                charset,
                size,
                scale: self.scale,
                is_dark,
                language,
                zone_minutes: zone_minutes.unwrap_or(0.0),
                now: moment.now,
                unix: moment.unix,
                seed: moment.seed,
                ..Opening::default()
            })
        };
        let mut tab = match shape {
            Shape::Page => begin(&data, charset),
            Shape::Words => {
                let words = choscormobile_page::tab::read(&data, charset);
                let inside = format!(
                    "<pre style=\"white-space:pre-wrap;overflow-wrap:anywhere\">{}</pre>",
                    escaped(&words)
                );
                begin(around(&inside).as_bytes(), Some("utf-8"))
            }
            Shape::Picture => {
                let inside = format!(
                    "<body style=\"margin:0\"><img style=\"max-width:100%\" src=\"{}\">",
                    escaped(address)
                );
                let mut tab = begin(around(&inside).as_bytes(), Some("utf-8"));
                tab.give(Kind::Picture, address, Some(&data));
                tab
            }
        };
        tab.return_to(place);
        self.canvas = Canvas::new(size.0, size.1);
        self.tab = Some(tab);
        Some(())
    }

    fn give(&mut self, text: &str, data: &[u8], now: u64) -> Option<Reply> {
        let tab = self.tab.as_mut()?;
        let mut lines = text.split('\n');
        let (kind, packing, address) = (lines.next()?, lines.next()?, lines.next()?);
        let data = if packing == "failed" {
            None
        } else {
            unpacked(packing, data)
        };
        tab.set_time(now);
        tab.give(kind_named(kind)?, address, data.as_deref());
        let wishes = tab.wishes();
        (!wishes.is_empty()).then(|| Reply {
            parts: told(tab, false, wishes),
            has_drawn: false,
        })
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
