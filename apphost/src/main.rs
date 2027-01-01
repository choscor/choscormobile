use std::env;
use std::error::Error;
use std::fs;
use std::hash::{BuildHasher as _, RandomState};
use std::io;
use std::path::Path;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use choscormobile_apphost::app::{App, AppError, Request, build, open, pack, unpack_all};
use choscormobile_apphost::folder;
use choscormobile_apphost::png;
use choscormobile_apphost::ppm;
use choscormobile_apphost::server::Server;
use choscormobile_ui::{Point, Role, Screen, Size, Spoken, Theme, Touch};

const SIZE: Size = Size {
    width: 360.0,
    height: 800.0,
};
const SIMULATED_SIZE: Size = Size {
    width: 360.0,
    height: 640.0,
};
const SETTLED: u32 = 5000;
const SCALE: f32 = 2.0;
const HELP: &str = "Usage: ./app.sh APP [options]

Runs an app in a browser tab on this computer. APP is a .luau file, or a folder
with main.luau, more .luau files and .png pictures.

  --dark               use the dark colors
  --simulated          use the screen of the simulated phone, 360 by 640 pixels
  --port NUMBER        use this port instead of a free one
  --tap X,Y            tap here first; can be repeated
  --speak              print what a screen reader would read, and stop
  --preview NAME       show one view from the folder's previews.luau instead of the app
  --pack FILE          save the app in the form that the phone runs, and stop
  --give FILE          hand this file or picture to an app that asks; can be repeated
  --keep FILE          keep what the app saves in this file between runs
  --after MILLISECONDS wait this long after the last tap, to see an animation
  --picture FILE       save a .png or .ppm picture and stop, without a browser";

struct Options {
    app: String,
    theme: Theme,
    port: u16,
    taps: Vec<Point>,
    after: u32,
    picture: Option<String>,
    keep: Option<String>,
    speaks: bool,
    given: Vec<String>,
    pack: Option<String>,
    preview: Option<String>,
    is_simulated: bool,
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
    let mut bundle = folder::read(Path::new(&options.app))
        .map_err(|error| format!("{}: {error}", options.app))?;
    if let Some(name) = &options.preview {
        bundle.show_preview(name)?;
    }
    if let Some(file) = &options.pack {
        fs::write(file, build(&bundle)?.pack())?;
        return Ok(());
    }
    if let Some(file) = options
        .keep
        .as_ref()
        .filter(|file| Path::new(file).exists())
    {
        bundle.saved = unpack_all(&fs::read(file)?)
            .ok_or_else(|| format!("{file} does not hold saved values"))?;
    }
    let today = SystemTime::now().duration_since(UNIX_EPOCH)?;
    bundle.seed = u32::try_from(RandomState::new().hash_one(0) >> 32)?;
    bundle.clock.milliseconds = u64::try_from(today.as_millis())?;
    let (size, scale) = if options.is_simulated {
        (SIMULATED_SIZE, 1.0)
    } else {
        (SIZE, SCALE)
    };
    let mut app = open(&bundle, Screen::new(size, scale, options.theme))?;
    for &point in &options.taps {
        app.advance(SETTLED)?;
        app.touch(Touch::Down(point))?;
        app.touch(Touch::Up(point))?;
    }
    app.advance(options.after)?;
    print!("{}", app.take_log());
    let mut copied = String::new();
    let given = options
        .given
        .iter()
        .map(|file| Ok((file.clone(), fs::read(file)?)));
    let given: Vec<_> = given.collect::<io::Result<_>>()?;
    keep(&mut app, &mut copied, options.keep.as_deref(), &given)?;
    if options.speaks {
        for item in app.spoken() {
            println!("{}", reading(&item));
        }
        return Ok(());
    }
    if let Some(picture) = options.picture {
        let is_plain = Path::new(&picture).extension() == Some("ppm".as_ref());
        let encode = if is_plain { ppm::encode } else { png::encode };
        fs::write(&picture, encode(app.canvas()))?;
        println!("Saved {picture}");
        return Ok(());
    }
    let server = Server::open(options.port)?;
    println!(
        "Open {} in a browser. Press Ctrl+C to stop.",
        server.address()
    );
    server.run(&mut app, |app| {
        keep(app, &mut copied, options.keep.as_deref(), &given)
    })?;
    Ok(())
}

fn reading(item: &Spoken) -> String {
    let role = match item.role {
        Role::Plain => "",
        Role::Button => "button",
        Role::Toggle => "toggle",
        Role::Slider => "slider",
        Role::Heading => "heading",
        Role::Picture => "picture",
        Role::Field => "text field",
        Role::Link => "link",
        Role::Tab => "tab",
    };
    let chosen = if item.is_chosen { "chosen" } else { "" };
    let disabled = if item.is_disabled { "disabled" } else { "" };
    let parts = [&item.label, &item.value, role, chosen, disabled, &item.hint];
    let parts: Vec<&str> = parts.into_iter().filter(|part| !part.is_empty()).collect();
    parts.join(", ")
}

fn give(
    app: &mut App,
    request: &Request,
    copied: &str,
    given: &[(String, Vec<u8>)],
) -> Result<(), AppError> {
    let number = request.number;
    let files = given.iter().map(|(_, file)| file.clone());
    match (request.kind.as_str(), given.first()) {
        ("clipboard", _) => app.answer(number, &[copied.as_bytes()]),
        ("pickFile", Some((name, file))) => app.answer(number, &[name.as_bytes(), file]),
        ("pickPhotos", _) => {
            let most = request.text.parse().unwrap_or(1);
            app.answer_with_pictures(number, &files.take(most).collect::<Vec<_>>())
        }
        ("getPicture", _) => app.answer_with_pictures(number, &files.take(1).collect::<Vec<_>>()),
        ("pickContact", _) => app.answer(number, &[b"Lan", b"+84 900 000 000", b"lan@example.com"]),
        _ => app.answer(number, &[]),
    }
}

fn keep(
    app: &mut App,
    copied: &mut String,
    file: Option<&str>,
    given: &[(String, Vec<u8>)],
) -> io::Result<()> {
    for request in app.take_requests() {
        println!("The app asks: {} {}", request.kind, request.text);
        if request.kind == "copy" {
            copied.clone_from(&request.text);
        } else if request.kind == "paste" {
            app.paste(copied).map_err(io::Error::other)?;
        } else if request.number != 0 {
            give(app, &request, copied, given).map_err(io::Error::other)?;
        }
    }
    if let (Some(saved), Some(file)) = (app.take_saved(), file) {
        let fresh = format!("{file}.new");
        fs::write(&fresh, pack(saved))?;
        fs::rename(&fresh, file)?;
    }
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
        keep: None,
        speaks: false,
        given: Vec::new(),
        pack: None,
        preview: None,
        is_simulated: false,
    };
    while let Some(word) = words.next() {
        let mut value = || words.next().ok_or_else(|| format!("{word} needs a value"));
        match word.as_str() {
            "--help" | "-h" => return Ok(None),
            "--dark" => options.theme = Theme::Dark,
            "--simulated" => options.is_simulated = true,
            "--port" => options.port = value()?.parse()?,
            "--tap" => options.taps.push(point(&value()?)?),
            "--after" => options.after = value()?.parse()?,
            "--speak" => options.speaks = true,
            "--give" => options.given.push(value()?),
            "--preview" => options.preview = Some(value()?),
            "--pack" => options.pack = Some(value()?),
            "--keep" => options.keep = Some(value()?),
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
