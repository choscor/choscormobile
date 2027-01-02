use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs;
use std::hash::{BuildHasher as _, RandomState};
use std::io;
use std::path::Path;
use std::process::ExitCode;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use choscormobile_apphost::app::{
    App, AppError, Bundle, Clock, HOME_KIT, KIT, Package, Program, Request, Saved, build, open,
    pack, package, unpack_all,
};
use choscormobile_apphost::device::{Alone, Device};
use choscormobile_apphost::folder;
use choscormobile_apphost::gallery;
use choscormobile_apphost::maker::{new_key, read_key, sign_file, signed};
use choscormobile_apphost::network::Network;
use choscormobile_apphost::phone::{Look, Phone};
use choscormobile_apphost::png;
use choscormobile_apphost::ppm;
use choscormobile_apphost::server::Server;
use choscormobile_ui::{Language, Point, Role, Screen, Size, Spoken, Theme, Touch};

const MILLISECONDS_PER_FRAME: u32 = 16;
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
const HOME: &str = "system/home.luau";
const BUILT_IN: [&str; 10] = [
    "calculator",
    "clock",
    "notes",
    "contacts",
    "calendar",
    "messages",
    "photos",
    "files",
    "settings",
    "browser",
];
const HELP: &str = "Usage: ./app.sh APP [options]
       ./app.sh --phone [options]

Runs an app in a browser tab on this computer. APP is a .luau file, or a folder
with main.luau, more .luau files and .png pictures. --phone runs the home screen
with its apps: tap the bottom edge to go home, pull it up to see what is
running, and pull it sideways for the app before this one.

  --lock               like --phone, but ask for a passcode first
  --vietnamese         use Vietnamese instead of English
  --dark               use the dark colors
  --simulated          use the screen of the simulated phone, 360 by 640 pixels
  --port NUMBER        use this port instead of a free one
  --tap X,Y            tap here first; can be repeated
  --speak              print what a screen reader would read, and stop
  --preview NAME       show one view from the folder's previews.luau instead of the app
  --deliver FILE       like --phone, and hand the phone this package to install, after
                       the taps before it; can be repeated
  --serve PLACE=FILE   like --phone, and let apps read this whole answer from https://PLACE;
                       can be repeated
  --online             like --phone, and let apps that you allow use the real internet
                       of this computer, through HTTPS_PROXY if it is set
  --authority FILE     with --online, also trust this certificate authority, in DER form
  --widgets            show the app's widgets and live cards instead of the app
  --pack FILE          save the app in the form that the phone runs, and stop
  --key KEY            sign what --pack saves with this secret key, so that the phone installs it
  --new-key KEY        make a secret key for signing apps in this new file, and stop
  --sign FILE          sign a packed app that isn't signed yet with the --key, and stop
  --give FILE          hand this file or picture to an app that asks; can be repeated
  --keep FILE          keep what the app saves in this file between runs
  --after MILLISECONDS wait this long after the last tap, to see an animation
  --picture FILE       save a .png or .ppm picture and stop, without a browser";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Start {
    AtHome,
    AtLock,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Reach {
    Simulated,
    Real,
}

struct Options {
    app: String,
    theme: Theme,
    port: u16,
    taps: Vec<Point>,
    after: u32,
    picture: Option<String>,
    keep: Option<String>,
    phone: Option<Start>,
    language: Language,
    speaks: bool,
    given: Vec<String>,
    pack: Option<String>,
    key: Option<String>,
    new_key: Option<String>,
    sign: Option<String>,
    deliver: Vec<(usize, String)>,
    serve: Vec<String>,
    reach: Reach,
    authority: Option<String>,
    preview: Option<String>,
    is_simulated: bool,
    has_widgets: bool,
}

impl Options {
    const fn size_and_scale(&self) -> (Size, f32) {
        if self.is_simulated {
            (SIMULATED_SIZE, 1.0)
        } else {
            (SIZE, SCALE)
        }
    }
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
    let Some(mut options) = options(env::args().skip(1))? else {
        println!("{HELP}");
        return Ok(());
    };
    if let Some(file) = &options.new_key {
        let maker = new_key(Path::new(file))?;
        println!(
            "Saved your secret key in {file}. Keep it, and give it to nobody: apps can only be\nupdated with the key that signed them. Your public key is {maker}"
        );
        return Ok(());
    }
    if let Some(file) = &options.sign {
        let key = options.key.as_ref().ok_or("--sign needs a --key")?;
        return sign_file(Path::new(file), Path::new(key));
    }
    if options.phone.is_some() {
        if let Some(file) = &options.pack {
            return pack_phone(Path::new(file));
        }
        return show(&mut phone(&mut options)?, &options);
    }
    let mut bundle = folder::read(Path::new(&options.app))
        .map_err(|error| format!("{}: {error}", options.app))?;
    if let Some(name) = &options.preview {
        bundle.show_preview(name)?;
    }
    if let Some(file) = &options.pack {
        return pack_app(&bundle, Path::new(file), options.key.as_deref());
    }
    if let Some(file) = options
        .keep
        .as_ref()
        .filter(|file| Path::new(file).exists())
    {
        bundle.saved = unpack_all(&fs::read(file)?)
            .ok_or_else(|| format!("{file} does not hold saved values"))?;
    }
    bundle.seed = u32::try_from(RandomState::new().hash_one(0) >> 32)?;
    bundle.clock = now()?;
    let (size, scale) = options.size_and_scale();
    let mut app = open(&bundle, Screen::new(size, scale, options.theme))?;
    app.set_language(options.language)?;
    if options.has_widgets {
        for point in core::mem::take(&mut options.taps) {
            app.touch(Touch::Down(point))?;
            app.touch(Touch::Up(point))?;
            app.advance(SETTLED)?;
        }
        let screen = Screen::new(size, scale, options.theme);
        let shown = gallery::open(&mut app, screen, bundle.clock.milliseconds)?;
        print!("{}", app.take_log());
        app = shown;
    }
    let mut copied = String::new();
    let mut files = BTreeMap::new();
    let given = options
        .given
        .iter()
        .map(|file| Ok((file.clone(), fs::read(file)?)));
    let given: Vec<_> = given.collect::<io::Result<_>>()?;
    let file = options.keep.clone();
    let mut alone = Alone {
        app,
        after: move |app: &mut App| keep(app, &mut copied, &mut files, file.as_deref(), &given),
    };
    if options.speaks {
        prepare(&mut alone, &options)?;
        for item in alone.app.spoken() {
            println!("{}", reading(&item));
        }
        return Ok(());
    }
    show(&mut alone, &options)
}

fn now() -> Result<Clock, Box<dyn Error>> {
    let today = SystemTime::now().duration_since(UNIX_EPOCH)?;
    Ok(Clock {
        milliseconds: u64::try_from(today.as_millis())?,
        ..Clock::default()
    })
}

fn built_in() -> io::Result<Vec<Bundle>> {
    let apps = Path::new(env!("CARGO_MANIFEST_DIR")).join("../system/apps");
    BUILT_IN
        .iter()
        .map(|name| folder::read(&apps.join(name)))
        .collect()
}

fn home() -> io::Result<Bundle> {
    folder::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(HOME))
}

fn phone(options: &mut Options) -> Result<Phone, Box<dyn Error>> {
    let (size, scale) = options.size_and_scale();
    let look = Look {
        size,
        scale,
        theme: options.theme,
        language: options.language,
    };
    let mut phone = Phone::start(&home()?, &built_in()?, look, now()?)?;
    if options.phone == Some(Start::AtLock) {
        phone.use_passcode();
    }
    for served in &options.serve {
        let (place, file) = served.split_once('=').ok_or("--serve needs PLACE=FILE")?;
        phone.internet.serve(place, &fs::read(file)?);
    }
    if options.reach == Reach::Real {
        phone.internet.network = Some(network(options.authority.as_deref())?);
    }
    let mut done = 0;
    for (taps, file) in &options.deliver {
        tap(&mut phone, &options.taps[done..*taps])?;
        done = *taps;
        phone.deliver(&fs::read(file).map_err(|error| format!("{file}: {error}"))?)?;
    }
    options.taps.drain(..done);
    Ok(phone)
}

fn network(authority: Option<&str>) -> Result<Network, Box<dyn Error>> {
    let authority = authority.map_or_else(|| Ok(Vec::new()), fs::read)?;
    let proxy = env::var("HTTPS_PROXY")
        .ok()
        .filter(|proxy| !proxy.is_empty());
    let proxy = proxy.map(|proxy| {
        let place = proxy.strip_prefix("http://").unwrap_or(&proxy);
        place.trim_end_matches('/').to_owned()
    });
    println!("Apps that you allow can use the real internet.");
    Network::new(&authority, proxy).ok_or_else(|| "the --authority is not a certificate".into())
}

fn pack_app(bundle: &Bundle, file: &Path, key: Option<&str>) -> Result<(), Box<dyn Error>> {
    let mut packed = package(bundle).pack();
    if Package::unpack(&packed).is_none() {
        return Err("the phone would refuse this app: see its limits in CONTRIBUTING.md".into());
    }
    if let Some(key) = key {
        packed = signed(&packed, &read_key(Path::new(key))?)?;
    }
    fs::write(file, packed)?;
    Ok(())
}

fn pack_phone(folder: &Path) -> Result<(), Box<dyn Error>> {
    let mut parts = Saved::new();
    parts.insert("kit".to_owned(), Program::system(&KIT)?.pack());
    parts.insert("home".to_owned(), build(&home()?, &[HOME_KIT])?.pack());
    fs::write(folder.join("system.pack"), pack(&parts))?;
    let mut parts = Saved::new();
    for (id, app) in built_in()?.iter().enumerate() {
        parts.insert(format!("{id:03}"), package(app).pack());
    }
    fs::write(folder.join("apps.pack"), pack(&parts))?;
    Ok(())
}

fn tap(device: &mut impl Device, points: &[Point]) -> Result<(), Box<dyn Error>> {
    for &point in points {
        device.advance(SETTLED)?;
        device.touch(Touch::Down(point))?;
        device.touch(Touch::Up(point))?;
    }
    Ok(())
}

fn prepare(device: &mut impl Device, options: &Options) -> Result<(), Box<dyn Error>> {
    tap(device, &options.taps)?;
    let mut left = options.after;
    while left > 0 {
        let step = device
            .next_change()
            .map_or(left, |change| change.max(MILLISECONDS_PER_FRAME));
        let step = step.min(left);
        if options.reach == Reach::Real {
            thread::sleep(Duration::from_millis(step.into()));
        }
        device.advance(step)?;
        left -= step;
    }
    device.finish()?;
    Ok(())
}

fn show(device: &mut impl Device, options: &Options) -> Result<(), Box<dyn Error>> {
    prepare(device, options)?;
    if let Some(picture) = &options.picture {
        device.take_damage();
        let is_plain = Path::new(picture).extension() == Some("ppm".as_ref());
        let encode = if is_plain { ppm::encode } else { png::encode };
        fs::write(picture, encode(device.canvas()))?;
        println!("Saved {picture}");
        return Ok(());
    }
    let server = Server::open(options.port)?;
    println!(
        "Open {} in a browser. Press Ctrl+C to stop.",
        server.address()
    );
    server.run(device)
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
    files: &mut BTreeMap<String, Vec<u8>>,
    file: Option<&str>,
    given: &[(String, Vec<u8>)],
) -> io::Result<()> {
    for request in app.take_requests() {
        println!("The app asks: {} {}", request.kind, request.text);
        if request.kind == "copy" {
            copied.clone_from(&request.text);
        } else if request.kind == "paste" {
            app.paste(copied).map_err(io::Error::other)?;
        } else if request.is_about_files() {
            app.answer_about_files(&request, files, true)
                .map_err(io::Error::other)?;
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
        phone: None,
        language: Language::English,
        speaks: false,
        given: Vec::new(),
        pack: None,
        key: None,
        new_key: None,
        sign: None,
        deliver: Vec::new(),
        serve: Vec::new(),
        reach: Reach::Simulated,
        authority: None,
        preview: None,
        is_simulated: false,
        has_widgets: false,
    };
    while let Some(word) = words.next() {
        let mut value = || words.next().ok_or_else(|| format!("{word} needs a value"));
        match word.as_str() {
            "--help" | "-h" => return Ok(None),
            "--phone" => {
                options.phone.get_or_insert(Start::AtHome);
            }
            "--lock" => options.phone = Some(Start::AtLock),
            "--vietnamese" => options.language = Language::Vietnamese,
            "--dark" => options.theme = Theme::Dark,
            "--widgets" => options.has_widgets = true,
            "--simulated" => options.is_simulated = true,
            "--port" => options.port = value()?.parse()?,
            "--tap" => options.taps.push(point(&value()?)?),
            "--after" => options.after = value()?.parse()?,
            "--speak" => options.speaks = true,
            "--give" => options.given.push(value()?),
            "--serve" => {
                options.phone.get_or_insert(Start::AtHome);
                options.serve.push(value()?);
            }
            "--online" => {
                options.phone.get_or_insert(Start::AtHome);
                options.reach = Reach::Real;
            }
            "--authority" => options.authority = Some(value()?),
            "--preview" => options.preview = Some(value()?),
            "--pack" => options.pack = Some(value()?),
            "--key" => options.key = Some(value()?),
            "--new-key" => options.new_key = Some(value()?),
            "--sign" => options.sign = Some(value()?),
            "--deliver" => {
                options.deliver.push((options.taps.len(), value()?));
                options.phone.get_or_insert(Start::AtHome);
            }
            "--keep" => options.keep = Some(value()?),
            "--picture" => options.picture = Some(value()?),
            _ if word.starts_with('-') => return Err(format!("unknown option {word}").into()),
            _ if options.app.is_empty() => options.app = word,
            _ => return Err("only one app can run at a time".into()),
        }
    }
    if options.phone.is_some() {
        if !options.app.is_empty() || options.speaks || options.keep.is_some() {
            return Err("--phone runs the phone's own apps, without --speak and --keep".into());
        }
        return Ok(Some(options));
    }
    let makes = options.new_key.is_some() || options.sign.is_some();
    Ok((makes || !options.app.is_empty()).then_some(options))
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
