use std::env;
use std::error::Error;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

use choscormobile_apphost::app::App;
use choscormobile_apphost::folder;
use choscormobile_apphost::png;
use choscormobile_apphost::server::Server;
use choscormobile_ui::{Point, Screen, Size, Theme, Touch};

const SIZE: Size = Size {
    width: 360.0,
    height: 800.0,
};
const SETTLED: u32 = 5000;
const SCALE: f32 = 2.0;
const HELP: &str = "Usage: ./app.sh APP [options]

Runs an app in a browser tab on this computer. APP is a .luau file, or a folder
with main.luau, more .luau files and .png pictures.

  --dark               use the dark colors
  --port NUMBER        use this port instead of a free one
  --tap X,Y            tap here first; can be repeated
  --after MILLISECONDS wait this long after the last tap, to see an animation
  --picture FILE.png   save a picture and stop, without a browser";

struct Options {
    app: String,
    theme: Theme,
    port: u16,
    taps: Vec<Point>,
    after: u32,
    picture: Option<String>,
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let Some(options) = options(env::args().skip(1))? else {
        println!("{HELP}");
        return Ok(());
    };
    let bundle = folder::read(Path::new(&options.app))
        .map_err(|error| format!("{}: {error}", options.app))?;
    let mut app = App::open(&bundle, Screen::new(SIZE, SCALE, options.theme))?;
    for &point in &options.taps {
        app.advance(SETTLED)?;
        app.touch(Touch::Down(point))?;
        app.touch(Touch::Up(point))?;
    }
    app.advance(options.after)?;
    print!("{}", app.take_log());
    if let Some(picture) = options.picture {
        fs::write(&picture, png::encode(app.canvas()))?;
        println!("Saved {picture}");
        return Ok(());
    }
    let server = Server::open(options.port)?;
    println!(
        "Open {} in a browser. Press Ctrl+C to stop.",
        server.address()
    );
    server.run(&mut app)?;
    Ok(())
}

fn options(mut words: impl Iterator<Item = String>) -> Result<Option<Options>, Box<dyn Error>> {
    let mut options = Options {
        app: String::new(),
        theme: Theme::Light,
        port: 0,
        taps: Vec::new(),
        after: SETTLED,
        picture: None,
    };
    while let Some(word) = words.next() {
        let mut value = || words.next().ok_or_else(|| format!("{word} needs a value"));
        match word.as_str() {
            "--help" | "-h" => return Ok(None),
            "--dark" => options.theme = Theme::Dark,
            "--port" => options.port = value()?.parse()?,
            "--tap" => options.taps.push(point(&value()?)?),
            "--after" => options.after = value()?.parse()?,
            "--picture" => options.picture = Some(value()?),
            _ if word.starts_with('-') => return Err(format!("unknown option {word}").into()),
            _ if options.app.is_empty() => options.app = word,
            _ => return Err("only one app can run at a time".into()),
        }
    }
    Ok((!options.app.is_empty()).then_some(options))
}

fn point(text: &str) -> Result<Point, Box<dyn Error>> {
    let (x, y) = text
        .split_once(',')
        .ok_or("a tap needs two numbers, such as 180,400")?;
    Ok(Point {
        x: x.parse()?,
        y: y.parse()?,
    })
}
