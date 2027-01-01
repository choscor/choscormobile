use std::error::Error;
use std::io::{self, BufRead, BufReader, Read as _, Write as _};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::time::{Duration, Instant};

use choscormobile_ui::{KeyPress, PixelRect, Point, Touch};

use crate::app::AppError;
use crate::device::Device;

const PAGE: &str = include_str!("page.html");
const LONGEST_LINE: u64 = 8 * 1024;
const LONGEST_BODY: u64 = 1024;
const MOST_HEADERS: usize = 64;
const PATIENCE: Duration = Duration::from_secs(2);

pub struct Server {
    listener: TcpListener,
    host: String,
}

struct Request {
    line: String,
    host: String,
    origin: Option<String>,
    body: String,
}

struct Response {
    status: &'static str,
    kind: &'static str,
    body: Vec<u8>,
}

impl Server {
    pub fn open(port: u16) -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        let host = listener.local_addr()?.to_string();
        Ok(Self { listener, host })
    }

    #[must_use]
    pub fn address(&self) -> String {
        format!("http://{}/", self.host)
    }

    pub fn run(&self, device: &mut impl Device) -> Result<(), Box<dyn Error>> {
        let mut latest = Instant::now();
        for stream in self.listener.incoming() {
            let Ok(stream) = stream else { continue };
            let Ok(request) = read(&stream) else { continue };
            let elapsed = u32::try_from(latest.elapsed().as_millis()).unwrap_or(u32::MAX);
            latest += Duration::from_millis(elapsed.into());
            device.advance(elapsed)?;
            let response = self.answer(&request, device)?;
            device.finish()?;
            drop(write(&stream, &response));
        }
        Ok(())
    }

    fn answer(&self, request: &Request, device: &mut impl Device) -> Result<Response, AppError> {
        let own_page = format!("http://{}", self.host);
        let foreign = request
            .origin
            .as_ref()
            .is_some_and(|origin| *origin != own_page);
        if request.host != self.host || foreign {
            return Ok(Response::refusal("403 Forbidden"));
        }
        Ok(match request.line.as_str() {
            "GET / HTTP/1.1" => Response {
                status: "200 OK",
                kind: "text/html; charset=utf-8",
                body: PAGE.into(),
            },
            "POST /screen HTTP/1.1" => {
                device.take_damage();
                Response::pixels(device, device.canvas().bounds())
            }
            "POST /touch HTTP/1.1" => match parse_touch(&request.body) {
                Some(touch) => {
                    device.touch(touch)?;
                    let damage = device.take_damage();
                    Response::pixels(device, damage)
                }
                None => Response::refusal("400 Bad Request"),
            },
            "POST /key HTTP/1.1" => match parse_key(&request.body) {
                Some(key) => {
                    device.type_key(&key)?;
                    let damage = device.take_damage();
                    Response::pixels(device, damage)
                }
                None => Response::refusal("400 Bad Request"),
            },
            "POST /press HTTP/1.1" if is_shortcut(&request.body) => {
                device.press(&request.body)?;
                let damage = device.take_damage();
                Response::pixels(device, damage)
            }
            "POST /frame HTTP/1.1" => {
                let damage = device.take_damage();
                Response::pixels(device, damage)
            }
            _ => Response::refusal("404 Not Found"),
        })
    }
}

impl Response {
    const fn refusal(status: &'static str) -> Self {
        Self {
            status,
            kind: "text/plain",
            body: Vec::new(),
        }
    }

    fn pixels(device: &impl Device, area: PixelRect) -> Self {
        let canvas = device.canvas();
        let whole = canvas.bounds();
        let mut body = Vec::new();
        let next = device
            .next_change()
            .map_or(-1, |wait| i32::try_from(wait).unwrap_or(i32::MAX));
        for edge in [
            area.left,
            area.top,
            area.width(),
            area.height(),
            whole.right,
            whole.bottom,
            next,
        ] {
            body.extend(edge.to_le_bytes());
        }
        let span = |from: i32, to: i32| {
            usize::try_from(from).unwrap_or(0)..usize::try_from(to).unwrap_or(0)
        };
        let width = span(0, whole.right).end.max(1);
        let rows = canvas.pixels().chunks(width);
        for row in rows
            .skip(span(0, area.top).end)
            .take(span(0, area.height()).end)
        {
            let visible = row.get(span(area.left, area.right)).unwrap_or_default();
            body.extend(visible.iter().flat_map(|pixel| {
                let [_, red, green, blue] = pixel.to_be_bytes();
                [red, green, blue, u8::MAX]
            }));
        }
        Self {
            status: "200 OK",
            kind: "application/octet-stream",
            body,
        }
    }
}

fn is_shortcut(body: &str) -> bool {
    !body.is_empty() && body.len() <= 64 && !body.contains(char::is_control)
}

fn parse_key(body: &str) -> Option<KeyPress> {
    match body {
        "Backspace" => Some(KeyPress::Delete),
        "Enter" => Some(KeyPress::Return),
        "ArrowLeft" => Some(KeyPress::Left),
        "ArrowRight" => Some(KeyPress::Right),
        _ => {
            let text = body.strip_prefix("text ")?;
            let plain = !text.is_empty() && !text.contains(char::is_control);
            plain.then(|| KeyPress::Text(text.to_owned()))
        }
    }
}

fn parse_touch(body: &str) -> Option<Touch> {
    let mut words = body.split(' ');
    let phase = words.next()?;
    if phase == "cancel" {
        return Some(Touch::Cancel);
    }
    if phase == "second-up" {
        return Some(Touch::SecondUp);
    }
    let mut number = || {
        words
            .next()?
            .parse()
            .ok()
            .filter(|value: &f32| value.is_finite())
    };
    let point = Point {
        x: number()?,
        y: number()?,
    };
    match phase {
        "down" => Some(Touch::Down(point)),
        "move" => Some(Touch::Move(point)),
        "second" => Some(Touch::Second(point)),
        "up" => Some(Touch::Up(point)),
        _ => None,
    }
}

fn read(stream: &TcpStream) -> io::Result<Request> {
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(PATIENCE))?;
    let mut reader = BufReader::new(stream);
    let mut request = Request {
        line: read_line(&mut reader)?,
        host: String::new(),
        origin: None,
        body: String::new(),
    };
    let mut length = 0;
    for _ in 0..MOST_HEADERS {
        let line = read_line(&mut reader)?;
        let Some((name, value)) = line.split_once(':') else {
            break;
        };
        let value = value.trim();
        match name.to_ascii_lowercase().as_str() {
            "host" => value.clone_into(&mut request.host),
            "origin" => request.origin = Some(value.to_owned()),
            "content-length" => length = value.parse().unwrap_or(0),
            _ => {}
        }
    }
    reader
        .take(length.min(LONGEST_BODY))
        .read_to_string(&mut request.body)?;
    Ok(request)
}

fn read_line(reader: &mut impl BufRead) -> io::Result<String> {
    let mut line = String::new();
    reader.take(LONGEST_LINE).read_line(&mut line)?;
    line.truncate(line.trim_end().len());
    Ok(line)
}

fn write(mut stream: &TcpStream, response: &Response) -> io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\
         X-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nConnection: close\r\n\r\n",
        response.status,
        response.kind,
        response.body.len()
    )?;
    stream.write_all(&response.body)
}
