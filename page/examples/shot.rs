use std::process::Command;
use std::time::Instant;
use std::{env, fs};

use choscormobile_page::page::Kind;
use choscormobile_page::tab::{Opening, Tab, Wish};
use choscormobile_ui::Canvas;

fn fetch(address: &str) -> Option<Vec<u8>> {
    if let Some(path) = address.strip_prefix("file://") {
        return fs::read(path).ok();
    }
    let found = Command::new("curl")
        .args(["-sSL", "--compressed", "--max-time", "20", "-A"])
        .arg("Mozilla/5.0 (Linux; ChoscorMobile; Mobile) ChoscorMobile/1.0")
        .arg(address)
        .output()
        .ok()?;
    (found.status.success() && !found.stdout.is_empty()).then_some(found.stdout)
}

fn settled(tab: &mut Tab, canvas: &mut Canvas) -> Vec<Wish> {
    let mut left = Vec::new();
    for _ in 0..8 {
        tab.draw(canvas);
        let mut is_done = true;
        for wish in tab.wishes() {
            if let Wish::Fetch { kind, address } = wish {
                let data = fetch(&address);
                let size = data.as_ref().map_or(0, Vec::len);
                println!("{kind:?} {size} {address:.100}");
                tab.give(kind, &address, data.as_deref());
                is_done = false;
            } else {
                left.push(wish);
            }
        }
        if is_done {
            break;
        }
    }
    left
}

fn save(canvas: &Canvas, out: &str) {
    let size = canvas.bounds();
    let mut data = format!("P6 {} {} 255\n", size.width(), size.height()).into_bytes();
    for pixel in canvas.pixels() {
        data.extend_from_slice(&pixel.to_be_bytes()[1..]);
    }
    fs::write(out, data).unwrap();
}

fn main() {
    let mut args = env::args().skip(1);
    let address = args.next().expect("an address");
    let out = args.next().expect("a file for the picture");
    let height = args.next().map_or(640, |height| height.parse().unwrap());
    let size = (720, height * 2);
    let mut canvas = Canvas::new(size.0, size.1);
    let text = fetch(&address).expect("a page");
    let start = Instant::now();
    let mut tab = Tab::open(Opening {
        address: &address,
        file: &text,
        size,
        scale: 2.0,
        ..Opening::default()
    });
    println!("read {} bytes in {:?}", text.len(), start.elapsed());
    println!("{:?}", settled(&mut tab, &mut canvas));
    let start = Instant::now();
    tab.give(Kind::Picture, "", None);
    tab.draw(&mut canvas);
    println!("arranged and painted in {:?}", start.elapsed());
    for step in args {
        let start = Instant::now();
        let (name, rest) = step.split_once(':').unwrap_or((&step, ""));
        match name {
            "tap" => {
                let (x, y) = rest.split_once(',').expect("a point");
                let [x, y] = [x, y].map(|part| part.parse::<f32>().unwrap() * 2.0);
                let at = (x, y);
                tab.press(at, 0);
                tab.lift(1);
            }
            "drag" => {
                tab.press((180.0, 1000.0), 0);
                tab.drag((180.0, 1000.0 - rest.parse::<f32>().unwrap() * 2.0), 1000);
                tab.lift(2000);
            }
            "write" => tab.write(rest),
            "enter" => tab.enter(),
            "choose" => tab.choose(rest.parse().unwrap()),
            _ => panic!("tap:x,y, drag:y, write:text, enter or choose:n"),
        }
        tab.draw(&mut canvas);
        println!("{step} took {:?}", start.elapsed());
        println!("{:?}", settled(&mut tab, &mut canvas));
    }
    println!("{}", tab.title());
    save(&canvas, &out);
}
