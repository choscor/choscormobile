use std::process::Command;
use std::time::Instant;
use std::{env, fs};

use choscormobile_page::css::conditions::Surroundings;
use choscormobile_page::page::Page;
use choscormobile_ui::{Canvas, PixelRect, Point};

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

fn main() {
    let mut args = env::args().skip(1);
    let address = args.next().expect("an address");
    let out = args.next().expect("a file for the picture");
    let height = args.next().map_or(640, |height| height.parse().unwrap());
    let around = Surroundings::default();
    let text = fetch(&address).expect("a page");
    let start = Instant::now();
    let mut page = Page::new(&address, &String::from_utf8_lossy(&text), around);
    println!("read {} bytes in {:?}", text.len(), start.elapsed());
    let mut drawn = page.arrange();
    for _ in 0..6 {
        let wants = page.wants();
        if wants.is_empty() {
            break;
        }
        for (kind, address) in wants {
            let data = fetch(&address);
            let size = data.as_ref().map_or(0, Vec::len);
            page.give(kind, &address, data.as_deref());
            println!(
                "{kind:?} {size} {}",
                address.chars().take(100).collect::<String>()
            );
        }
        let start = Instant::now();
        drawn = page.arrange();
        println!("arranged in {:?}", start.elapsed());
    }
    println!(
        "{} boxes, {:?} points",
        drawn.tree.boxes.len(),
        drawn.root.reach
    );
    let size = (720, height * 2);
    let start = Instant::now();
    let scene = page.paint_tall(&drawn, Point { x: 0.0, y: 0.0 }, height as f32);
    let mut canvas = Canvas::new(size.0, size.1);
    let whole = PixelRect {
        left: 0,
        top: 0,
        right: size.0,
        bottom: size.1,
    };
    canvas.paint(&scene, page.fonts.setter(), 2.0, whole);
    println!(
        "painted {} marks in {:?}",
        scene.marks.len(),
        start.elapsed()
    );
    let mut data = format!("P6 {} {} 255\n", size.0, size.1).into_bytes();
    for pixel in canvas.pixels() {
        data.extend_from_slice(&pixel.to_be_bytes()[1..]);
    }
    fs::write(out, data).unwrap();
}
