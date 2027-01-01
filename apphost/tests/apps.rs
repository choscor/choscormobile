use std::fs;
use std::path::Path;

use apphost::app::App;
use apphost::png;
use ui::{Point, Screen, Size, Theme, Touch};

const COUNTER: &str = include_str!("../../apps/counter.luau");
const BUTTON: Point = Point { x: 180.0, y: 420.0 };

fn start(source: &str) -> App {
    launch(source, Theme::Light).expect("the app should start")
}

fn launch(source: &str, theme: Theme) -> Result<App, String> {
    let size = Size {
        width: 360.0,
        height: 800.0,
    };
    App::start(source, Screen::new(size, 2.0, theme)).map_err(|error| error.to_string())
}

fn tap(app: &mut App, point: Point) {
    app.touch(Touch::Down(point)).expect("down");
    app.touch(Touch::Up(point)).expect("up");
}

fn app(body: &str) -> String {
    format!("local ui = require('@choscor/ui')\n{body}")
}

fn problem(body: &str) -> String {
    launch(&app(body), Theme::Light)
        .err()
        .expect("the app should be refused")
}

fn fingerprint(app: &App) -> u64 {
    app.canvas()
        .pixels()
        .iter()
        .flat_map(|pixel| pixel.to_le_bytes())
        .fold(0xCBF2_9CE4_8422_2325, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01B3)
        })
}

fn looks_like(app: &App, name: &str, expected: u64) {
    let found = fingerprint(app);
    if found != expected {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/pictures");
        fs::create_dir_all(&folder).expect("folder");
        let file = folder.join(format!("{name}.png"));
        fs::write(&file, png::encode(app.canvas())).expect("picture");
        panic!(
            "{name} looks different: {found:#018x}, see {}",
            file.display()
        );
    }
}

#[test]
fn counter_looks_right() {
    let mut app = start(COUNTER);
    looks_like(&app, "counter", 0x7BAE_02E2_3CD7_9610);
    app.touch(Touch::Down(BUTTON)).expect("down");
    looks_like(&app, "counter-pressed", 0xD2B9_A54A_9C46_506F);
    app.touch(Touch::Up(BUTTON)).expect("up");
    looks_like(&app, "counter-tapped", 0x2C42_894E_904A_CF87);
    let dark = launch(COUNTER, Theme::Dark).expect("dark");
    looks_like(&dark, "counter-dark", 0xA66D_F550_014F_322F);
}

#[test]
fn a_thousand_taps_count_to_a_thousand() {
    let source = COUNTER.replace("return ui.Column", "print(count.value)\nreturn ui.Column");
    let mut app = start(&source);
    for _ in 0..1000 {
        tap(&mut app, BUTTON);
    }
    let log = app.take_log();
    assert!(
        log.lines().eq((0..=1000).map(|count| count.to_string())),
        "{log}"
    );
}

#[test]
fn a_small_change_repaints_a_small_area() {
    let mut app = start(COUNTER);
    assert_eq!(app.take_damage(), app.canvas().bounds());
    app.touch(Touch::Down(BUTTON)).expect("down");
    let damage = app.take_damage();
    assert!(damage.width() * damage.height() < 30_000, "{damage:?}");
    app.touch(Touch::Move(BUTTON)).expect("move");
    assert!(app.take_damage().is_empty());
}

#[test]
fn partial_repaints_match_a_full_repaint() {
    let mut tapped = start(COUNTER);
    for _ in 0..12 {
        tap(&mut tapped, BUTTON);
    }
    let fresh = start(&COUNTER.replace("ui.state(0)", "ui.state(12)"));
    assert_eq!(fingerprint(&tapped), fingerprint(&fresh));
}

#[test]
fn sliding_off_a_button_cancels_the_tap() {
    let away = Point { x: 5.0, y: 5.0 };
    let source = app("return function() return function()
        return ui.Button('Go', function() print('went') end) end end");
    let mut app = start(&source);
    let before = fingerprint(&app);
    let middle = Point { x: 180.0, y: 400.0 };
    app.touch(Touch::Down(middle)).expect("down");
    app.touch(Touch::Move(away)).expect("move");
    assert_eq!(fingerprint(&app), before);
    app.touch(Touch::Up(away)).expect("up");
    app.touch(Touch::Down(middle)).expect("down");
    app.touch(Touch::Cancel).expect("cancel");
    app.touch(Touch::Up(middle)).expect("up");
    assert_eq!(app.take_log(), "");
    tap(&mut app, middle);
    assert_eq!(app.take_log(), "went\n");
}

#[test]
fn only_components_that_read_a_change_run_again() {
    let source = app("
        local shared = ui.state(0)
        local Reader = ui.component(function(props)
            return function() print('reader', props.name, shared.value) return ui.Text('a') end
        end)
        local Other = ui.component(function()
            return function() print('other') return ui.Text('b') end
        end)
        return function() return function()
            print('root')
            return ui.Column {
                ui.Button('Go', function() shared.value += 1 end):width(360):height(700),
                Reader { name = 'x' },
                Other {},
            }
        end end");
    let mut app = start(&source);
    assert_eq!(app.take_log(), "root\nreader x 0\nother\n");
    tap(&mut app, Point { x: 100.0, y: 100.0 });
    assert_eq!(app.take_log(), "reader x 1\n");
}

#[test]
fn component_state_follows_its_key() {
    let source = app("
        local names = ui.list({ 'a', 'b', 'c' })
        local made = 0
        local Row = ui.component(function(props)
            made += 1
            local number = made
            return function() print(props.name, number, props.place) return ui.Text(props.name) end
        end)
        return function() return function()
            local place = 0
            return ui.Column {
                ui.Button('Go', function() names:move(3, 1) names:remove(2) end):width(360):height(700),
                ui.Each(names.items, function(name) return name end, function(name)
                    place += 1
                    return Row { name = name, place = place }
                end),
            }
        end end");
    let mut app = start(&source);
    assert_eq!(app.take_log(), "a 1 1\nb 2 2\nc 3 3\n");
    tap(&mut app, Point { x: 100.0, y: 100.0 });
    assert_eq!(app.take_log(), "c 3 1\n");
}

#[test]
fn computed_values_run_once_per_change() {
    let source = app("
        local count = ui.state(1)
        local double = ui.computed(function() print('work') return count.value * 2 end)
        local half = ui.part(function() return count.value / 2 end, function(new) count.value = new * 2 end)
        return function() return function()
            print(double.value, double.value, half.value)
            return ui.Button('Go', function() half.value = 5 end)
        end end");
    let mut app = start(&source);
    assert_eq!(app.take_log(), "work\n2 2 0.5\n");
    tap(&mut app, Point { x: 180.0, y: 400.0 });
    assert_eq!(app.take_log(), "work\n20 20 5\n");
}

#[test]
fn draws_thousands_of_views() {
    let source = app("return function() return function()
        local rows = {}
        for index = 1, 3000 do
            rows[index] = ui.Row { ui.Text(`Row {index}`), ui.Spacer(), ui.Text('end') }:padding(4)
        end
        return ui.Column(rows):align('leading')
    end end");
    start(&source);
}

#[test]
fn mistakes_are_explained() {
    let view = |view: &str| {
        problem(&format!(
            "return function() return function() return {view} end end"
        ))
    };
    assert!(view("ui.Text('a'):shadow()").contains("app:2: a view has no 'shadow'"));
    assert!(view("ui.Text('a'):padding('b')").contains("padding needs a number"));
    assert!(view("ui.Text('a'):color('teal')").contains("no color 'teal'"));
    assert!(view("ui.Text('a'):color({ hex = 'red' })").contains("like #RRGGBB"));
    assert!(view("ui.Text('a'):width(0/0)").contains("needs a length"));
    assert!(view("ui.Text('a'):width(-1)").contains("needs a length"));
    assert!(view("ui.Text('\\xFF')").contains("valid UTF-8"));
    assert!(view("nil").contains("must return a view"));
    assert!(view("ui.Column { 'text' }").contains("can only hold views"));
    assert!(view("ui.Each({ 1, 1 }, tostring, ui.Text)").contains("two items have the key '1'"));
    assert!(
        problem("local s = ui.state(0) return function() return function() s.value += 1 end end")
            .contains("state can't change while")
    );
    assert!(problem("return 1").contains("must return a table or a function"));
    assert!(problem("return {}").contains("must return a function"));
}

#[test]
fn runaway_apps_are_stopped() {
    let source = app("return function() return function()
        return ui.Button('Go', function() while true do end end) end end");
    let mut app = start(&source);
    let middle = Point { x: 180.0, y: 400.0 };
    app.touch(Touch::Down(middle)).expect("down");
    let stopped = app.touch(Touch::Up(middle)).expect_err("endless loop");
    assert!(stopped.to_string().contains("busy for too long"));
    assert!(problem("local t = {} while true do t[#t + 1] = {} end").contains("not enough memory"));
}
