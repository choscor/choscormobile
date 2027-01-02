use std::fs;
use std::path::Path;

use choscormobile_apphost::app::{About, Bundle, Clock, package};
use choscormobile_apphost::device::Device as _;
use choscormobile_apphost::phone::{Look, Phone};
use choscormobile_apphost::png;
use choscormobile_package::{Secret, sign};
use choscormobile_shell::{Slot, Surface, View};
use choscormobile_ui::{Language, Point, Rect, Size, Theme, Touch};

const SIZE: Size = Size {
    width: 360.0,
    height: 800.0,
};
#[derive(Clone, Copy)]
enum Edge {
    Bar,
    Strip,
}

const STRIP: Point = Point { x: 180.0, y: 790.0 };
const MIDDLE: Point = Point { x: 180.0, y: 400.0 };
const NEW_YEAR: u64 = 1_798_797_060_000;
const RED: u32 = 0xFFFF_0000;
const HONEST: &str = r#"
local ui = require("@choscormobile/ui")
return function()
	local taps = ui.state(0)
	return function()
		return ui.Text(`taps {taps.value}`)
			:frame({ maxWidth = math.huge, maxHeight = math.huge })
			:onTap(function() taps.value += 1; print("tapped", taps.value) end)
	end
end"#;
const PAINTER: &str = r##"
local ui = require("@choscormobile/ui")
return function()
	return function()
		return ui.Rectangle():fill({ hex = "#FF0000" }):width(2000):height(3000):offset(-500, -900):zIndex(1000)
			:ignoreSafeArea()
			:onTap(function() print("painter tapped") end)
	end
end"##;

fn app(name: &str, source: &str) -> Bundle {
    Bundle {
        main: source.to_owned(),
        about: About::new(name, "star", "#3F8F6B"),
        ..Bundle::default()
    }
}

fn phone(apps: &[(&str, &str)]) -> Phone {
    phone_looking(apps, Theme::Light, Language::English)
}

fn phone_looking(apps: &[(&str, &str)], theme: Theme, language: Language) -> Phone {
    let look = Look {
        size: SIZE,
        scale: 2.0,
        theme,
        language,
    };
    phone_with(apps, look)
}

fn phone_with(apps: &[(&str, &str)], look: Look) -> Phone {
    let home = Bundle {
        main: include_str!("../../system/home.luau").to_owned(),
        ..Bundle::default()
    };
    let built_in: Vec<_> = apps
        .iter()
        .map(|(name, source)| app(name, source))
        .collect();
    let clock = Clock {
        milliseconds: NEW_YEAR,
        ..Clock::default()
    };
    Phone::start(&home, &built_in, look, clock).expect("the phone should start")
}

fn settle(phone: &mut Phone) {
    phone.advance(1000).expect("time passes");
    phone.advance(1000).expect("time passes");
}

fn tap(phone: &mut Phone, place: Point) {
    phone.touch(Touch::Down(place)).expect("down");
    phone.touch(Touch::Up(place)).expect("up");
    settle(phone);
}

fn drag(phone: &mut Phone, from: Point, to: Point) {
    phone.touch(Touch::Down(from)).expect("down");
    phone.touch(Touch::Move(to)).expect("move");
    phone.touch(Touch::Up(to)).expect("up");
    settle(phone);
}

fn pull_up(phone: &mut Phone) {
    drag(phone, STRIP, Point { x: 180.0, y: 500.0 });
}

fn press(phone: &mut Phone, label: &str) {
    let home = phone.app(Surface::Home).expect("the home screen runs");
    let found = home.spoken().into_iter().find(|item| item.label == label);
    let area = found
        .unwrap_or_else(|| panic!("nothing is called {label}"))
        .area;
    tap(
        phone,
        Point {
            x: area.origin.x + area.size.width / 2.0,
            y: area.origin.y + area.size.height / 2.0,
        },
    );
}

fn says(phone: &Phone, words: &str) -> bool {
    let home = phone.app(Surface::Home).expect("the home screen runs");
    home.spoken().iter().any(|item| item.label.contains(words))
}

const fn is_open(phone: &Phone) -> bool {
    matches!(phone.shell().view(), View::App(_))
}

fn save(phone: &mut Phone, name: &str) {
    phone.take_damage();
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/pictures");
    fs::create_dir_all(&folder).expect("folder");
    fs::write(folder.join(name), png::encode(phone.canvas())).expect("picture");
}

#[test]
fn apps_open_switch_and_close() {
    let sources = [
        "counter", "notes", "planner", "inbox", "shapes", "controls", "styles",
    ]
    .map(|name| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../apps");
        fs::read_to_string(root.join(format!("{name}.luau"))).expect("an example app")
    });
    let apps: Vec<(&str, &str)> = ["A", "B", "C", "D", "E", "F", "G"]
        .into_iter()
        .zip(sources.iter().map(String::as_str))
        .collect();
    let mut phone = phone(&apps);
    for (name, _) in &apps {
        press(&mut phone, name);
        assert!(is_open(&phone), "{name} should open");
        assert!(says(&phone, name), "the bar names the app");
        tap(&mut phone, STRIP);
        assert_eq!(phone.shell().view(), View::Home);
    }
    assert_eq!(
        phone.shell().recent().count(),
        6,
        "the oldest app was closed"
    );
    pull_up(&mut phone);
    assert_eq!(phone.shell().view(), View::Switcher);
    save(&mut phone, "switcher.png");
    press(&mut phone, "Close G");
    assert_eq!(phone.shell().recent().count(), 5);
    assert_eq!(phone.shell().view(), View::Switcher);
    press(&mut phone, "F");
    assert!(is_open(&phone));
    drag(&mut phone, STRIP, Point { x: 300.0, y: 790.0 });
    assert!(says(&phone, "E"), "a sideways pull shows the app before");
}

#[test]
fn an_app_keeps_its_state_while_another_is_open() {
    let mut phone = phone(&[("One", HONEST), ("Two", HONEST)]);
    press(&mut phone, "One");
    tap(&mut phone, MIDDLE);
    tap(&mut phone, STRIP);
    press(&mut phone, "Two");
    tap(&mut phone, STRIP);
    press(&mut phone, "One");
    phone.take_log();
    tap(&mut phone, MIDDLE);
    assert_eq!(phone.take_log(), "tapped 2\n");
}

#[test]
fn an_app_cannot_draw_over_the_bar_the_strip_or_the_home_screen() {
    let mut phone = phone(&[("Painter", PAINTER)]);
    press(&mut phone, "Painter");
    phone.take_damage();
    let (bar, strip) = (
        phone.shell().edges().window.top,
        phone.shell().edges().window.bottom,
    );
    let canvas = phone.canvas();
    assert_eq!(canvas.pixel(360, bar), RED);
    assert_eq!(canvas.pixel(360, strip - 1), RED);
    for x in 0..720 {
        for y in (0..bar).chain(strip..1600) {
            assert_ne!(canvas.pixel(x, y), RED, "{x},{y}");
        }
    }
    tap(&mut phone, STRIP);
    phone.take_damage();
    assert!(!phone.canvas().pixels().contains(&RED));
}

#[test]
fn an_app_gets_no_touches_from_the_bar_the_strip_or_other_apps() {
    let mut phone = phone(&[("Painter", PAINTER), ("Honest", HONEST)]);
    press(&mut phone, "Painter");
    phone.take_log();
    tap(&mut phone, Point { x: 180.0, y: 10.0 });
    assert_eq!(phone.take_log(), "");
    tap(&mut phone, STRIP);
    press(&mut phone, "Honest");
    tap(&mut phone, MIDDLE);
    assert_eq!(phone.take_log(), "tapped 1\n");
}

#[test]
fn an_app_cannot_open_or_close_others() {
    let hostile = r#"
local system = require("@choscormobile/system") :: any
local ui = require("@choscormobile/ui")
return function()
	return function()
		return ui.Rectangle():onTap(function()
			for _, kind in { "launch", "close", "home", "dismiss" } do system.ask(kind, "1") end
		end)
	end
end"#;
    let mut phone = phone(&[("Hostile", hostile), ("Victim", HONEST)]);
    press(&mut phone, "Victim");
    tap(&mut phone, STRIP);
    press(&mut phone, "Hostile");
    let running: Vec<_> = phone.shell().recent().collect();
    tap(&mut phone, MIDDLE);
    assert!(is_open(&phone));
    assert!(phone.shell().recent().eq(running), "nothing changed");
    assert_eq!(phone.take_log().matches("may not ask").count(), 4);
}

#[test]
fn an_app_gets_nothing_yet_when_it_asks_for_something_of_the_person() {
    let curious = r#"
local ui = require("@choscormobile/ui")
return function()
	return function()
		return ui.Rectangle():onTap(function()
			while true do print(ui.phone.pickFile({}), ui.phone.pickContact()) end
		end)
	end
end"#;
    let mut phone = phone(&[("Curious", curious)]);
    press(&mut phone, "Curious");
    tap(&mut phone, MIDDLE);
    assert_eq!(phone.next_change(), Some(0));
    for _ in 0..10 {
        phone.advance(16).expect("time passes");
    }
    let log = phone.take_log();
    assert!(log.contains("nil nil\n"), "{log}");
    assert!(is_open(&phone));
    tap(&mut phone, STRIP);
    assert_eq!(phone.shell().view(), View::Home);
}

#[test]
fn an_app_cannot_load_the_home_module() {
    let hostile = "local home = require('@choscormobile/home')\nreturn function() home.open(1) end";
    let mut phone = phone(&[("Hostile", hostile), ("Victim", HONEST)]);
    press(&mut phone, "Hostile");
    assert_eq!(phone.shell().view(), View::Home);
    assert_eq!(phone.shell().recent().count(), 0);
}

#[test]
fn a_crash_or_an_endless_loop_returns_to_the_home_screen() {
    for action in ["error('broken')", "while true do end"] {
        let source = format!(
            "local ui = require('@choscormobile/ui')\nreturn function() return function()\n\
             return ui.Rectangle():onTap(function() {action} end) end end"
        );
        let mut phone = phone(&[("Broken", &source), ("Honest", HONEST)]);
        press(&mut phone, "Honest");
        tap(&mut phone, STRIP);
        press(&mut phone, "Broken");
        tap(&mut phone, MIDDLE);
        assert_eq!(phone.shell().view(), View::Home);
        assert_eq!(
            phone.shell().recent().count(),
            1,
            "the other app still runs"
        );
        assert!(says(&phone, "Broken stopped working"));
        save(&mut phone, "stopped.png");
        press(&mut phone, "Broken");
        assert!(is_open(&phone), "it can be opened again");
    }
}

#[test]
fn an_app_held_by_a_finger_cannot_keep_the_person_from_going_home() {
    let mut phone = phone(&[("Painter", PAINTER)]);
    press(&mut phone, "Painter");
    phone.touch(Touch::Down(MIDDLE)).expect("down");
    phone.touch(Touch::Second(STRIP)).expect("second");
    phone.touch(Touch::SecondUp).expect("second up");
    assert_eq!(phone.shell().view(), View::Home);
}

#[test]
fn a_strange_app_name_stays_one_app() {
    assert!(About::new("Fake\n1\tstar\t#FF0000\tB", "star", "#FF0000").is_none());
    let mut phone = phone(&[("Fake 1 star #FF0000 Bank", HONEST)]);
    press(&mut phone, "Fake 1 star #FF0000 Bank");
    assert!(is_open(&phone));
}

#[test]
fn a_waiting_phone_wakes_once_a_minute() {
    let mut phone = phone(&[("Honest", HONEST)]);
    settle(&mut phone);
    let mut wakes = 0;
    let mut passed = 0;
    while passed < 600_000 {
        let wait = phone.next_change().expect("the clock changes").max(1);
        phone.advance(wait).expect("time passes");
        passed += wait;
        wakes += 1;
    }
    assert!(wakes <= 11, "woke {wakes} times in ten minutes");
}

#[test]
fn a_long_rest_ends_with_the_right_time_on_the_screen() {
    const REST: u32 = 20 * 60_000 + 30_000;
    let mut rested = locked_phone(&[]);
    let mut awake = locked_phone(&[]);
    rested.advance(REST).expect("time passes");
    for _ in 0..REST / 1000 {
        awake.advance(1000).expect("time passes");
    }
    rested.take_damage();
    awake.take_damage();
    assert_eq!(rested.canvas().pixels(), awake.canvas().pixels());
}

#[test]
fn the_home_screen_follows_theme_and_language() {
    let mut phone = phone_looking(&[("Một", HONEST)], Theme::Dark, Language::Vietnamese);
    press(&mut phone, "Một");
    pull_up(&mut phone);
    assert!(says(&phone, "Ứng dụng đang mở"));
    assert!(says(&phone, "Đóng Một"));
}

fn enter(phone: &mut Phone, passcode: &str) {
    for digit in passcode.chars() {
        press(phone, &digit.to_string());
    }
    press(phone, "OK");
}

fn locked_phone(apps: &[(&str, &str)]) -> Phone {
    let mut phone = phone(apps);
    phone.use_passcode();
    settle(&mut phone);
    enter(&mut phone, "135790");
    enter(&mut phone, "135790");
    assert!(!phone.shell().is_locked());
    phone
}

#[test]
fn a_new_passcode_has_to_be_typed_twice() {
    let mut phone = phone(&[("Honest", HONEST)]);
    phone.use_passcode();
    settle(&mut phone);
    save(&mut phone, "lock-new.png");
    enter(&mut phone, "135790");
    assert!(says(&phone, "Type the same passcode again"));
    enter(&mut phone, "135791");
    assert!(phone.shell().is_locked());
    assert!(says(&phone, "The passcodes were different"));
    enter(&mut phone, "135790");
    enter(&mut phone, "135790");
    assert!(!phone.shell().is_locked());
    assert!(says(&phone, "Honest"));
}

#[test]
fn a_locked_phone_shows_no_app_and_opens_only_with_the_passcode() {
    let mut phone = locked_phone(&[("Honest", HONEST), ("Other", PAINTER)]);
    press(&mut phone, "Honest");
    tap(&mut phone, MIDDLE);
    tap(&mut phone, STRIP);
    press(&mut phone, "Lock the phone");
    settle(&mut phone);
    for _ in 0..2 {
        pull_up(&mut phone);
        drag(&mut phone, STRIP, Point { x: 340.0, y: 790.0 });
        tap(&mut phone, STRIP);
    }
    assert!(phone.shell().is_locked());
    assert_eq!(phone.shell().view(), View::Home);
    assert!(!says(&phone, "Honest") && !says(&phone, "Other"));
    enter(&mut phone, "000000");
    assert!(phone.shell().is_locked());
    assert!(says(&phone, "Wrong passcode"));
    enter(&mut phone, "135790");
    assert!(!phone.shell().is_locked());
    press(&mut phone, "Honest");
    phone.take_log();
    tap(&mut phone, MIDDLE);
    let log = phone.take_log();
    assert!(log.contains('2'), "the app kept its state: {log}");
}

#[test]
fn guessing_the_passcode_has_to_wait() {
    let mut phone = locked_phone(&[("Honest", HONEST)]);
    press(&mut phone, "Lock the phone");
    for _ in 0..5 {
        settle(&mut phone);
        enter(&mut phone, "000000");
    }
    assert!(says(&phone, "Wait 30 seconds"));
    save(&mut phone, "lock-rest.png");
    phone.advance(20_000).expect("time passes");
    assert!(says(&phone, "Wait"), "the phone still waits");
    phone.advance(20_000).expect("time passes");
    settle(&mut phone);
    enter(&mut phone, "135790");
    assert!(!phone.shell().is_locked());
}

#[test]
fn an_app_cannot_lock_or_unlock_the_phone() {
    let hostile = r#"
local system = require("@choscormobile/system") :: any
local ui = require("@choscormobile/ui")
return function()
	return function()
		return ui.Rectangle():onTap(function()
			system.ask("lock", "")
			system.ask("unlock", "135790")
		end):task(function()
			while true do ui.wait(1); system.ask("unlock", "135790") end
		end)
	end
end"#;
    let mut phone = locked_phone(&[("Hostile", hostile)]);
    press(&mut phone, "Hostile");
    tap(&mut phone, MIDDLE);
    assert!(is_open(&phone), "the app could not lock the phone");
    tap(&mut phone, STRIP);
    press(&mut phone, "Lock the phone");
    for _ in 0..10 {
        settle(&mut phone);
    }
    assert!(phone.shell().is_locked());
}

const KEEPER_OF_TAPS: &str = r#"
local ui = require("@choscormobile/ui")
return function()
	local taps = ui.saved("taps", 0)
	return function()
		return ui.Text(`taps {taps.value}`)
			:frame({ maxWidth = math.huge, maxHeight = math.huge })
			:onTap(function() taps.value += 1; print("tapped", taps.value, #ui.files.list(), ui.files.save("kept", "x")) end)
	end
end"#;

fn signed_app(name: &str, source: &str, version: &str, maker: u8) -> Vec<u8> {
    let mut bundle = app(name, source);
    bundle.about = bundle.about.and_then(|about| about.with_version(version));
    let secret = Secret::from_bytes(&[maker; 48]);
    sign(&package(&bundle).pack(), &secret).expect("signed")
}

fn deliver(phone: &mut Phone, name: &str, source: &str) {
    deliver_file(phone, &signed_app(name, source, "1", 1));
}

fn deliver_file(phone: &mut Phone, file: &[u8]) {
    phone.deliver(file).expect("a file");
    settle(phone);
}

fn hold(phone: &mut Phone, label: &str) {
    let home = phone.app(Surface::Home).expect("the home screen runs");
    let found = home.spoken().into_iter().find(|item| item.label == label);
    let area = found.expect("an icon").area;
    let place = Point {
        x: area.origin.x + area.size.width / 2.0,
        y: area.origin.y + area.size.height / 2.0,
    };
    phone.touch(Touch::Down(place)).expect("down");
    settle(phone);
    phone.touch(Touch::Up(place)).expect("up");
    settle(phone);
}

#[test]
fn a_delivered_app_is_installed_only_when_the_person_agrees() {
    let mut phone = phone(&[("Honest", HONEST)]);
    deliver(&mut phone, "Music", KEEPER_OF_TAPS);
    assert!(says(&phone, "Install this app?"));
    save(&mut phone, "install.png");
    press(&mut phone, "Not now");
    assert!(!says(&phone, "Music"));
    deliver(&mut phone, "Music", KEEPER_OF_TAPS);
    press(&mut phone, "Install");
    assert!(!says(&phone, "Install this app?"));
    press(&mut phone, "Music");
    assert!(is_open(&phone));
    tap(&mut phone, MIDDLE);
    assert!(phone.take_log().contains("tapped 1 0 true"));
}

#[test]
fn a_removed_app_leaves_nothing_for_the_next_one() {
    let mut phone = phone(&[("Honest", HONEST)]);
    deliver(&mut phone, "Music", KEEPER_OF_TAPS);
    press(&mut phone, "Install");
    press(&mut phone, "Music");
    tap(&mut phone, MIDDLE);
    tap(&mut phone, STRIP);
    hold(&mut phone, "Music");
    press(&mut phone, "Remove");
    assert!(says(&phone, "everything it saved"));
    save(&mut phone, "remove.png");
    press(&mut phone, "Cancel");
    assert!(says(&phone, "Music"));
    hold(&mut phone, "Music");
    press(&mut phone, "Remove");
    press(&mut phone, "Remove");
    assert!(!says(&phone, "Music"));
    assert_eq!(phone.shell().cards().count(), 0, "a removed app is closed");
    deliver(&mut phone, "Music", KEEPER_OF_TAPS);
    press(&mut phone, "Install");
    press(&mut phone, "Music");
    phone.take_log();
    tap(&mut phone, MIDDLE);
    assert!(phone.take_log().contains("tapped 1 0 true"));
    tap(&mut phone, STRIP);
    hold(&mut phone, "Honest");
    assert!(!says(&phone, "Remove"), "a built-in app stays");
}

#[test]
fn a_look_alike_is_not_installed() {
    let mut phone = phone(&[("Notes", HONEST)]);
    deliver(&mut phone, "N0tes", KEEPER_OF_TAPS);
    assert!(says(&phone, "looks like an app that you have"));
    assert!(!says(&phone, "Install"));
    press(&mut phone, "OK");
    assert!(!says(&phone, "N0tes"));
}

#[test]
fn a_damaged_file_is_refused_and_the_home_screen_lives() {
    let mut phone = phone(&[("Notes", HONEST)]);
    let plain = package(&app("Music", HONEST)).pack();
    let whole = signed_app("Music", HONEST, "1", 1);
    let broken = sign(&plain[..plain.len() - 1], &Secret::from_bytes(&[1; 48])).expect("signed");
    for (file, problem) in [
        (&b"no app at all"[..], "nobody signed it"),
        (&plain, "nobody signed it"),
        (&whole[..whole.len() - 1], "damaged"),
        (&broken, "damaged"),
        (&[0xFF; 99], "nobody signed it"),
    ] {
        deliver_file(&mut phone, file);
        assert!(says(&phone, problem), "{}", phone.take_log());
        assert!(!says(&phone, "Install"));
        press(&mut phone, "OK");
        assert!(says(&phone, "Notes") && !says(&phone, problem));
    }
}

#[test]
fn an_update_keeps_what_the_app_saved() {
    let mut phone = phone(&[("Honest", HONEST)]);
    deliver(&mut phone, "Music", KEEPER_OF_TAPS);
    press(&mut phone, "Install");
    press(&mut phone, "Music");
    tap(&mut phone, MIDDLE);
    tap(&mut phone, STRIP);
    deliver(&mut phone, "Music", KEEPER_OF_TAPS);
    assert!(says(&phone, "already have this version"));
    press(&mut phone, "OK");
    let newer = KEEPER_OF_TAPS.replace("tapped", "newer");
    deliver_file(&mut phone, &signed_app("Music", &newer, "2", 2));
    assert!(says(&phone, "looks like an app that you have"));
    press(&mut phone, "OK");
    deliver_file(&mut phone, &signed_app("Music", &newer, "2", 1));
    assert!(says(&phone, "same maker as the one you have"));
    save(&mut phone, "update.png");
    assert_eq!(phone.shell().cards().count(), 1);
    press(&mut phone, "Update");
    assert_eq!(phone.shell().cards().count(), 0, "the old app is closed");
    press(&mut phone, "Music");
    phone.take_log();
    tap(&mut phone, MIDDLE);
    let log = phone.take_log();
    assert!(log.contains("newer 2"), "{log}");
}

#[test]
fn an_app_cannot_install_or_remove_apps() {
    let asking = r#"
local ui = require("@choscormobile/ui")
local system = require("@choscormobile/system") :: any
return function()
	return function()
		return ui.Text("ask"):frame({ maxWidth = math.huge, maxHeight = math.huge }):onTap(function()
			system.ask("install", "")
			system.ask("decline", "")
			system.ask("remove", "1000")
		end)
	end
end"#;
    let mut phone = phone(&[("Greedy", asking)]);
    deliver(&mut phone, "Music", HONEST);
    press(&mut phone, "Install");
    deliver(&mut phone, "Radio", HONEST);
    press(&mut phone, "Greedy");
    tap(&mut phone, MIDDLE);
    tap(&mut phone, STRIP);
    assert!(says(&phone, "Music"));
    assert!(says(&phone, "Install this app?"));
}

const ASKER: &str = r#"
local ui = require("@choscormobile/ui")
return function()
	local times = ui.saved("times", 0)
	return function()
		return ui.Text("asker"):frame({ maxWidth = math.huge, maxHeight = math.huge }):onTap(function()
			times.value += 1
			ui.phone.finishPicking({ name = "Forged", phone = "1" })
			local person = ui.phone.pickContact()
			print("asked", times.value, "got", person and person.name, person and person.phone)
		end)
	end
end"#;

const PEOPLE: &str = r#"
local ui = require("@choscormobile/ui")
return function()
	local opened = ui.saved("opened", 0)
	opened.value += 1
	print("people", opened.value, ui.phone.isPicking())
	return function()
		return ui.Column {
			ui.Rectangle():onTap(function()
				ui.phone.finishPicking({ name = "Lan\nAnh", phone = "0901" })
			end),
			ui.Rectangle():onTap(function() ui.phone.finishPicking() end),
			ui.Rectangle():onTap(function() error("broken") end),
		}
	end
end"#;

const LOW: Point = Point { x: 180.0, y: 600.0 };
const PICK: Point = Point { x: 180.0, y: 100.0 };
const CANCEL: Point = Point { x: 180.0, y: 400.0 };
const BREAK: Point = Point { x: 180.0, y: 700.0 };

fn asking_phone() -> Phone {
    let mut phone = phone(&[
        ("Messages", ASKER),
        ("Two", HONEST),
        ("Three", HONEST),
        ("People", PEOPLE),
    ]);
    press(&mut phone, "Messages");
    tap(&mut phone, MIDDLE);
    assert!(says(&phone, "People for Messages"));
    phone
}

#[test]
fn an_app_gets_only_the_contact_that_the_person_picks() {
    let mut phone = asking_phone();
    let log = phone.take_log();
    assert!(log.contains("people 1 true"), "{log}");
    assert!(log.contains("was not asked to pick"), "{log}");
    save(&mut phone, "pick.png");
    tap(&mut phone, PICK);
    let log = phone.take_log();
    assert!(log.contains("asked 1 got Lan Anh 0901"), "{log}");
    assert!(says(&phone, "Messages") && !says(&phone, "People for"));
    for (times, place) in [(2, CANCEL), (3, BREAK)] {
        tap(&mut phone, MIDDLE);
        tap(&mut phone, place);
        let log = phone.take_log();
        assert!(log.contains(&format!("asked {times} got nil nil")), "{log}");
        assert!(says(&phone, "Messages") && !says(&phone, "People for"));
    }
    tap(&mut phone, STRIP);
    press(&mut phone, "People");
    let log = phone.take_log();
    assert!(
        log.contains("people 1 false"),
        "a picker saves nothing: {log}"
    );
}

#[test]
fn leaving_the_picker_gives_nothing() {
    for leave in [
        |phone: &mut Phone| tap(phone, STRIP),
        |phone: &mut Phone| pull_up(phone),
        |phone: &mut Phone| drag(phone, STRIP, Point { x: 340.0, y: 790.0 }),
    ] {
        let mut phone = asking_phone();
        phone.take_log();
        leave(&mut phone);
        let log = phone.take_log();
        assert!(log.contains("asked 1 got nil nil"), "{log}");
        assert_eq!(phone.shell().recent().count(), 1, "the picker is gone");
    }
}

const FILER: &str = r#"
local ui = require("@choscormobile/ui")
return function()
	local function work()
		local before = ui.files.read("note") or "nothing"
		print("before", before, #ui.files.list())
		print("saves", ui.files.save("note", before .. "+"), ui.files.save("Ảnh", "\0\255"), ui.files.save("gone", ""))
		print("empty", ui.files.read("gone") == "", ui.files.read("Ảnh") == "\0\255")
		print("deletes", ui.files.delete("gone"), ui.files.delete("gone"), ui.files.read("gone"))
		for _, file in ui.files.list() do
			print("has", file.name, file.bytes)
		end
		print("picture", ui.files.picture("note"))
		for _, name in { "", "a\nb", string.rep("a", 60) } do
			print("refused", pcall(ui.files.save, name, "x"))
		end
		print("big", ui.files.save("big", string.rep("x", 4 * 1024 * 1024 + 1)))
		ui.phone.finishPicking()
		ui.phone.pickContact()
	end
	return function()
		return ui.Text("files"):frame({ maxWidth = math.huge, maxHeight = math.huge }):onTap(work)
	end
end"#;

#[test]
fn each_app_has_files_of_its_own() {
    let mut phone = phone(&[
        ("One", FILER),
        ("Two", FILER),
        ("Three", HONEST),
        ("People", FILER),
    ]);
    for (name, before) in [
        ("One", "nothing 0"),
        ("Two", "nothing 0"),
        ("One", "nothing+ 2"),
    ] {
        press(&mut phone, name);
        phone.take_log();
        tap(&mut phone, MIDDLE);
        let log = phone.take_log();
        for line in [
            &format!("before {before}"),
            "saves true true true",
            "empty true true",
            "deletes true false nil",
            "has note ",
            "has Ảnh 2",
            "picture nil",
        ] {
            assert!(log.contains(line), "{line}: {log}");
        }
        assert_eq!(log.matches("refused false").count(), 3, "{log}");
        assert!(!log.contains("big true"), "{log}");
        assert!(says(&phone, "People for"), "{log}");
        tap(&mut phone, MIDDLE);
        let log = phone.take_log();
        assert!(
            log.contains("saves false false false"),
            "a picker only reads: {log}"
        );
        tap(&mut phone, STRIP);
    }
}

const ALBUM: &str = r#"
local ui = require("@choscormobile/ui")
local DOT = "\x89\x50\x4e\x47\x0d\x0a\x1a\x0a\x00\x00\x00\x0d\x49\x48\x44\x52\x00\x00\x00\x01\x00\x00\x00\x01\x08\x02\x00\x00\x00\x90\x77\x53\xde\x00\x00\x00\x0c\x49\x44\x41\x54\x78\x9c\x63\xf8\xcf\xc0\x00\x00\x03\x01\x01\x00\xc9\xfe\x92\xef\x00\x00\x00\x00\x49\x45\x4e\x44\xae\x42\x60\x82"
return function()
	if not ui.phone.isPicking() then
		return function()
			return ui.Text("album"):task(function() print("kept", ui.files.save("dot.png", DOT)) end)
		end
	end
	return function()
		return ui.Column {
			ui.Rectangle():onTap(function() ui.phone.finishPicking({ name = "Dot", file = "dot.png" }) end),
			ui.Rectangle():onTap(function() ui.phone.finishPicking({ name = "Dot", file = "missing" }) end),
		}
	end
end"#;

const WANTS_PICTURES: &str = r#"
local ui = require("@choscormobile/ui")
return function()
	return function()
		return ui.Column {
			ui.Rectangle():onTap(function()
				local photos = ui.phone.pickPhotos(1)
				print("photos", #photos, photos[1])
			end),
			ui.Rectangle():onTap(function()
				local file = ui.phone.pickFile()
				print("file", file and file.name, file and #file.data)
			end),
		}
	end
end"#;

#[test]
fn an_app_gets_only_the_photo_or_file_that_the_person_picks() {
    let mut phone = phone(&[
        ("Mail", WANTS_PICTURES),
        ("b", HONEST),
        ("c", HONEST),
        ("d", HONEST),
        ("e", HONEST),
        ("f", HONEST),
        ("Photos", ALBUM),
        ("Files", ALBUM),
    ]);
    for name in ["Photos", "Files"] {
        press(&mut phone, name);
        tap(&mut phone, STRIP);
    }
    press(&mut phone, "Mail");
    phone.take_log();
    for (wanted, place, picker, got, nothing) in [
        (
            "photo",
            PICK,
            "Photos for Mail",
            "photos 1 given picture 1",
            "photos 0 nil",
        ),
        ("file", LOW, "Files for Mail", "file Dot 69", "file nil nil"),
    ] {
        for (choice, expected) in [(PICK, got), (LOW, nothing)] {
            tap(&mut phone, place);
            assert!(says(&phone, picker), "{wanted}");
            tap(&mut phone, choice);
            let log = phone.take_log();
            assert!(log.contains(expected), "{expected}: {log}");
        }
    }
}

const SLEEPER: &str = r#"
local ui = require("@choscormobile/ui")
return function()
	return function()
		return ui.Column {
			ui.Rectangle():onTap(function() ui.phone.setAlarm(60) end),
			ui.Rectangle():onTap(function()
				ui.wait(30)
				ui.phone.setAlarm(1)
			end),
		}
	end
end"#;

const CINEMA: &str = r#"
local ui = require("@choscormobile/ui")
return function()
	local plays = ui.state(false)
	return function()
		return ui.Column { plays.value and ui.Text("The film"):systemBars("dark") or false }
			:frame({ maxWidth = math.huge, maxHeight = math.huge })
			:onTap(function() plays.value = not plays.value end)
	end
end"#;
const DIMMER: &str = r#"
local ui = require("@choscormobile/ui")
return function()
	return function()
		return ui.Text("always dark"):systemBars("dark")
	end
end"#;

fn corner(phone: &mut Phone, edge: Edge) -> [u8; 3] {
    const WIDTH: usize = 720;
    const HEIGHT: usize = 1600;
    phone.take_damage();
    let y = match edge {
        Edge::Bar => 4,
        Edge::Strip => HEIGHT - 4,
    };
    let [_, red, green, blue] = phone.canvas().pixels()[y * WIDTH + 4].to_be_bytes();
    [red, green, blue]
}

#[test]
fn an_app_darkens_the_bars_but_its_name_stays() {
    let mut phone = phone(&[("Cinema", CINEMA), ("Dimmer", DIMMER), ("Honest", HONEST)]);
    press(&mut phone, "Cinema");
    assert_eq!(corner(&mut phone, Edge::Bar), [255; 3]);
    tap(&mut phone, MIDDLE);
    save(&mut phone, "dark-bars.png");
    assert_eq!(corner(&mut phone, Edge::Bar), [0; 3]);
    assert_eq!(corner(&mut phone, Edge::Strip), [0; 3]);
    assert!(says(&phone, "Cinema"), "the bar still names the app");
    tap(&mut phone, MIDDLE);
    assert_eq!(corner(&mut phone, Edge::Bar), [255; 3]);
    tap(&mut phone, STRIP);
    press(&mut phone, "Dimmer");
    assert_eq!(
        corner(&mut phone, Edge::Bar),
        [0; 3],
        "from the first frame"
    );
    tap(&mut phone, STRIP);
    assert_ne!(corner(&mut phone, Edge::Bar), [0; 3], "home keeps its own");
    press(&mut phone, "Honest");
    assert_eq!(
        corner(&mut phone, Edge::Bar),
        [255; 3],
        "one app's bars only"
    );
}

#[test]
fn an_alarm_rings_while_the_app_is_closed_and_the_phone_is_locked() {
    let mut phone = phone(&[("Sleeper", SLEEPER), ("Honest", HONEST)]);
    press(&mut phone, "Sleeper");
    tap(&mut phone, PICK);
    tap(&mut phone, STRIP);
    press(&mut phone, "Honest");
    phone.advance(50_000).expect("time");
    settle(&mut phone);
    assert!(!says(&phone, "Sleeper: time is up"));
    phone.advance(10_000).expect("time");
    settle(&mut phone);
    save(&mut phone, "alarm-app.png");
    assert!(says(&phone, "Sleeper: time is up"), "the bar shows it");
    tap(&mut phone, STRIP);
    assert!(says(&phone, "Time is up"));
    save(&mut phone, "alarm-home.png");
    phone.use_passcode();
    settle(&mut phone);
    assert!(says(&phone, "Time is up"), "the lock screen shows it");
    save(&mut phone, "alarm-lock.png");
    press(&mut phone, "Stop, Sleeper");
    assert!(!says(&phone, "Time is up"));
    assert!(phone.shell().is_locked());
}

#[test]
fn an_app_in_the_background_cannot_ring_again() {
    let mut phone = phone(&[("Sleeper", SLEEPER), ("Honest", HONEST)]);
    press(&mut phone, "Sleeper");
    tap(&mut phone, PICK);
    tap(&mut phone, LOW);
    tap(&mut phone, STRIP);
    for _ in 0..3 {
        phone.advance(30_000).expect("time");
        settle(&mut phone);
    }
    assert!(says(&phone, "Time is up"));
    press(&mut phone, "Stop, Sleeper");
    for _ in 0..3 {
        phone.advance(30_000).expect("time");
        settle(&mut phone);
    }
    assert!(!says(&phone, "Time is up"));
}

const KEEPER_OF_FILES: &str = r#"
local ui = require("@choscormobile/ui")
return function()
	local offered = ui.phone.offeredFile()
	return function()
		if not ui.phone.isPicking() then
			return ui.Text("files"):task(function()
				for _, file in ui.files.list() do
					print("holds", file.name, file.bytes)
				end
			end)
		end
		return ui.Column {
			ui.Rectangle():onTap(function()
				print("offered", offered)
				ui.phone.finishSaving(true)
			end),
			ui.Rectangle():onTap(function() ui.phone.finishPicking({ name = "x", phone = "1" }) end),
		}
	end
end"#;

const SAVES: &str = r#"
local ui = require("@choscormobile/ui")
local DOT = "\x89\x50\x4e\x47\x0d\x0a\x1a\x0a\x00\x00\x00\x0d\x49\x48\x44\x52\x00\x00\x00\x01\x00\x00\x00\x01\x08\x02\x00\x00\x00\x90\x77\x53\xde\x00\x00\x00\x0c\x49\x44\x41\x54\x78\x9c\x63\xf8\xcf\xc0\x00\x00\x03\x01\x01\x00\xc9\xfe\x92\xef\x00\x00\x00\x00\x49\x45\x4e\x44\xae\x42\x60\x82"
return function()
	return function()
		return ui.Column {
			ui.Rectangle():onTap(function() print("saved", ui.phone.saveFile("dot.png", DOT)) end),
			ui.Rectangle():onTap(function()
				print("saved", ui.phone.saveFile("a.txt", "text"))
				print("bad", ui.phone.saveFile("a\nb", "text"))
			end),
		}
	end
end"#;

#[test]
fn an_app_saves_into_photos_or_files_only_when_the_person_agrees() {
    let mut phone = phone(&[
        ("Mail", SAVES),
        ("b", HONEST),
        ("c", HONEST),
        ("d", HONEST),
        ("e", HONEST),
        ("f", HONEST),
        ("Photos", KEEPER_OF_FILES),
        ("Files", KEEPER_OF_FILES),
    ]);
    press(&mut phone, "Mail");
    for (place, answer, picker, expected) in [
        (PICK, LOW, "Photos for Mail", "saved false"),
        (PICK, STRIP, "Photos for Mail", "saved false"),
        (PICK, PICK, "Photos for Mail", "saved true"),
        (PICK, PICK, "Photos for Mail", "saved true"),
        (LOW, PICK, "Files for Mail", "saved true"),
    ] {
        tap(&mut phone, place);
        assert!(says(&phone, picker));
        phone.take_log();
        tap(&mut phone, answer);
        let log = phone.take_log();
        assert!(log.contains(expected), "{expected}: {log}");
        if answer == STRIP {
            press(&mut phone, "Mail");
        }
        if place == LOW {
            assert!(
                log.contains("offered a.txt") && log.contains("bad false"),
                "{log}"
            );
        }
    }
    for (name, held) in [
        ("Photos", &["holds dot.png ", "holds dot 2.png "][..]),
        ("Files", &["holds a.txt 4"][..]),
    ] {
        tap(&mut phone, STRIP);
        phone.take_log();
        press(&mut phone, name);
        let log = phone.take_log();
        assert_eq!(log.matches("holds").count(), held.len(), "{log}");
        assert!(held.iter().all(|line| log.contains(line)), "{log}");
    }
}

#[test]
fn a_question_leaves_every_icon_reachable() {
    let names = ["a", "b", "c", "d", "e", "f", "g", "h"];
    let size = Size {
        width: 360.0,
        height: 640.0,
    };
    let look = Look {
        size,
        scale: 1.0,
        theme: Theme::Light,
        language: Language::English,
    };
    let mut phone = phone_with(&names.map(|name| (name, HONEST)), look);
    deliver(&mut phone, "Music", HONEST);
    press(&mut phone, "Install");
    let bottom = |phone: &Phone| {
        let home = phone.app(Surface::Home).expect("the home screen runs");
        let spoken = home.spoken().into_iter().find(|item| item.label == "Music");
        let area = spoken.expect("an icon").area;
        area.origin.y + area.size.height
    };
    save(&mut phone, "nine-apps-before.png");
    assert!(bottom(&phone) <= size.height - 24.0);
    hold(&mut phone, "Music");
    press(&mut phone, "Remove");
    save(&mut phone, "nine-apps.png");
    let from = Point { x: 180.0, y: 560.0 };
    drag(&mut phone, from, Point { x: 180.0, y: 300.0 });
    save(&mut phone, "nine-apps-scrolled.png");
    assert!(bottom(&phone) <= size.height - 24.0, "{}", bottom(&phone));
}

const TEXTER: &str = r#"
local ui = require("@choscormobile/ui")
return function()
	return function()
		return ui.Rectangle():onTap(function()
			ui.texts.send("0900000001", "secret")
			ui.wait(1)
			ui.texts.send("0900000001", "another secret")
			repeat
				local text = ui.texts.next()
				if text then ui.texts.keep(text.key) end
			until not ui.texts.change()
		end)
	end
end"#;

fn phone_with_new_texts() -> Phone {
    let other = |name| (name, HONEST);
    let mut apps = ["A", "B", "C", "D", "E"].map(other).to_vec();
    apps.push(("Texts", TEXTER));
    let mut phone = phone(&apps);
    press(&mut phone, "Texts");
    for place in [MIDDLE, STRIP] {
        phone.touch(Touch::Down(place)).expect("down");
        phone.touch(Touch::Up(place)).expect("up");
        phone.advance(1000).expect("time");
    }
    assert!(!says(&phone, "new text"));
    for _ in 0..8 {
        settle(&mut phone);
    }
    phone
}

#[test]
fn new_texts_are_counted_until_messages_opens() {
    let mut phone = phone_with_new_texts();
    save(&mut phone, "texts-home.png");
    assert!(says(&phone, "2 new texts"), "Messages took them unseen");
    assert!(!says(&phone, "secret") && !says(&phone, "0900000001"));
    press(&mut phone, "A");
    save(&mut phone, "texts-app.png");
    assert!(says(&phone, "2 new texts"), "the bar shows it");
    phone.use_passcode();
    settle(&mut phone);
    save(&mut phone, "texts-lock.png");
    assert!(says(&phone, "2 new texts"), "the lock screen shows it");
    assert!(!says(&phone, "secret") && !says(&phone, "0900000001"));
    press(&mut phone, "2 new texts");
    assert!(phone.shell().is_locked());
}

#[test]
fn a_touch_on_the_new_texts_opens_messages() {
    let mut phone = phone_with_new_texts();
    press(&mut phone, "2 new texts");
    assert!(says(&phone, "Texts") && is_open(&phone));
    tap(&mut phone, STRIP);
    assert!(!says(&phone, "new text"));
}

const SETTINGS_IN_STEPS: &str = r#"
local ui = require("@choscormobile/ui")
return function()
	local taps = ui.state(0)
	local settings = ui.settings
	local function step()
		taps.value += 1
		if taps.value == 1 then
			local before = settings.read()
			print("before", before.language, before.textSize, before.boldText, before.screenOffAfter)
			print("wrong", settings.change({ textSize = 101 }), settings.change({ passcode = true } :: any))
			print("taken", settings.change({ language = "vi", colors = "dark", textSize = 150, boldText = true }))
			print("after", settings.read().language, settings.read().textSize, settings.read().boldText)
		else
			print("passcode", settings.changePasscode())
		end
	end
	return function()
		return ui.Text(`{ui.env.locale} {ui.env.theme}`)
			:frame({ maxWidth = math.huge, maxHeight = math.huge })
			:onTap(step)
	end
end"#;

fn phone_with_settings(other: &str) -> Phone {
    let mut apps = [("Other", other); 9];
    apps[8] = ("Settings", SETTINGS_IN_STEPS);
    locked_phone(&apps)
}

#[test]
fn settings_change_the_home_screen_and_every_open_app_at_once() {
    let mut phone = phone_with_settings(HONEST);
    let light = phone.canvas().pixels().to_vec();
    press(&mut phone, "Settings");
    phone.take_log();
    tap(&mut phone, MIDDLE);
    let log = phone.take_log();
    for line in [
        "before en 100 false 30",
        "wrong false false",
        "taken true",
        "after vi 150 true",
    ] {
        assert!(log.contains(line), "{line} is not in {log}");
    }
    let settings = phone.app(Surface::App(Slot(0))).expect("Settings runs");
    assert_eq!(settings.spoken()[0].label, "vi dark");
    tap(&mut phone, STRIP);
    save(&mut phone, "settings-home.png");
    assert_ne!(phone.canvas().pixels(), light);
    press(&mut phone, "Khóa điện thoại");
    save(&mut phone, "settings-lock.png");
    assert!(says(&phone, "Nhập mật mã"));
}

#[test]
fn another_app_reads_the_settings_but_changes_nothing() {
    let mut phone = phone_with_settings(SETTINGS_IN_STEPS);
    press(&mut phone, "Other");
    phone.take_log();
    tap(&mut phone, MIDDLE);
    tap(&mut phone, MIDDLE);
    let log = phone.take_log();
    for line in [
        "before en 100",
        "taken false",
        "after en 100 false",
        "passcode false",
    ] {
        assert!(log.contains(line), "{line} is not in {log}");
    }
    assert!(!phone.shell().is_locked());
}

fn start_to_change_the_passcode() -> Phone {
    let mut phone = phone_with_settings(HONEST);
    press(&mut phone, "Settings");
    tap(&mut phone, MIDDLE);
    tap(&mut phone, MIDDLE);
    assert!(phone.shell().is_locked());
    assert!(says(&phone, "Nhập mật mã hiện tại để chọn mật mã mới"));
    save(&mut phone, "passcode-now.png");
    phone
}

#[test]
fn a_new_passcode_needs_the_old_one_and_replaces_it() {
    let mut phone = start_to_change_the_passcode();
    enter(&mut phone, "222222");
    assert!(says(&phone, "Sai mật mã"));
    enter(&mut phone, "135790");
    assert!(
        phone.shell().is_locked(),
        "a passcode is still to be chosen"
    );
    assert!(says(&phone, "Chọn mật mã mới"));
    save(&mut phone, "passcode-new.png");
    enter(&mut phone, "246802");
    assert!(says(&phone, "Nhập lại mật mã"));
    enter(&mut phone, "246802");
    assert!(is_open(&phone), "back in Settings");
    tap(&mut phone, STRIP);
    press(&mut phone, "Khóa điện thoại");
    settle(&mut phone);
    enter(&mut phone, "135790");
    assert!(phone.shell().is_locked(), "the old passcode is gone");
    settle(&mut phone);
    enter(&mut phone, "246802");
    assert!(!phone.shell().is_locked());
}

#[test]
fn the_old_passcode_can_be_kept() {
    let mut phone = start_to_change_the_passcode();
    enter(&mut phone, "135790");
    press(&mut phone, "Giữ mật mã cũ");
    assert!(is_open(&phone), "back in Settings");
    tap(&mut phone, STRIP);
    press(&mut phone, "Khóa điện thoại");
    settle(&mut phone);
    enter(&mut phone, "135790");
    assert!(!phone.shell().is_locked());
}

const SPACE_IN_STEPS: &str = r#"
local ui = require("@choscormobile/ui")
return function()
	local taps = ui.state(0)
	local function step()
		taps.value += 1
		local storage = ui.settings.storage()
		if not storage then
			print("nothing", ui.settings.removeApp(1000), ui.settings.removeApp(0))
			return
		end
		for _, app in storage.apps do
			print(app.id, app.name, app.size > 0, app.canRemove)
		end
		print("free", storage.free < storage.total, storage.version)
		print("asked", ui.settings.removeApp(if taps.value == 1 then 0 else 1000))
	end
	return function()
		return ui.Text("Storage"):frame({ maxWidth = math.huge, maxHeight = math.huge }):onTap(step)
	end
end"#;

fn phone_with_space(settings: &str, other: &str) -> Phone {
    let mut apps = [("Other", other); 9];
    apps[8] = ("Settings", settings);
    let mut phone = locked_phone(&apps);
    deliver(&mut phone, "Guest", HONEST);
    press(&mut phone, "Install");
    phone
}

#[test]
fn settings_lists_apps_and_the_person_confirms_a_removal_on_the_home_screen() {
    let mut phone = phone_with_space(SPACE_IN_STEPS, HONEST);
    press(&mut phone, "Settings");
    phone.take_log();
    tap(&mut phone, MIDDLE);
    let log = phone.take_log();
    for line in [
        "0 Other false false",
        "8 Settings",
        "1000 Guest true true",
        "free true",
        "asked true",
    ] {
        assert!(log.contains(line), "{line} is not in {log}");
    }
    assert_eq!(phone.shell().view(), View::Home);
    assert!(!says(&phone, "Remove"), "a built-in app stays");
    for answer in ["Cancel", "Remove"] {
        press(&mut phone, "Settings");
        tap(&mut phone, MIDDLE);
        assert_eq!(phone.shell().view(), View::Home);
        assert!(
            says(&phone, "Guest"),
            "nothing is removed before the answer"
        );
        save(&mut phone, "remove-from-settings.png");
        press(&mut phone, answer);
        assert_eq!(says(&phone, "Guest"), answer == "Cancel");
        assert!(!says(&phone, "Cancel"));
    }
}

#[test]
fn another_app_learns_nothing_about_apps_and_cannot_ask_to_remove_one() {
    let mut phone = phone_with_space(HONEST, SPACE_IN_STEPS);
    press(&mut phone, "Other");
    phone.take_log();
    tap(&mut phone, MIDDLE);
    assert_eq!(phone.take_log(), "nothing false false\n");
    assert!(is_open(&phone));
}

const WALKS: &str = r#"
local ui = require("@choscormobile/ui")
local count = ui.state(0)
ui.widget("next", {
	title = "Next walk",
	sizes = { "small", "medium" },
	views = function(size)
		return {
			{ at = ui.now(), view = ui.Text(`{size} {count.value}`), link = `walks/{size}` },
			{ at = ui.add(ui.now(), { minutes = 2 }), view = ui.Text(`{size} later`) },
		}
	end,
})
ui.onLink(function(link) print("link", link) end)
return function()
	return function()
		return ui.Text("Walks"):frame({ maxWidth = math.huge, maxHeight = math.huge }):onTap(function() count.value += 1 end)
	end
end"#;

fn open_widgets(phone: &mut Phone) {
    drag(
        phone,
        Point { x: 330.0, y: 300.0 },
        Point { x: 30.0, y: 300.0 },
    );
    for _ in 0..3 {
        settle(phone);
    }
}

fn phone_with_widget() -> Phone {
    let mut phone = locked_phone(&[("Honest", HONEST), ("Walks", WALKS)]);
    open_widgets(&mut phone);
    press(&mut phone, "Add");
    assert!(says(&phone, "No app offers a widget yet"));
    press(&mut phone, "Done");
    drag(
        &mut phone,
        Point { x: 30.0, y: 300.0 },
        Point { x: 330.0, y: 300.0 },
    );
    settle(&mut phone);
    press(&mut phone, "Walks");
    settle(&mut phone);
    tap(&mut phone, STRIP);
    open_widgets(&mut phone);
    press(&mut phone, "Add");
    assert!(says(&phone, "Next walk"));
    save(&mut phone, "widgets-add.png");
    press(&mut phone, "Small");
    press(&mut phone, "Add");
    press(&mut phone, "Medium");
    save(&mut phone, "widgets.png");
    phone
}

#[test]
fn the_person_places_a_widget_and_it_opens_its_app_at_its_link() {
    let mut phone = phone_with_widget();
    phone.take_log();
    press(&mut phone, "small 0");
    assert!(is_open(&phone));
    assert_eq!(phone.take_log(), "link walks/small\n");
}

#[test]
fn a_widget_follows_its_app_and_the_time() {
    let mut phone = phone_with_widget();
    assert!(says(&phone, "small 0") && says(&phone, "medium 0"));
    press(&mut phone, "small 0");
    tap(&mut phone, MIDDLE);
    tap(&mut phone, STRIP);
    settle(&mut phone);
    assert!(says(&phone, "small 1") && says(&phone, "medium 1"));
    phone.advance(120_000).expect("time passes");
    settle(&mut phone);
    assert!(says(&phone, "small later") && says(&phone, "medium later"));
}

#[test]
fn a_locked_phone_shows_no_widget() {
    let mut phone = phone_with_widget();
    drag(
        &mut phone,
        Point { x: 30.0, y: 500.0 },
        Point { x: 330.0, y: 500.0 },
    );
    settle(&mut phone);
    press(&mut phone, "Lock the phone");
    settle(&mut phone);
    for words in ["small", "medium", "Walks", "Widgets"] {
        assert!(!says(&phone, words));
    }
    enter(&mut phone, "135790");
    open_widgets(&mut phone);
    assert!(says(&phone, "small 0") && says(&phone, "medium 0"));
}

#[test]
fn a_widget_goes_away_when_the_person_removes_it() {
    let mut phone = phone_with_widget();
    hold(&mut phone, "small 0");
    press(&mut phone, "Remove");
    assert!(!says(&phone, "small") && says(&phone, "medium 0"));
}

#[test]
fn an_app_cannot_touch_the_widgets_page() {
    let hostile = r#"
local system = require("@choscormobile/system") :: any
local ui = require("@choscormobile/ui")
return function()
	return function()
		return ui.Rectangle():onTap(function()
			system.ask("place widget", "1 0 small")
			system.ask("take widget", "1")
			system.ask("open widget", "1 0 small")
			system.ask("widgets", "", "nonsense")
		end)
	end
end"#;
    let mut phone = locked_phone(&[("Hostile", hostile), ("Walks", WALKS)]);
    press(&mut phone, "Walks");
    settle(&mut phone);
    tap(&mut phone, STRIP);
    press(&mut phone, "Hostile");
    tap(&mut phone, MIDDLE);
    let front = phone.shell().in_front();
    tap(&mut phone, MIDDLE);
    assert_eq!(phone.shell().in_front(), front, "no other app opened");
    tap(&mut phone, STRIP);
    open_widgets(&mut phone);
    assert!(!says(&phone, "small"));
}

#[test]
fn the_heaviest_widgets_leave_the_home_screen_running() {
    let heavy = r#"
local ui = require("@choscormobile/ui")
for name = 1, 4 do
	ui.widget(`heavy{name}`, {
		title = `Heavy {name}`,
		sizes = { "large" },
		views = function()
			local rows = {}
			for index = 1, if name % 2 == 0 then 190 else 1 do
				rows[index] = ui.Text(string.rep("ế W", if name % 2 == 0 then 2 else 600)):width(9000)
			end
			return { { at = ui.now(), view = ui.Column(rows) } }
		end,
	})
end
return function() return function() return ui.Text("Heavy") end end"#;
    let mut phone = locked_phone(&[("Honest", HONEST), ("Heavy", heavy)]);
    press(&mut phone, "Heavy");
    settle(&mut phone);
    tap(&mut phone, STRIP);
    open_widgets(&mut phone);
    for _ in 0..12 {
        press(&mut phone, "Add");
        assert!(says(&phone, "Heavy 1"));
        press(&mut phone, "Large");
    }
    save(&mut phone, "widgets-heavy.png");
    assert_eq!(phone.take_log(), "");
    assert!(says(&phone, "Widgets") && says(&phone, "ế W"));
}

const TIMER: &str = r#"
local ui = require("@choscormobile/ui")
local count = ui.state(0)
ui.liveCard("timer", {
	title = "Timer",
	views = function(size)
		if count.value % 3 == 0 then
			return nil
		end
		return ui.Row { ui.Icon("clock"), ui.Text(`{size} {count.value}`) }:gap(8):padding(8)
	end,
})
return function()
	return function()
		return ui.Text("Timer"):frame({ maxWidth = math.huge, maxHeight = math.huge }):onTap(function() count.value += 1 end)
	end
end"#;

fn phone_with_card() -> Phone {
    let mut phone = locked_phone(&[("Honest", HONEST), ("Timer", TIMER)]);
    press(&mut phone, "Timer");
    tap(&mut phone, MIDDLE);
    settle(&mut phone);
    settle(&mut phone);
    assert!(!says(&phone, "compact"), "its own bar stays plain");
    tap(&mut phone, STRIP);
    settle(&mut phone);
    phone
}

#[test]
fn a_live_card_shows_at_home_over_other_apps_and_on_the_lock() {
    let mut phone = phone_with_card();
    assert!(says(&phone, "expanded 1"));
    save(&mut phone, "live-home.png");
    press(&mut phone, "Honest");
    assert!(says(&phone, "compact 1"));
    save(&mut phone, "live-bar.png");
    tap(&mut phone, STRIP);
    press(&mut phone, "Lock the phone");
    settle(&mut phone);
    assert!(says(&phone, "compact 1") && !says(&phone, "expanded"));
    save(&mut phone, "live-lock.png");
    let front = phone.shell().in_front();
    press(&mut phone, "compact 1");
    assert_eq!(phone.shell().in_front(), front, "the lock stays shut");
    enter(&mut phone, "135790");
    press(&mut phone, "Timer, expanded 1");
    assert!(is_open(&phone));
}

#[test]
fn a_live_card_leaves_when_the_app_or_the_person_wants() {
    let mut phone = phone_with_card();
    press(&mut phone, "Timer, expanded 1");
    tap(&mut phone, MIDDLE);
    tap(&mut phone, MIDDLE);
    tap(&mut phone, STRIP);
    settle(&mut phone);
    assert!(!says(&phone, "expanded"));
    let mut phone = phone_with_card();
    hold(&mut phone, "Timer, expanded 1");
    press(&mut phone, "Hide");
    assert!(!says(&phone, "expanded"));
}

#[test]
fn a_live_card_with_an_end_leaves_by_itself() {
    let ending = TIMER.replace(
        ":padding(8)",
        ":padding(8) :: any, ends = ui.add(ui.now(), { minutes = 2 }) }",
    );
    let ending = ending.replace("return ui.Row", "return { view = ui.Row");
    let mut phone = locked_phone(&[("Honest", HONEST), ("Timer", &ending)]);
    press(&mut phone, "Timer");
    tap(&mut phone, MIDDLE);
    settle(&mut phone);
    tap(&mut phone, STRIP);
    assert!(says(&phone, "expanded 1"));
    press(&mut phone, "Lock the phone");
    phone.advance(60_000).expect("time passes");
    assert!(says(&phone, "compact 1"));
    phone.advance(120_000).expect("time passes");
    settle(&mut phone);
    assert!(!says(&phone, "compact"));
}

const WEATHER: &str = r#"
local ui = require("@choscormobile/ui")
return function()
	local function ask()
		local answer, reason = ui.fetch("https://weather.example/hanoi?unit=c", { headers = { Accept = "text/plain" } })
		if answer then
			print("got", answer.status, answer.headers["content-type"], answer.headers["x-day"], #answer.body, string.sub(answer.body, 1, 5))
		else
			print("nothing", reason)
		end
	end
	return function()
		return ui.Text("Weather"):frame({ maxWidth = math.huge, maxHeight = math.huge }):onTap(ask)
	end
end"#;
const ALLOW: &str = "Let this app use the internet?";

fn phone_with_weather() -> Phone {
    let mut phone = phone(&[("Honest", HONEST), ("Weather", WEATHER)]);
    let body = "sunny".repeat(5000);
    let answer = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nX-Day: Friday\r\nx-day: 1\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    phone.internet.serve("weather.example", answer.as_bytes());
    phone
}

fn ask_for_weather(phone: &mut Phone) -> String {
    if !is_open(phone) {
        press(phone, "Weather");
    }
    phone.take_log();
    tap(phone, MIDDLE);
    phone.take_log()
}

const WEATHER_CAME: &str = "got 200 text/plain Friday, 1 25000 sunny\n";

#[test]
fn an_app_uses_the_internet_once_the_person_allows_it() {
    let mut phone = phone_with_weather();
    assert_eq!(ask_for_weather(&mut phone), "", "no answer yet");
    assert_eq!(phone.shell().view(), View::Home);
    assert!(says(&phone, ALLOW));
    assert!(phone.internet.asked.is_empty(), "nothing left the phone");
    save(&mut phone, "internet-question.png");
    press(&mut phone, "Allow");
    assert!(is_open(&phone), "the app is back");
    assert_eq!(phone.take_log(), WEATHER_CAME);
    assert_eq!(ask_for_weather(&mut phone), WEATHER_CAME, "asked only once");
    let [(host, first), (_, second)] = phone.internet.asked.as_slice() else {
        panic!("two questions");
    };
    assert_eq!(host, "weather.example");
    assert!(first.starts_with("GET /hanoi?unit=c HTTP/1.1\r\nHost: weather.example\r\n"));
    assert!(first.ends_with("Accept: text/plain\r\n\r\n"));
    assert_eq!(first, second);
}

#[test]
fn a_refused_app_learns_so_and_does_not_ask_again() {
    let mut phone = phone_with_weather();
    ask_for_weather(&mut phone);
    press(&mut phone, "Don't allow");
    assert!(is_open(&phone));
    assert_eq!(phone.take_log(), "nothing notAllowed\n");
    assert_eq!(ask_for_weather(&mut phone), "nothing notAllowed\n");
    assert!(is_open(&phone), "no second question");
    assert_eq!(phone.internet.asked, []);
}

#[test]
fn a_question_left_open_counts_as_no_answer() {
    let mut phone = phone_with_weather();
    ask_for_weather(&mut phone);
    drag(&mut phone, STRIP, Point { x: 180.0, y: 600.0 });
    phone.touch(Touch::Down(STRIP)).expect("down");
    phone.touch(Touch::Up(STRIP)).expect("up");
    settle(&mut phone);
    assert!(says(&phone, ALLOW), "the question waits");
    assert_eq!(phone.take_log(), "");
    assert_eq!(phone.internet.asked, []);
}

#[test]
fn only_the_home_screen_answers_and_only_for_the_app_that_asked() {
    let forger = r#"
local ui = require("@choscormobile/ui")
local system = require("@choscormobile/system")
return function()
	return function()
		return ui.Text("Forger"):frame({ maxWidth = math.huge, maxHeight = math.huge }):onTap(function()
			system.ask("let connect", "0 1")
			print(ui.settings.allowInternet(0, true))
			print(ui.fetch("https://weather.example/"))
		end)
	end
end"#;
    let mut phone = phone(&[("Forger", forger)]);
    phone
        .internet
        .serve("weather.example", b"HTTP/1.1 204 No\r\n\r\n");
    press(&mut phone, "Forger");
    tap(&mut phone, MIDDLE);
    assert_eq!(phone.take_log(), "false\n");
    assert!(says(&phone, ALLOW), "still a question");
    assert_eq!(phone.internet.asked, []);
}

const ALLOWS_IN_STEPS: &str = r#"
local ui = require("@choscormobile/ui")
return function()
	local function step()
		for _, app in ui.settings.storage().apps do
			if app.name == "Guest" then
				print(app.internet, ui.settings.allowInternet(app.id, app.internet ~= true))
			end
		end
	end
	return function()
		return ui.Text("Internet"):frame({ maxWidth = math.huge, maxHeight = math.huge }):onTap(step)
	end
end"#;

#[test]
fn settings_gives_and_takes_back_the_internet_and_removing_an_app_forgets_it() {
    let mut apps = [("Other", HONEST); 9];
    apps[8] = ("Settings", ALLOWS_IN_STEPS);
    let mut phone = locked_phone(&apps);
    phone
        .internet
        .serve("weather.example", b"HTTP/1.1 204 No\r\n\r\n");
    deliver(&mut phone, "Guest", WEATHER);
    press(&mut phone, "Install");
    for (line, outcome) in [
        ("nil true", "got 204 nil nil 0 \n"),
        ("true true", "nothing notAllowed\n"),
        ("false true", "got 204 nil nil 0 \n"),
    ] {
        press(&mut phone, "Settings");
        phone.take_log();
        tap(&mut phone, MIDDLE);
        assert_eq!(phone.take_log(), format!("{line}\n"));
        tap(&mut phone, STRIP);
        press(&mut phone, "Guest");
        assert_eq!(ask_for_weather(&mut phone), outcome);
        tap(&mut phone, STRIP);
    }
    hold(&mut phone, "Guest");
    press(&mut phone, "Remove");
    press(&mut phone, "Remove");
    deliver(&mut phone, "Guest", WEATHER);
    press(&mut phone, "Install");
    press(&mut phone, "Guest");
    assert_eq!(ask_for_weather(&mut phone), "");
    assert!(says(&phone, ALLOW), "a new app starts without permission");
}

#[test]
fn large_answers_that_arrive_together_take_turns() {
    let source = r#"
local ui = require("@choscormobile/ui")
return function()
	local isOn = ui.state(false)
	return function()
		local parts = { ui.Text("Large") }
		for index = 2, if isOn.value then 5 else 1 do
			parts[index] = ui.Text("Part"):task(function()
				local answer, reason = ui.fetch("https://large.example/")
				print(if answer then #answer.body else reason)
			end)
		end
		return ui.Column(parts):frame({ maxWidth = math.huge, maxHeight = math.huge }):onTap(function()
			isOn.value = true
		end)
	end
end"#;
    let mut phone = phone(&[("Large", source)]);
    let mut answer = b"HTTP/1.1 200 Fine\r\nContent-Length: 6000000\r\n\r\n".to_vec();
    answer.resize(answer.len() + 6_000_000, b'x');
    phone.internet.serve("large.example", &answer);
    press(&mut phone, "Large");
    tap(&mut phone, MIDDLE);
    press(&mut phone, "Allow");
    for _ in 0..10 {
        settle(&mut phone);
    }
    assert_eq!(phone.take_log(), "6000000\n".repeat(4));
}

#[test]
fn every_way_to_fail_has_its_own_word() {
    let source = r#"
local ui = require("@choscormobile/ui")
return function()
	local function try(...: any)
		local answer, reason = ui.fetch(...)
		print(answer and answer.status, reason)
	end
	return function()
		return ui.Text("Fails"):frame({ maxWidth = math.huge, maxHeight = math.huge }):onTap(function()
			try("http://good.example/")
			try("https://")
			try("https://good.example/", { method = "BREW" })
			try("https://good.example/", { headers = { Host = "other.example" } })
			try("https://good.example/", { headers = { A = "b\r\nc: d" } })
			try("https://nobody.example/")
			try("https://noise.example/")
			try("https://open.example/")
			try("https://moved.example/")
			try("https://good.example/", { method = "POST", body = "hello" })
			try("https://silent.example/")
		end)
	end
end"#;
    let mut phone = phone(&[("Fails", source)]);
    for (host, answer) in [
        (
            "good.example",
            "HTTP/1.1 200 Fine\r\nContent-Length: 0\r\n\r\n",
        ),
        ("noise.example", "what is this?\r\n\r\n"),
        (
            "open.example",
            "HTTP/1.1 302 Go\r\nLocation: http://good.example/\r\nContent-Length: 0\r\n\r\n",
        ),
        (
            "moved.example",
            "HTTP/1.1 301 Go\r\nLocation: https://good.example/new\r\nContent-Length: 0\r\n\r\n",
        ),
        ("silent.example", ""),
    ] {
        phone.internet.serve(host, answer.as_bytes());
    }
    press(&mut phone, "Fails");
    tap(&mut phone, MIDDLE);
    press(&mut phone, "Allow");
    for _ in 0..31 {
        settle(&mut phone);
    }
    let words = [
        "nil notEncrypted",
        "nil badRequest",
        "nil badRequest",
        "nil badRequest",
        "nil badRequest",
        "nil noSuchName",
        "nil damaged",
        "nil notEncrypted",
        "200 nil",
        "200 nil",
        "nil noAnswer",
    ];
    assert_eq!(phone.take_log().lines().collect::<Vec<_>>(), words);
    let posted = phone.internet.asked.iter().filter(|(_, asked)| {
        asked.starts_with("POST / ") && asked.ends_with("Content-Length: 5\r\n\r\nhello")
    });
    assert_eq!(posted.count(), 1);
}

fn area_of(phone: &Phone, label: &str) -> Option<Rect> {
    let home = phone.app(Surface::Home)?;
    let mut spoken = home.spoken().into_iter();
    Some(spoken.find(|item| item.label == label)?.area)
}

#[test]
fn ringing_apps_cannot_push_the_passcode_keys_away() {
    let names = [
        "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight",
    ];
    let mut phone = phone(&names.map(|name| (name, SLEEPER)));
    for name in names {
        press(&mut phone, name);
        tap(&mut phone, PICK);
        tap(&mut phone, STRIP);
    }
    phone.use_passcode();
    settle(&mut phone);
    let key = area_of(&phone, "1");
    assert!(key.is_some());
    for _ in 0..3 {
        phone.advance(30_000).expect("time");
        settle(&mut phone);
    }
    save(&mut phone, "rings-lock.png");
    assert!(says(&phone, "Time is up"));
    assert_eq!(area_of(&phone, "1"), key);
    for name in names {
        press(&mut phone, &format!("Stop, {name}"));
    }
    assert!(!says(&phone, "Time is up"));
}
