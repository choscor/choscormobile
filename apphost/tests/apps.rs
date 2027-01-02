use std::fs;
use std::path::Path;

use choscormobile_apphost::app::{
    self, App, Bundle, Clock, Saved, Setting, open, pack, unpack_all,
};
use choscormobile_apphost::folder;
use choscormobile_apphost::png;
use choscormobile_ui::{
    Insets, KeyPress, Language, Point, Role, Screen, Size, Spoken, Theme, Touch,
};

const COUNTER: &str = include_str!("../../apps/counter.luau");
const SIZE: Size = Size {
    width: 360.0,
    height: 800.0,
};
const BUTTON: Point = Point { x: 180.0, y: 417.0 };

fn start(source: &str) -> App {
    launch(source, Theme::Light).expect("the app should start")
}

fn launch(source: &str, theme: Theme) -> Result<App, String> {
    app::start(source, Screen::new(SIZE, 2.0, theme)).map_err(|error| error.to_string())
}

fn tap(app: &mut App, point: Point) {
    app.touch(Touch::Down(point)).expect("down");
    app.touch(Touch::Up(point)).expect("up");
    app.advance(5000).expect("settle");
}

fn app(body: &str) -> String {
    format!("local ui = require('@choscormobile/ui')\n{body}")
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
    looks_like(&app, "counter", 0x198A_C771_895A_EAE3);
    app.touch(Touch::Down(BUTTON)).expect("down");
    looks_like(&app, "counter-pressed", 0x36D1_55C4_71E2_FC57);
    app.touch(Touch::Up(BUTTON)).expect("up");
    looks_like(&app, "counter-tapped", 0xC747_1118_A13E_4FCC);
    let dark = launch(COUNTER, Theme::Dark).expect("dark");
    looks_like(&dark, "counter-dark", 0xBA2C_46A8_1A90_BC4F);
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
    let fresh = start(&COUNTER.replace("\"count\", 0", "\"count\", 12"));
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
                ui.Button(ui.Stack({}):width(360):height(700), function() shared.value += 1 end),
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
                ui.Button(ui.Stack({}):width(360):height(700), function() names:move(3, 1) names:remove(2) end),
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
    assert!(view("ui.Text('a'):glow()").contains("app:2: a view has no 'glow'"));
    assert!(view("ui.Text('a'):padding('b')").contains("padding needs a number"));
    assert!(view("ui.Text('a'):padding({ left = 4 })").contains("padding has no 'left'"));
    assert!(view("ui.Text('a'):frame({ size = 4 })").contains("frame has no 'size'"));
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
    assert!(view("ui.Icon('teapot')").contains("no icon 'teapot'"));
    assert!(view("ui.Group({}):padding(1)").contains("only holds views"));
    assert!(view("ui.Text('a'):style('filled')").contains("style needs a style"));
    assert!(
        problem(
            "local s = ui.state(0) return function() return function()
        return ui.Text('a'):onChange(s.value, function() s.value += 1 end)
            :onAppear(function() s.value += 1 end) end end"
        )
        .contains("never settles")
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

const TAP: Point = Point { x: 180.0, y: 20.0 };

fn screen(body: &str) -> App {
    start(&app(&format!("return function() {body} end")))
}

#[test]
fn styles_reach_everything_inside_and_the_nearest_wins() {
    let mut app = screen(
        "
        local function named(name)
            return ui.ButtonStyle(function(button)
                print(name, button.pressed, button.disabled, button.role)
                return button.label:height(40)
            end)
        end
        local outer, inner = named('outer'), named('inner')
        local Card = ui.component(function()
            return function() return ui.Button('c', function() end, { role = 'danger' }) end
        end)
        return function()
            return ui.Column {
                ui.Button('a', function() end),
                ui.Column({ ui.Button('b', function() end):disabled() }):style(inner),
                Card {},
            }:style(outer):frame({ maxHeight = math.huge, align = 'top' })
        end",
    );
    let expected = "outer false false normal\ninner false true normal\nouter false false danger\n";
    assert_eq!(app.take_log(), expected);
    app.touch(Touch::Down(TAP)).expect("down");
    assert_eq!(app.take_log(), "outer true false normal\n");
}

#[test]
fn a_changed_style_or_value_redraws_only_what_used_it() {
    let mut app = screen(
        "
        local size = ui.key('size', 'none')
        local current = ui.state('small')
        local Reader = ui.component(function()
            return function() print('reader', ui.use(size)) return ui.Text('a') end
        end)
        local Other = ui.component(function()
            return function() print('other') return ui.Text('b') end
        end)
        return function()
            return ui.Column {
                ui.Stack({}):width(360):height(700):onTap(function() current.value = 'large' end),
                Reader {}, Other {},
            }:provide(size, current.value)
        end",
    );
    assert_eq!(app.take_log(), "reader small\nother\n");
    tap(&mut app, Point { x: 180.0, y: 400.0 });
    assert_eq!(app.take_log(), "reader large\n");
}

#[test]
fn typing_changes_the_state() {
    let mut app = screen(
        "
        local name = ui.state('')
        return function()
            print(name.value)
            return ui.Stack({
                ui.TextField('Name', name):height(40):onSubmit(function() print('sent') end),
            }):frame({ maxHeight = math.huge, align = 'top' })
        end",
    );
    tap(&mut app, TAP);
    let letter = |x: f32, y: f32| Point { x, y };
    tap(&mut app, letter(20.0, 771.0 - 100.0));
    tap(&mut app, letter(20.0, 722.0));
    tap(&mut app, letter(200.0, 620.0));
    for key in [
        KeyPress::Left,
        KeyPress::Text("ế".into()),
        KeyPress::Delete,
        KeyPress::Return,
    ] {
        app.type_key(&key).expect("key");
    }
    assert_eq!(app.take_log(), "\na\naY\naếY\naY\nsent\n");
    app.type_key(&KeyPress::Text("ignored".into()))
        .expect("key");
    assert_eq!(app.take_log(), "");
}

#[test]
fn pages_keep_their_state_while_others_are_on_top() {
    let mut app = screen("
        local path = ui.list({})
        local made = 0
        local Page = ui.component(function(props)
            made += 1
            local number = made
            return function()
                return ui.Stack({}):width(360):height(700)
                    :onTap(function() print('page', props.name, number) path:add(props.name + 1) end)
                    :onAppear(function() print('appear', props.name) end)
                    :onDisappear(function() print('gone', props.name) end)
            end
        end)
        local function page(name)
            return ui.Screen('Page', { Page { name = name } })
        end
        return function()
            return ui.Navigation(path, function() return page(0) end, page)
        end");
    let middle = Point { x: 180.0, y: 400.0 };
    tap(&mut app, middle);
    tap(&mut app, middle);
    assert_eq!(
        app.take_log(),
        "appear 0\npage 0 1\nappear 1\npage 1 2\nappear 2\n"
    );
    let back = Point { x: 26.0, y: 24.0 };
    tap(&mut app, back);
    tap(&mut app, back);
    tap(&mut app, middle);
    assert_eq!(app.take_log(), "gone 2\ngone 1\npage 0 1\nappear 1\n");
}

#[test]
fn alerts_cover_the_screen_until_answered() {
    let mut app = screen("
        local asking = ui.state(false)
        return function()
            return ui.Stack({}):width(360):height(800):onTap(function() print('under') asking.value = true end)
                :alert(asking, { title = 'Sure?', actions = {
                    { label = 'Yes', run = function() print('yes', asking.value) end },
                } })
        end");
    tap(&mut app, TAP);
    tap(&mut app, TAP);
    assert_eq!(app.take_log(), "under\n");
    tap(&mut app, Point { x: 180.0, y: 418.0 });
    assert_eq!(app.take_log(), "yes false\n");
    tap(&mut app, TAP);
    assert_eq!(app.take_log(), "under\n");
}

#[test]
fn sheets_close_from_inside_and_outside() {
    let mut app = screen("
        local open = ui.state(false)
        return function()
            print(open.value)
            return ui.Button(ui.Stack({}):width(360):height(800), function() open.value = true end)
                :sheet(open, function()
                    return ui.Button(ui.Stack({}):width(300):height(100), function() ui.dismiss() end)
                end)
        end");
    tap(&mut app, TAP);
    tap(&mut app, TAP);
    tap(&mut app, TAP);
    tap(&mut app, Point { x: 180.0, y: 740.0 });
    assert_eq!(app.take_log(), "false\ntrue\nfalse\ntrue\nfalse\n");
}

#[test]
fn sliders_follow_the_finger_in_steps() {
    let mut app = screen(
        "
        local volume = ui.state(0)
        return function()
            print(volume.value)
            return ui.Slider(volume, { max = 10, step = 5 })
        end",
    );
    app.touch(Touch::Down(Point { x: 90.0, y: 400.0 }))
        .expect("down");
    app.touch(Touch::Move(Point { x: 200.0, y: 100.0 }))
        .expect("move");
    app.touch(Touch::Up(Point { x: 900.0, y: 400.0 }))
        .expect("up");
    assert_eq!(app.take_log(), "0\n5\n10\n");
}

#[test]
fn example_apps_look_right() {
    let open = |source: &str| start(source);
    looks_like(
        &open(include_str!("../../apps/controls.luau")),
        "controls",
        0xAF4F_E317_2CCA_F275,
    );
    looks_like(
        &open(include_str!("../../apps/styles.luau")),
        "styles",
        0xCAE8_B469_B543_0746,
    );
    let mut notes = open(include_str!("../../apps/notes.luau"));
    for _ in 0..3 {
        tap(&mut notes, Point { x: 180.0, y: 773.0 });
    }
    looks_like(&notes, "notes", 0x1518_CFD3_9CFD_2B52);
    tap(&mut notes, Point { x: 100.0, y: 120.0 });
    looks_like(&notes, "notes-open", 0x9A7F_1228_1FD6_0F16);
}

#[test]
fn long_lists_only_build_what_is_near() {
    let mut app = screen(
        "
        local items = {}
        for index = 1, 5000 do items[index] = index end
        local count = ui.state(0)
        local Row = ui.component(function(props)
            return function()
                print(props.index)
                return ui.Text(`Row {props.index}`)
                    :height(if props.index % 3 == 0 then 60 else 20)
                    :onTap(function() count.value += 1 end)
            end
        end)
        return function()
            return ui.List(items, tostring, function(index) return Row { index = index } end)
        end",
    );
    assert!(app.take_log().lines().count() < 80);
    let (low, high) = (Point { x: 50.0, y: 700.0 }, Point { x: 50.0, y: 100.0 });
    let mut farthest = 0;
    for _ in 0..40 {
        app.touch(Touch::Down(low)).expect("down");
        app.touch(Touch::Move(high)).expect("move");
        app.touch(Touch::Cancel).expect("cancel");
        let log = app.take_log();
        assert!(log.lines().count() < 120);
        farthest = log
            .lines()
            .filter_map(|line| line.parse().ok())
            .fold(farthest, i32::max);
    }
    assert!((350..550).contains(&farthest), "{farthest}");
    let before = fingerprint(&app);
    for (from, to) in [(low, high), (high, low)] {
        app.touch(Touch::Down(from)).expect("down");
        app.touch(Touch::Move(to)).expect("move");
        app.touch(Touch::Cancel).expect("cancel");
    }
    assert_eq!(fingerprint(&app), before);
}

#[test]
fn changes_inside_animate_take_time() {
    let mut app = screen(
        "local open = ui.state(false)
            return function()
                return ui.Column {
                    ui.Button('Go', function()
                        ui.animate('snappy', function() open.value = not open.value end)
                    end),
                    open.value and ui.Text('Hello'),
                }
            end",
    );
    let before = fingerprint(&app);
    let middle = Point { x: 180.0, y: 400.0 };
    app.touch(Touch::Down(middle)).expect("down");
    app.touch(Touch::Up(middle)).expect("up");
    assert!(app.is_moving());
    let early = fingerprint(&app);
    app.advance(5000).expect("settle");
    assert!(!app.is_moving());
    let open = fingerprint(&app);
    assert_ne!(early, open);
    tap(&mut app, Point { x: 180.0, y: 390.0 });
    assert_eq!(fingerprint(&app), before);
}

#[test]
fn views_after_a_removed_one_glide_up() {
    let mut app = screen(
        "local open = ui.state(true)
            return function()
                return ui.Column {
                    open.value and ui.Spacer():height(100),
                    ui.Column {}:frame({ width = 100, height = 100 }):background('danger'),
                    ui.Column {}:frame({ width = 100, height = 600 }):onTap(function()
                        ui.animate({ curve = 'linear', duration = 1 }, function() open.value = false end)
                    end),
                }
            end",
    );
    let point = Point { x: 180.0, y: 500.0 };
    let top = |app: &App| {
        let pixels = app.canvas().pixels();
        let first = pixels.first().copied();
        pixels
            .chunks(720)
            .position(|line| line.get(360).copied() != first)
    };
    assert_eq!(top(&app), Some(200));
    app.touch(Touch::Down(point)).expect("down");
    app.touch(Touch::Up(point)).expect("up");
    assert_eq!(top(&app), Some(200));
    app.advance(500).expect("halfway");
    assert_eq!(top(&app), Some(150));
    app.advance(500).expect("end");
    assert_eq!(top(&app), Some(100));
}

#[test]
fn only_a_changed_value_starts_an_animation() {
    let mut app = screen(
        "local wide, other = ui.state(false), ui.state(0)
            return function()
                return ui.Column {
                    ui.Text(`{other.value}`):frame({ width = 200, height = 400 }):onTap(function() other.value += 1 end),
                    ui.Text('wide'):frame({ width = if wide.value then 300 else 100, height = 400 })
                        :background('accent')
                        :onTap(function() wide.value = not wide.value end)
                        :animate('linear', wide.value),
                }
            end",
    );
    for (y, moves) in [(200.0, false), (600.0, true)] {
        let point = Point { x: 180.0, y };
        app.touch(Touch::Down(point)).expect("down");
        app.touch(Touch::Up(point)).expect("up");
        assert_eq!(app.is_moving(), moves);
        app.advance(5000).expect("settle");
    }
}

#[test]
fn wrong_animations_are_explained() {
    for (body, expected) in [
        (
            "return function() return ui.Text('a'):transition('sideways') end",
            "no transition 'sideways'",
        ),
        (
            "return function() return ui.Text('a'):animate('wobbly', 1) end",
            "no curve 'wobbly'",
        ),
        (
            "return function() return ui.Text('a'):animate({ duration = 99 }, 1) end",
            "from 0.05 to 10 seconds",
        ),
    ] {
        let found = problem(body);
        assert!(found.contains(expected), "{found}");
    }
}

fn slide(app: &mut App, from: Point, to: Point) {
    app.touch(Touch::Down(from)).expect("down");
    app.advance(50).expect("wait");
    app.touch(Touch::Move(to)).expect("move");
    app.advance(200).expect("wait");
    app.touch(Touch::Up(to)).expect("up");
    app.advance(5000).expect("settle");
}

#[test]
fn inbox_swipes_searches_and_zooms() {
    let mut app = start(include_str!("../../apps/inbox.luau"));
    looks_like(&app, "inbox", 0x9828_17DF_DA2B_AD44);
    let whole = fingerprint(&app);
    let row = Point { x: 300.0, y: 130.0 };
    slide(&mut app, row, Point { x: 240.0, y: 132.0 });
    looks_like(&app, "inbox-swiped", 0xC065_E2F1_F141_11B0);
    tap(&mut app, Point { x: 100.0, y: 130.0 });
    assert_eq!(fingerprint(&app), whole);
    slide(&mut app, row, Point { x: 240.0, y: 132.0 });
    tap(&mut app, Point { x: 320.0, y: 130.0 });
    looks_like(&app, "inbox-deleted", 0x073C_E2D9_7067_2F8C);
    slide(&mut app, row, Point { x: 10.0, y: 132.0 });
    looks_like(&app, "inbox-deleted-again", 0x2810_44D2_D945_E568);

    let left = Point { x: 60.0, y: 130.0 };
    slide(&mut app, left, Point { x: 350.0, y: 132.0 });
    looks_like(&app, "inbox-badge", 0xE31C_86D2_52F3_D684);
    app.touch(Touch::Down(left)).expect("down");
    app.advance(600).expect("hold");
    app.touch(Touch::Up(left)).expect("up");
    app.advance(5000).expect("settle");
    looks_like(&app, "inbox-held", 0x0185_063F_9584_2611);
    tap(&mut app, Point { x: 180.0, y: 430.0 });
    tap(&mut app, Point { x: 180.0, y: 68.0 });
    for letter in ["z", "z"] {
        app.type_key(&KeyPress::Text(letter.into())).expect("key");
    }
    looks_like(&app, "inbox-searched", 0x94C1_9A1D_2A96_F929);
}

#[test]
fn pictures_zoom_with_two_taps_or_two_fingers() {
    let mut app = start(include_str!("../../apps/inbox.luau"));
    tap(&mut app, Point { x: 270.0, y: 770.0 });
    let plain = fingerprint(&app);
    let middle = Point { x: 180.0, y: 400.0 };
    for _ in 0..2 {
        app.touch(Touch::Down(middle)).expect("down");
        app.touch(Touch::Up(middle)).expect("up");
    }
    app.advance(5000).expect("settle");
    looks_like(&app, "picture-zoomed", 0x2C34_17C0_F2DD_AA4F);
    for _ in 0..2 {
        app.touch(Touch::Down(middle)).expect("down");
        app.touch(Touch::Up(middle)).expect("up");
    }
    app.advance(5000).expect("settle");
    assert_eq!(fingerprint(&app), plain);
    app.touch(Touch::Down(middle)).expect("down");
    for x in [200.0, 220.0] {
        app.touch(Touch::Second(Point { x, y: 400.0 }))
            .expect("second");
    }
    looks_like(&app, "picture-zoomed", 0x2C34_17C0_F2DD_AA4F);
    app.touch(Touch::SecondUp).expect("second up");
    app.advance(5000).expect("settle");
    assert_eq!(fingerprint(&app), plain);
}

#[test]
fn layers_take_the_size_of_their_view() {
    let app = screen(
        "return function() return ui.Column {}:frame({ width = 100, height = 100 })
            :background(ui.Column {}:frame({ maxWidth = math.huge, maxHeight = math.huge }):background('danger'))
            :overlay(ui.Column {}:frame({ width = 20, height = 20 }):background('accent'), 'topTrailing') end",
    );
    let pixels = app.canvas().pixels();
    let at = |x: usize, y: usize| pixels[y * 2 * 720 + x * 2];
    let (blank, behind, over) = (at(10, 10), at(135, 355), at(225, 355));
    assert!(blank != behind && behind != over && over != blank);
    for (x, y, expected) in [
        (129, 400, blank),
        (131, 448, behind),
        (209, 355, behind),
        (211, 369, over),
        (211, 371, behind),
        (231, 400, blank),
    ] {
        assert_eq!(at(x, y), expected, "{x} {y}");
    }
}

#[test]
fn actions_can_wait() {
    let mut app = screen(
        "local words = ui.state('a')
            return function()
                return ui.Text(words.value):frame({ maxWidth = math.huge, maxHeight = math.huge }):onTap(function()
                    words.value = 'b'
                    ui.wait(1)
                    words.value = 'c'
                    print('first')
                    ui.wait(0.5)
                    print('second')
                end)
            end",
    );
    assert_eq!(app.next_change(), None);
    app.advance(700).expect("idle");
    app.touch(Touch::Down(TAP)).expect("down");
    app.touch(Touch::Up(TAP)).expect("up");
    assert_eq!(app.next_change(), Some(1000));
    let before = fingerprint(&app);
    app.advance(999).expect("almost");
    assert_eq!((app.take_log().as_str(), fingerprint(&app)), ("", before));
    app.advance(1).expect("one second");
    assert_eq!(app.take_log(), "first\n");
    assert_ne!(fingerprint(&app), before);
    app.advance(10_000).expect("long");
    assert_eq!(app.take_log(), "second\n");
    assert_eq!(app.next_change(), None);
}

#[test]
fn a_task_lives_as_long_as_its_view() {
    let mut app = screen(
        "local shown, id = ui.state(true), ui.state(1)
            return function()
                return ui.Column {
                    ui.Column {}:frame({ width = 300, height = 100 }):onTap(function() shown.value = false end),
                    ui.Column {}:frame({ width = 300, height = 100 }):onTap(function() id.value += 1 end),
                    shown.value and ui.Text('ticking'):task(function()
                        while true do
                            print(`tick {id.value}`)
                            ui.wait(1)
                        end
                    end, id.value),
                }:frame({ maxHeight = math.huge, align = 'top' })
            end",
    );
    assert_eq!(app.take_log(), "tick 1\n");
    app.advance(2500).expect("ticks");
    assert_eq!(app.take_log(), "tick 1\ntick 1\n");
    app.touch(Touch::Down(Point { x: 180.0, y: 150.0 }))
        .expect("down");
    app.touch(Touch::Up(Point { x: 180.0, y: 150.0 }))
        .expect("up");
    assert_eq!(app.take_log(), "tick 2\n");
    app.advance(1000).expect("tick");
    assert_eq!(app.take_log(), "tick 2\n");
    app.touch(Touch::Down(Point { x: 180.0, y: 50.0 }))
        .expect("down");
    app.touch(Touch::Up(Point { x: 180.0, y: 50.0 }))
        .expect("up");
    assert_eq!(app.next_change(), None);
    app.advance(5000).expect("quiet");
    assert_eq!(app.take_log(), "");
}

#[test]
fn pulling_a_list_refreshes_it() {
    let mut app = screen(
        "local items = ui.list({ 1 })
            return function()
                return ui.List(items.items, function(item) return item end, function(item) return ui.Text(item) end)
                    :refreshable(function()
                        print('asking')
                        ui.wait(1)
                        items:add(#items.items + 1)
                    end)
            end",
    );
    let before = fingerprint(&app);
    let top = Point { x: 180.0, y: 100.0 };
    let pull = |app: &mut App, to: f32| {
        app.touch(Touch::Down(top)).expect("down");
        app.touch(Touch::Move(Point { x: 180.0, y: to }))
            .expect("move");
        app.touch(Touch::Up(Point { x: 180.0, y: to })).expect("up");
        app.advance(900).expect("wait");
    };
    pull(&mut app, 130.0);
    assert_eq!((app.take_log().as_str(), fingerprint(&app)), ("", before));
    pull(&mut app, 250.0);
    assert_eq!(app.take_log(), "asking\n");
    assert_ne!(fingerprint(&app), before);
    app.advance(5000).expect("finish");
    assert_eq!(app.next_change(), None);
    looks_like(&app, "refreshed", 0x7355_905C_AB62_84FB);
}

#[test]
fn waiting_in_the_wrong_place_is_explained() {
    assert!(
        problem("return function() return function() ui.wait(1) return ui.Text('a') end end")
            .contains("can't wait while it is being described")
    );
    assert!(
        problem("return function() return function() return ui.Text('a'):onAppear(coroutine.yield) end end")
            .contains("can only pause with ui.wait")
    );
    let mut app = screen(
        "return function() return ui.Text('a'):task(function() ui.wait(1) error('late') end) end",
    );
    let late = app.advance(1000).expect_err("the error should arrive");
    assert!(late.to_string().contains("late"));
}

#[test]
fn shapes_look_right() {
    let source = include_str!("../../apps/shapes.luau");
    let mut app = start(source);
    looks_like(&app, "shapes", 0x7413_4B68_4995_0E15);
    tap(&mut app, Point { x: 180.0, y: 660.0 });
    looks_like(&app, "shapes-turned", 0x7335_2D45_2E23_5DBE);
    looks_like(
        &launch(source, Theme::Dark).expect("dark"),
        "shapes-dark",
        0x22D9_E2CE_F303_C2FC,
    );
}

#[test]
fn wrong_drawings_are_explained() {
    for (body, expected) in [
        ("ui.linearGradient({ 'red' })", "needs 2 to 32 colors"),
        ("ui.Text('a'):fill('accent')", "only a shape has a fill"),
        ("ui.Grid(0, {})", "needs a number of columns"),
        ("ui.Path({}, print)", "needs the width and height"),
        ("ui.Text('a'):theme('blue')", "no theme 'blue'"),
        (
            "ui.Text('a'):color({ color = 'accent', opacity = 2 })",
            "needs a color",
        ),
    ] {
        let found = problem(&format!(
            "return function() return function() return {body} end end"
        ));
        assert!(found.contains(expected), "{found}");
    }
}

fn paint(width: usize, height: usize, color: impl Fn(usize, usize) -> [u8; 3]) -> Vec<u8> {
    let pixels = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
    let pixels: Vec<[u8; 3]> = pixels.map(|(x, y)| color(x, y)).collect();
    png::encode_pixels(width, &pixels)
}

#[test]
fn an_app_can_be_a_folder_with_pictures() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("gallery");
    fs::create_dir_all(folder.join("parts")).expect("folder");
    let write = |name: &str, body: &[u8]| fs::write(folder.join(name), body).expect("file");
    let sunset = paint(200, 100, |x, y| {
        let ring = (x / 20 + y / 20) % 2 == 0;
        let level = u8::try_from(x).expect("x");
        if ring {
            [255, level, 60]
        } else {
            [40, 40, level]
        }
    });
    write("parts/sunset.png", &sunset);
    write(
        "parts/frame.luau",
        b"local ui = require('@choscormobile/ui')
        return function(options) return ui.Picture('parts/sunset', options) end",
    );
    write(
        "main.luau",
        b"local ui = require('@choscormobile/ui')
        local frame = require('./parts/frame')
        return function() return function() return ui.Column {
            frame(),
            frame({ density = 2 }):corner(12),
            frame({ fit = 'inside' }):frame({ width = 120, height = 120 }):border('danger'),
            frame({ fit = 'cover' }):frame({ width = 120, height = 120 }):corner(60),
            frame({ density = 2 }):rotation(30):opacity(0.5),
            frame({ density = 10 }),
        }:gap(24) end end",
    );
    let bundle = folder::read(&folder).expect("folder");
    let size = Size {
        width: 360.0,
        height: 800.0,
    };
    let app = open(&bundle, Screen::new(size, 2.0, Theme::Light)).expect("app");
    looks_like(&app, "pictures", 0x00E3_5CDE_629E_F631);
    assert!(
        problem("return function() return function() return ui.Picture('x') end end")
            .contains("there is no picture 'x'")
    );
}

#[test]
fn a_folder_brings_its_photos() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("photos");
    fs::create_dir_all(&folder).expect("folder");
    for name in ["main.luau", "beach.jpg", "forest.jpeg", "notes.txt"] {
        fs::write(folder.join(name), name).expect("file");
    }
    let bundle = folder::read(&folder).expect("folder");
    let names: Vec<&str> = bundle.pictures.iter().map(|(name, _)| &**name).collect();
    assert_eq!(names, ["beach", "forest"]);
}

#[test]
fn surroundings_reach_the_app() {
    let mut app = screen(
        "return function()
            return ui.Measured(function(size)
                print(`{ui.env.theme} {ui.env.width} {size.width}x{size.height} {ui.env.textSize} {ui.env.phase}`)
                return ui.Text('Hello')
            end)
        end",
    );
    assert_eq!(app.take_log(), "light 360 360x800 1 active\n");
    let small = fingerprint(&app);
    app.set_text_scale(2.0).expect("text");
    assert_eq!(app.take_log(), "light 360 360x800 2 active\n");
    assert_ne!(fingerprint(&app), small);
    app.set_theme(Theme::Dark).expect("theme");
    app.set_active(false).expect("phase");
    app.take_log();
    let sideways = Size {
        width: 800.0,
        height: 360.0,
    };
    app.resize(sideways).expect("turn");
    let log = app.take_log();
    assert!(log.ends_with("dark 800 800x360 2 background\n"), "{log}");
    assert_eq!(app.canvas().bounds().right, 1600);
}

#[test]
fn effects_follow_what_they_read() {
    let mut app = screen(
        "local count, double = ui.state(1), ui.state(0)
            ui.effect(function()
                double.value = count.value * 2
                print(`effect {count.value}`)
            end)
            return function()
                return ui.Text(double.value):frame({ maxWidth = math.huge, maxHeight = math.huge })
                    :onTap(function() count.value += 1 end)
            end",
    );
    assert_eq!(app.take_log(), "effect 1\n");
    tap(&mut app, TAP);
    assert_eq!(app.take_log(), "effect 2\n");
}

#[test]
fn scrollers_find_views_by_id() {
    let mut app = screen(
        "local scroller, seen = ui.scroller(), ui.state(0)
            return function()
                local rows = {}
                for index = 1, 100 do
                    rows[index] = ui.Column {}:frame({ width = 200, height = 50 }):id(index):onResize(function(area)
                        if index == 40 then print(`row {area.y}`) end
                    end)
                end
                return ui.Column {
                    ui.Column {}:frame({ width = 300, height = 50 }):onTap(function()
                        scroller:scrollTo(40, 'center')
                    end),
                    ui.Column {}:frame({ width = 300, height = 50 }):onTap(function()
                        ui.animate('default', function() scroller:scrollToOffset(0) end)
                    end),
                    ui.Scroll('vertical', { ui.Column(rows):gap(10) }):scroller(scroller)
                        :onScroll(function(place) seen.value = place.offset end),
                    ui.Text(`at {seen.value}`):onChange(seen.value, function(offset) print(`offset {offset}`) end),
                }
            end",
    );
    app.take_log();
    app.touch(Touch::Down(TAP)).expect("down");
    app.touch(Touch::Up(TAP)).expect("up");
    let log = app.take_log();
    assert!(log.contains("offset 20"), "{log}");
    let second = Point { x: 180.0, y: 75.0 };
    app.touch(Touch::Down(second)).expect("down");
    app.touch(Touch::Up(second)).expect("up");
    assert!(app.is_moving());
    app.advance(5000).expect("glide");
    let log = app.take_log();
    assert!(log.ends_with("offset 0\n"), "{log}");
}

#[test]
fn layout_choices_look_right() {
    let app = screen(
        "local long = 'This text is much too long for one line of this screen'
            return function()
                local wide = { maxWidth = math.huge }
                return ui.Column {
                    ui.Column {}:frame(wide):aspectRatio(3):background('accent'),
                    ui.Column {}:frame({ height = 40 }):aspectRatio(1):background('danger'),
                    ui.Row { ui.Text(long), ui.Text(long):layoutPriority(1) }:gap(8),
                    ui.Stack {
                        ui.Column {}:frame({ width = 60, height = 60 }):background('accent'):zIndex(1),
                        ui.Column {}:frame({ width = 120, height = 30 }):background('warning'),
                    },
                    ui.Row { ui.Text('a'), ui.Text('gone'):hidden(), ui.Text('b'), ui.Empty() }:gap(8),
                    ui.Column { ui.Text(long):fixedSize('horizontal') }:frame({ width = 200 }):clip(),
                }:gap(16)
            end",
    );
    looks_like(&app, "layout", 0xB4AE_F445_59B1_8F77);
}

#[test]
fn long_lists_scroll_to_rows_they_have_not_made() {
    let mut app = screen(
        "local scroller = ui.scroller()
            local items = {}
            for index = 1, 1000 do items[index] = { id = index } end
            return function()
                return ui.Column {
                    ui.Column {}:frame({ width = 300, height = 50 }):onTap(function()
                        scroller:scrollTo(500)
                    end),
                    ui.List(items, function(item) return item.id end, function(item)
                        return ui.Column {}:frame({ width = 200, height = 50 })
                            :onAppear(function() if item.id == 500 then print('made') end end)
                    end):scroller(scroller),
                }
            end",
    );
    assert_eq!(app.take_log(), "");
    tap(&mut app, TAP);
    assert_eq!(app.take_log(), "made\n");
}

const PLANNER: &str = include_str!("../../apps/planner.luau");

fn reopen(source: &str, saved: Saved) -> App {
    let bundle = Bundle {
        main: source.into(),
        saved,
        clock: Clock {
            milliseconds: 1_798_761_600_000,
            zone_minutes: 420,
        },
        ..Bundle::default()
    };
    open(&bundle, Screen::new(SIZE, 2.0, Theme::Light)).expect("the app should open")
}

#[test]
fn saved_values_come_back() {
    let source = app("return function()
        local visits = ui.saved('visits', 0)
        local notes = ui.saved('notes', {} :: any)
        print(visits.value, #notes.value, notes.value[1] and notes.value[1].title)
        return function()
            return ui.Column {}:frame({ maxWidth = math.huge, maxHeight = math.huge }):onTap(function()
                visits.value += 1
                notes.value = { { title = 'Chợ', done = false } }
            end)
        end
    end");
    let mut first = reopen(&source, Saved::new());
    assert_eq!(first.take_log(), "0 0 nil\n");
    assert!(first.take_saved().is_none());
    tap(&mut first, TAP);
    let saved = first.take_saved().expect("saved").clone();
    assert!(first.take_saved().is_none());
    assert_eq!(unpack_all(&pack(&saved)), Some(saved.clone()));
    let mut second = reopen(&source, saved.clone());
    assert_eq!(second.take_log(), "1 1 Chợ\n");
    let mut damaged = saved;
    damaged.insert("visits".into(), b"S\xFF\xFF".to_vec());
    damaged.insert("notes".into(), Vec::new());
    assert_eq!(reopen(&source, damaged).take_log(), "0 0 nil\n");
}

#[test]
fn apps_cannot_save_without_end_or_odd_things() {
    let source = |value: &str| {
        app(&format!(
            "return function()
                local kept = ui.saved('kept', {value})
                return function()
                    return ui.Column {{}}:frame({{ maxWidth = math.huge, maxHeight = math.huge }})
                        :onTap(function() kept.value = change(kept.value) end)
                end
            end"
        ))
    };
    let refused = |source: String| {
        let mut app = reopen(&source, Saved::new());
        app.touch(Touch::Down(TAP)).expect("down");
        app.touch(Touch::Up(TAP)).expect_err("refused").to_string()
    };
    let large = source("''").replace("change(kept.value)", "string.rep('a', 2_000_000)");
    assert!(refused(large).contains("more than 1 MiB"));
    let odd = source("{} :: any").replace("change(kept.value)", "{ function() end }");
    assert!(refused(odd).contains("a function can't be saved"));
    let endless = source("{} :: any").replace(
        "kept.value = change(kept.value)",
        "local loop: any = {} loop[1] = loop kept.value = loop",
    );
    assert!(refused(endless).contains("nested too deeply"));
}

#[test]
fn dates_follow_the_calendar() {
    let source = app("return function()
        local now = ui.now()
        print(ui.formatDate(now, 'dddd d MMMM yyyy HH:mm:ss'))
        print(ui.formatDate(ui.add(ui.date({ year = 2024, month = 1, day = 31 }), { months = 1 })))
        print(ui.formatDate(ui.add(ui.date({ year = 2023, month = 12, day = 31 }), { days = 1 }), 'yyyy-MM-dd'))
        print(ui.daysIn(1900, 2), ui.daysIn(2000, 2), ui.weekday(ui.date({ year = 1969, month = 7, day = 20 })))
        print(ui.formatDate(ui.date({ year = 1, month = 1, day = 1, hour = 15 }), 'dddd, h a'))
        print(ui.formatNumber(-1234567.891, { places = 2, before = '$' }), ui.formatNumber(999), ui.formatNumber(-0.2))
        print(pcall(ui.date, { year = 2023, month = 2, day = 29 }))
        local day, wrong = ui.date({ year = 1890, month = 1, day = 1 }), 0
        for count = 1, 80_000 do
            local after = ui.add(day, { days = 1 })
            local turns = after.day == 1 and day.day == ui.daysIn(day.year, day.month)
            if not (turns or after.day == day.day + 1 and after.month == day.month) then wrong += 1 end
            day = after
        end
        print(wrong, ui.formatDate(day))
        return function() return ui.Empty() end
    end");
    let log = reopen(&source, Saved::new()).take_log();
    let lines: Vec<&str> = log.lines().collect();
    assert_eq!(lines[0], "Friday 1 January 2027 07:00:00");
    assert_eq!(lines[1], "29 Feb 2024");
    assert_eq!(lines[2], "2024-01-01");
    assert_eq!(lines[3], "28 29 7");
    assert_eq!(lines[4], "Monday, 3 PM");
    assert_eq!(lines[5], "-$1,234,567.89 999 0");
    assert!(lines[6].contains("can't have the day 29"), "{log}");
    assert_eq!(lines[7], "0 13 Jan 2109");
}

#[test]
fn fields_take_focus_from_state() {
    let mut app = screen(
        "local first, second, focus = ui.state(''), ui.state(''), ui.state(false :: any)
            return function()
                local wide = { maxWidth = math.huge }
                return ui.Column {
                    ui.Column {}:frame(wide):height(50):onTap(function()
                        focus.value = if focus.value == 'first' then 'second' elseif focus.value then false else 'first'
                    end),
                    ui.TextField('one', first):focused(focus, 'first'):frame(wide),
                    ui.TextField('two', second):focused(focus, 'second'):frame(wide),
                    ui.Text('x'):onChange(focus.value, function(now) print(now) end)
                        :onChange(first.value .. '/' .. second.value, print),
                }:frame({ maxWidth = math.huge, maxHeight = math.huge, align = 'top' })
            end",
    );
    let typed = |app: &mut App, letters: &str| {
        app.type_key(&KeyPress::Text(letters.into())).expect("type");
    };
    app.take_log();
    tap(&mut app, TAP);
    typed(&mut app, "a");
    assert_eq!(app.take_log(), "first\na/\n");
    tap(&mut app, TAP);
    typed(&mut app, "b");
    assert_eq!(app.take_log(), "second\na/b\n");
    tap(&mut app, TAP);
    typed(&mut app, "c");
    assert_eq!(app.take_log(), "false\n");
    tap(&mut app, Point { x: 180.0, y: 60.0 });
    typed(&mut app, "d");
    assert!(app.take_log().ends_with("d/b\n"));
}

#[test]
fn planner_plans() {
    let mut app = reopen(PLANNER, Saved::new());
    looks_like(&app, "planner-empty", 0x1A61_2B17_7DD1_8AD1);
    tap(&mut app, Point { x: 335.0, y: 24.0 });
    app.advance(1000).expect("open");
    tap(&mut app, Point { x: 30.0, y: 427.0 });
    app.type_key(&KeyPress::Text("Market".into()))
        .expect("type");
    looks_like(&app, "planner-adding", 0xDD99_D5C6_6310_B221);
    app.type_key(&KeyPress::Return).expect("return");
    app.advance(1000).expect("close");
    looks_like(&app, "planner-one", 0xA75B_C6FE_5A34_82AC);
    tap(&mut app, Point { x: 300.0, y: 24.0 });
    app.advance(1000).expect("menu");
    looks_like(&app, "planner-menu", 0x7032_E35D_7B6F_AEF2);
    tap(&mut app, Point { x: 200.0, y: 108.0 });
    app.advance(1000).expect("choices");
    looks_like(&app, "planner-choices", 0x9A95_984F_29BC_1048);
    assert!(app.take_saved().is_some());
}

#[test]
fn context_menus_open_on_a_long_press() {
    let mut app = screen(
        "return function()
            return ui.Column { ui.Text('Hold me'):contextMenu({
                { label = 'Say hello', run = function() print('hello') end },
            }) }:frame({ maxWidth = math.huge, maxHeight = math.huge })
        end",
    );
    let middle = Point { x: 180.0, y: 400.0 };
    app.touch(Touch::Down(middle)).expect("down");
    app.advance(600).expect("hold");
    app.touch(Touch::Up(middle)).expect("up");
    app.advance(600).expect("menu");
    tap(&mut app, Point { x: 200.0, y: 440.0 });
    assert_eq!(app.take_log(), "hello\n");
}

fn heard(app: &App) -> Vec<(String, String, Role)> {
    let items = app.spoken().into_iter();
    items
        .map(|item| (item.label, item.value, item.role))
        .collect()
}

fn find(app: &App, label: &str) -> Spoken {
    let mut items = app.spoken().into_iter();
    let found = items.find(|item| item.label == label);
    found.unwrap_or_else(|| panic!("nothing says {label}: {:?}", heard(app)))
}

#[test]
fn screen_readers_hear_every_control() {
    let item = |label: &str, value: &str, role| (label.to_owned(), value.to_owned(), role);
    let mut app = screen(
        "local on, level, name = ui.state(false), ui.state(0.5), ui.state('Lan')
            return function()
                return ui.Column {
                    ui.Text('Plain words'),
                    ui.Icon('star'),
                    ui.Button(ui.Label('Add', 'add'), function() print('added') end),
                    ui.Button(ui.Icon('delete'), function() end):describe({ label = 'Remove', hint = 'Cannot be undone' }),
                    ui.Toggle('Wi-Fi', on),
                    ui.Slider(level, { label = 'Volume' }),
                    ui.TextField('Name', name),
                    ui.TextField('PIN', name, { secure = true }),
                    ui.Row { ui.Text('3'), ui.Text('messages') }:describe({}),
                    ui.Text('Secret'):describe({ hidden = true }),
                    ui.Button('Off', function() print('never') end):disabled(),
                }
            end",
    );
    assert_eq!(
        heard(&app),
        [
            item("Plain words", "", Role::Plain),
            item("Add", "", Role::Button),
            item("Remove", "", Role::Button),
            item("Wi-Fi", "off", Role::Toggle),
            item("Volume", "50%", Role::Slider),
            item("Name", "Lan", Role::Field),
            item("PIN", "•••", Role::Field),
            item("3, messages", "", Role::Plain),
            item("Off", "", Role::Button),
        ]
    );
    assert_eq!(find(&app, "Remove").hint, "Cannot be undone");
    app.activate(find(&app, "Wi-Fi").key.expect("key"))
        .expect("activate");
    app.adjust(find(&app, "Volume").key.expect("key"), true)
        .expect("adjust");
    app.activate(find(&app, "Add").key.expect("key"))
        .expect("activate");
    let off = find(&app, "Off");
    assert!(off.is_disabled);
    app.activate(off.key.expect("key")).expect("activate");
    assert_eq!(find(&app, "Wi-Fi").value, "on");
    assert_eq!(find(&app, "Volume").value, "60%");
    assert_eq!(app.take_log(), "added\n");
}

#[test]
fn screen_readers_stay_inside_what_is_open() {
    let mut app = reopen(PLANNER, Saved::new());
    app.activate(find(&app, "more").key.expect("key"))
        .expect("activate");
    let labels: Vec<String> = app.spoken().into_iter().map(|item| item.label).collect();
    assert_eq!(labels, ["Show latest first", "Remove all"]);
}

#[test]
fn apps_ask_the_phone_for_things() {
    let mut app = screen(
        "return function()
            return ui.Link('Help', 'https://example.com/help'):frame({ maxWidth = math.huge, maxHeight = math.huge })
                :onAppear(function() ui.copy('words') ui.buzz() end)
        end",
    );
    let asked = |app: &mut App| -> Vec<(String, String)> {
        let requests = app.take_requests().into_iter();
        requests
            .map(|request| (request.kind, request.text))
            .collect()
    };
    let pair = |kind: &str, text: &str| (kind.to_owned(), text.to_owned());
    assert_eq!(
        asked(&mut app),
        [pair("copy", "words"), pair("buzz", "light")]
    );
    app.activate(find(&app, "Help").key.expect("key"))
        .expect("activate");
    assert_eq!(asked(&mut app), [pair("open", "https://example.com/help")]);
}

#[test]
fn mixed_text_looks_right() {
    let mut app = screen(
        "local long = 'Một dòng chữ rất dài không thể vừa trong một hàng của màn hình'
            return function()
                return ui.Column {
                    ui.Text {
                        'Read the ',
                        ui.Text('terms'):underline():color('accent'):onTap(function() print('terms') end),
                        ', then pay ',
                        ui.Text('$20'):strikethrough():color('secondary'),
                        ui.Text(' $15'):bold(),
                        '. Prices can change at any time, so look again tomorrow.',
                    }:lineSpacing(6),
                    ui.Text(long):lineLimit(1),
                    ui.Text(long):lineLimit(1):truncate('middle'),
                    ui.Text(long):lineLimit(1):truncate('start'),
                    ui.Text(long):lineLimit(1):shrinkText(0.5),
                    ui.Column { ui.Text('11:11'), ui.Text('20:48') }:evenDigits():align('leading'),
                    ui.Text('đường phố'):textCase('upper'):letterSpacing(3),
                }:gap(16):padding(16)
            end",
    );
    looks_like(&app, "mixed-text", 0x7600_55B9_D0AE_E1B0);
    app.activate(find(&app, "terms").key.expect("key"))
        .expect("activate");
    assert_eq!(app.take_log(), "terms\n");
    assert!(find(&app, "Read the terms, then pay $20 $15. Prices can change at any time, so look again tomorrow.").key.is_none());
}

fn flick(app: &mut App, from: Point, to: Point) {
    app.touch(Touch::Down(from)).expect("down");
    for step in 1..=4_u8 {
        let share = f32::from(step) / 4.0;
        app.advance(10).expect("time");
        app.touch(Touch::Move(Point {
            x: (to.x - from.x).mul_add(share, from.x),
            y: (to.y - from.y).mul_add(share, from.y),
        }))
        .expect("move");
    }
    app.touch(Touch::Up(to)).expect("up");
    for _ in 0..200 {
        app.advance(16).expect("rest");
    }
}

const fn at(x: f32, y: f32) -> Point {
    Point { x, y }
}

#[test]
fn pages_turn_one_at_a_time() {
    let mut app = screen(
        "local page = ui.state(1)
            return function()
                local pages = {}
                for index = 1, 4 do
                    pages[index] = ui.Text(`Page number {index}`):onTap(function() page.value = 4 end)
                end
                return ui.Pages(page, pages):onChange(page.value, print)
            end",
    );
    app.take_log();
    flick(&mut app, at(300.0, 300.0), at(60.0, 300.0));
    assert_eq!(app.take_log(), "2\n");
    flick(&mut app, at(200.0, 300.0), at(190.0, 300.0));
    assert_eq!(app.take_log(), "");
    flick(&mut app, at(60.0, 300.0), at(300.0, 300.0));
    assert_eq!(app.take_log(), "1\n");
    tap(&mut app, at(180.0, 384.0));
    app.advance(3000).expect("glide");
    assert_eq!(app.take_log(), "4\n");
    looks_like(&app, "pages", 0x178E_A8E6_58E0_E0CF);
}

#[test]
fn headers_stay_and_rows_snap() {
    let mut app = screen(
        "return function()
            local rows = {}
            for group = 1, 6 do
                rows[#rows + 1] = ui.Text(`Group {group}`):frame({ maxWidth = math.huge, minHeight = 40 })
                    :background('surface'):pinned()
                for index = 1, 5 do
                    rows[#rows + 1] = ui.Text(`Row {group}.{index}`):height(60)
                end
            end
            return ui.Scroll('vertical', rows):snaps('views'):onScroll(function(place) print(place.offset) end)
        end",
    );
    app.take_log();
    flick(&mut app, at(180.0, 500.0), at(180.0, 290.0));
    let log = app.take_log();
    let last: f32 = log.lines().last().expect("offset").parse().expect("number");
    let starts = (0..36).scan(0.0_f32, |along, row| {
        let start = *along;
        *along += if row % 6 == 0 { 40.0 } else { 60.0 };
        Some(start)
    });
    assert!(
        starts.into_iter().any(|start| (start - last).abs() < 0.1),
        "{last}"
    );
    looks_like(&app, "pinned", 0xC9A7_8E2D_9327_B63B);
}

#[test]
fn sheets_follow_the_finger() {
    let mut app = screen(
        "local open, locked = ui.state(true), ui.state(false)
            return function()
                return ui.Text('Behind'):onChange(open.value, print):sheet(open, function()
                    return ui.Text('Inside'):onResize(function(area) print(area.y // 1) end)
                        :onTap(function() locked.value = true end)
                end, { sizes = { 'medium', 'large' }, locked = locked.value })
            end",
    );
    app.advance(1000).expect("open");
    app.take_log();
    flick(&mut app, at(180.0, 600.0), at(180.0, 350.0));
    assert!(app.take_log().ends_with("80\n"));
    flick(&mut app, at(180.0, 300.0), at(180.0, 500.0));
    assert!(app.take_log().ends_with("416\n"));
    tap(&mut app, at(180.0, 425.0));
    flick(&mut app, at(180.0, 450.0), at(180.0, 790.0));
    assert!(!app.take_log().contains("false"));
}

#[test]
fn flicking_a_sheet_down_closes_it() {
    let mut app = screen(
        "local open = ui.state(true)
            return function()
                return ui.Text('Behind'):onChange(open.value, print):sheet(open, function()
                    return ui.Text('Inside'):height(300)
                end)
            end",
    );
    app.advance(1000).expect("open");
    flick(&mut app, at(180.0, 600.0), at(180.0, 620.0));
    assert_eq!(app.take_log(), "");
    flick(&mut app, at(180.0, 600.0), at(180.0, 780.0));
    assert_eq!(app.take_log(), "false\n");
}

#[test]
fn keyboards_fit_what_is_typed() {
    let mut app = screen(
        "local mail, note, phone = ui.state(''), ui.state(''), ui.state('')
            local function seen(value) return function(now) print(now) end end
            return function()
                local wide = { maxWidth = math.huge }
                return ui.Column {
                    ui.TextField('Mail', mail):keyboard('email'):submitLabel('next'):frame(wide):height(40),
                    ui.TextField('Note', note):capitals('sentences'):submitLabel('done'):frame(wide):height(40),
                    ui.TextField('Phone', phone):keyboard('phone'):frame(wide):height(40),
                    ui.Text(note.value),
                }:frame({ maxWidth = math.huge, maxHeight = math.huge, align = 'top' })
            end",
    );
    tap(&mut app, at(180.0, 20.0));
    looks_like(&app, "keyboard-email", 0xDBA2_167B_42AB_AE0A);
    tap(&mut app, at(180.0, 100.0));
    looks_like(&app, "keyboard-phone", 0xA6C7_AB15_52E9_DFD2);
    tap(&mut app, at(180.0, 60.0));
    for key in [
        at(20.0, 622.0),
        at(54.0, 622.0),
        at(267.0, 772.0),
        at(180.0, 772.0),
        at(20.0, 622.0),
    ] {
        tap(&mut app, key);
    }
    assert_eq!(find(&app, "Note").value, "Qw. Q");
    looks_like(&app, "keyboard-sentences", 0x7B3F_AD32_EE12_08DE);
}

#[test]
fn chats_start_at_the_end_and_stay_there() {
    let mut app = screen(
        "local count = ui.state(30)
            return function()
                local rows = {}
                for index = 1, count.value do
                    rows[index] = ui.Text(`Message {index}`):frame({ width = 300, height = 50 })
                        :onTap(function() count.value += 1 end)
                end
                return ui.Scroll('vertical', rows):scroll({ start = 'bottom' })
                    :onScroll(function(place) print(place.offset, place.furthest) end)
            end",
    );
    assert!(app.take_log().ends_with("700 700\n"));
    tap(&mut app, at(180.0, 780.0));
    assert!(app.take_log().ends_with("750 750\n"));
    flick(&mut app, at(180.0, 300.0), at(180.0, 400.0));
    let log = app.take_log();
    tap(&mut app, at(180.0, 780.0));
    let after = app.take_log();
    let offset = |log: &str| {
        log.lines()
            .last()
            .and_then(|line| line.split(' ').next().map(str::to_owned))
    };
    assert_eq!(offset(&log), offset(&after));
}

#[test]
fn scroll_bars_show_only_while_moving() {
    let mut app = screen(
        "local open = ui.state(true)
            return function()
                local rows = {}
                for index = 1, 30 do rows[index] = ui.Text(`Row {index}`):frame({ width = 300, height = 50 }) end
                return ui.Scroll('vertical', rows):scroll({ enabled = true })
            end",
    );
    let still = fingerprint(&app);
    app.touch(Touch::Down(at(180.0, 400.0))).expect("down");
    app.touch(Touch::Move(at(180.0, 380.0))).expect("move");
    app.touch(Touch::Move(at(180.0, 300.0))).expect("move");
    looks_like(&app, "scroll-bar", 0x8F11_B7B4_EE8B_A8B2);
    app.touch(Touch::Move(at(180.0, 400.0))).expect("move");
    assert_ne!(fingerprint(&app), still);
    app.touch(Touch::Up(at(180.0, 400.0))).expect("up");
    app.advance(3000).expect("rest");
    assert_eq!(fingerprint(&app), still);
}

#[test]
fn lists_choose_one_or_many_rows() {
    let mut app = screen(
        "local one, many = ui.state(false :: any), ui.state({} :: any)
            local items = { 'Mai', 'Lan', 'Minh' }
            local function key(item) return item end
            return function()
                local names = {}
                for name in many.value do table.insert(names, name) end
                table.sort(names)
                return ui.Column {
                    ui.List(items, key, function(item)
                        return ui.Text(item):badge(#item):row({ divided = item ~= 'Lan' })
                    end):selection(one):height(200),
                    ui.List(items, key, function(item)
                        return ui.Text(item):row({ selectable = item ~= 'Lan', background = 'surface' })
                    end):selection(many):height(200),
                    ui.Text('x'):onChange(one.value, print):onChange(table.concat(names, ','), print),
                }:frame({ maxWidth = math.huge, maxHeight = math.huge, align = 'top' })
            end",
    );
    app.take_log();
    tap(&mut app, at(100.0, 70.0));
    assert_eq!(app.take_log(), "Lan\n");
    for y in [215.0, 262.0, 310.0] {
        tap(&mut app, at(100.0, y));
    }
    assert_eq!(app.take_log(), "Mai\nMai,Minh\n");
    looks_like(&app, "list-chosen", 0x4292_AE1B_6B26_2778);
    tap(&mut app, at(100.0, 215.0));
    assert_eq!(app.take_log(), "Minh\n");
}

#[test]
fn small_extras_look_right() {
    let mut app = screen(
        "local open, words, scope = ui.state(false), ui.state(''), ui.state('all')
            return function()
                return ui.Screen('Extras', {
                    ui.FitFirst { ui.Text('This wide text does not fit on the screen at all'), ui.Text('Short') },
                    ui.Column { ui.Text('Hidden words that are not ready'), ui.Icon('star') }:redacted(),
                    ui.Text('Ask'):popover(open, function() return ui.Text('More about this') end)
                        :onTap(function() open.value = true end),
                    ui.TextArea('Notes', ui.state('')),
                }):searchable(words, {
                    scope = scope,
                    scopes = { { label = 'All', value = 'all' }, { label = 'Unread', value = 'unread' } },
                    suggestions = function(typed) return { typed .. 'Lan', typed .. 'Minh' } end,
                }):bar('bottom', ui.Text('Now playing'):padding(12))
            end",
    );
    looks_like(&app, "extras", 0x916B_0BF7_65EE_50B1);
    app.activate(find(&app, "Ask").key.expect("key"))
        .expect("open");
    app.advance(1000).expect("fade");
    looks_like(&app, "extras-popover", 0x62E1_C949_6CCF_2484);
    tap(&mut app, at(20.0, 700.0));
    app.advance(1000).expect("fade");
    app.activate(find(&app, "Search").key.expect("key"))
        .expect("search");
    looks_like(&app, "extras-search", 0xD4B6_C1FF_F1FE_0DA3);
    app.activate(find(&app, "Minh").key.expect("key"))
        .expect("choose");
    assert_eq!(find(&app, "Search").value, "Minh");
}

#[test]
fn changes_can_skip_their_animation() {
    let mut app = screen(
        "local wide = ui.state(false)
            return function()
                return ui.Column {}:frame({ width = if wide.value then 300 else 100, height = 50 })
                    :background('accent'):animate('default', wide.value)
                    :onTap(function()
                        ui.withoutAnimation(function() wide.value = not wide.value end)
                    end)
            end",
    );
    tap(&mut app, at(180.0, 400.0));
    assert!(!app.is_moving());
}

#[test]
fn views_can_be_arranged_by_the_app() {
    let mut app = screen(
        "local words = ui.state({ 'Hà Nội', 'Huế', 'Đà Nẵng', 'Hội An', 'Đà Lạt', 'Cần Thơ', 'Sapa' })
            return function()
                local tags = {}
                for index, word in words.value do
                    tags[index] = ui.Text(word):padding(12):border('separator'):id(word)
                end
                return ui.Column {
                    ui.Flow(tags):onTap(function() words.value = { 'Sapa', 'Huế' } end),
                    ui.Text('After'),
                    ui.Arrange({ ui.Text('A'), ui.Text('B'), ui.Text('C') }, function(sizes, room)
                        local places = {}
                        for index in sizes do places[index] = { x = index * 40, y = index * 30 } end
                        return places, { width = room.width, height = 150 }
                    end):background('surface'),
                }:gap(16):padding(16):frame({ maxWidth = math.huge, maxHeight = math.huge, align = 'top' })
            end",
    );
    looks_like(&app, "arranged", 0xB722_0FC8_FA85_5310);
    tap(&mut app, at(40.0, 40.0));
    looks_like(&app, "arranged-less", 0xFD34_5998_4F3A_B6B6);
}

#[test]
fn values_travel_up_to_the_views_outside() {
    let mut app = screen(
        "local height = ui.key('height', 0)
            local count = ui.state(2)
            local Child = ui.component(function(props)
                return function() return ui.Text('row'):report(height, props.value) end
            end)
            return function()
                local rows = {}
                for index = 1, count.value do rows[index] = Child({ value = index * 10 }) end
                return ui.Column {
                    ui.Column(rows):onReport(height, function(all) print('inner', table.concat(all, ',')) end),
                    ui.Text('last'):report(height, 5),
                }:frame({ maxWidth = math.huge, maxHeight = math.huge })
                    :onTap(function() count.value += 1 end)
                    :onReport(height, function(all) print('outer', table.concat(all, ',')) end)
            end",
    );
    assert_eq!(app.take_log(), "inner 10,20\nouter 10,20,5\n");
    tap(&mut app, TAP);
    assert_eq!(app.take_log(), "inner 10,20,30\nouter 10,20,30,5\n");
}

#[test]
fn rows_move_after_a_long_press() {
    let mut app = screen(
        "local items = ui.list({ 'one', 'two', 'three', 'four' })
            return function()
                return ui.List(items.items, function(item) return item end, function(item)
                    return ui.Text(item)
                end):onMove(function(from, to) items:move(from, to) print(table.concat(items.items, ' ')) end)
            end",
    );
    let start = at(60.0, 20.0);
    app.touch(Touch::Down(start)).expect("down");
    app.advance(600).expect("hold");
    app.touch(Touch::Move(at(60.0, 60.0))).expect("move");
    app.touch(Touch::Move(at(60.0, 110.0))).expect("move");
    app.advance(1000).expect("shift");
    looks_like(&app, "row-lifted", 0x2EDD_BA45_EF4C_6B23);
    app.touch(Touch::Up(at(60.0, 110.0))).expect("up");
    assert_eq!(app.take_log(), "two three one four\n");
    flick(&mut app, start, at(60.0, 110.0));
    assert_eq!(app.take_log(), "");
}

const EFFECTS: &str = "local moved = ui.state(0)
    local function swatch(change)
        return change(ui.Stack {
            ui.Stack({}):width(52):height(52):background(ui.linearGradient({ { hex = '#FF3B30' }, { hex = '#0A84FF' } })),
            ui.Text('Aa'):bold():color('white'),
        })
    end
    return function()
        return ui.Column {
            ui.Row {
                swatch(function(view) return view end),
                swatch(function(view) return view:blur(4) end),
                swatch(function(view) return view:saturation(0) end),
                swatch(function(view) return view:hueRotate(120) end),
                swatch(function(view) return view:invert() end),
            }:gap(12),
            ui.Row {
                swatch(function(view) return view:brightness(0.3) end),
                swatch(function(view) return view:contrast(3) end),
                swatch(function(view) return view:multiply({ hex = '#00FF00' }) end),
                swatch(function(view) return view:mask(ui.Circle()) end),
                swatch(function(view) return view:opacity(0.5):flatten() end),
            }:gap(12),
            ui.Stack {
                ui.Row {
                    ui.Stack({}):width(80):height(80):background('danger'):offset(moved.value, 0),
                    ui.Stack({}):width(80):height(80):background('accent'),
                    ui.Stack({}):width(80):height(80):background('warning'),
                },
                ui.Text('Frosted'):padding(20):corner(16):background({ material = 'thin' }),
            },
            ui.Stack {
                ui.Stack({}):width(200):height(60):background({ hex = '#FF9500' }),
                ui.Circle():color({ hex = '#00A0FF' }):frame({ width = 90, height = 90 }):blend('multiply'),
            }:blur(moved.value / 10),
            ui.Text('Gradient words'):font(34):bold():color('clear')
                :background(ui.linearGradient({ 'danger', 'accent' })):mask(ui.Text('Gradient words'):font(34):bold():color('black')),
        }:gap(20):padding(16):frame({ maxWidth = math.huge, maxHeight = math.huge, align = 'top' })
            :onTap(function() moved.value = 20 end)
    end";

#[test]
fn views_can_be_blurred_recolored_masked_and_blended() {
    let mut app = screen(EFFECTS);
    looks_like(&app, "effects", 0xCEB7_1109_13DA_5A76);
    tap(&mut app, TAP);
    looks_like(&app, "effects-moved", 0x44E5_BA9A_F145_B2B6);
    let partly = app.canvas().pixels().to_vec();
    app.set_theme(Theme::Dark).expect("dark");
    app.set_theme(Theme::Light).expect("light");
    let whole = app.canvas().pixels();
    let wrong = partly.iter().zip(whole).filter(|(one, other)| one != other);
    assert_eq!(wrong.count(), 0);
}

#[test]
fn every_blending_has_its_own_result() {
    let mut app = screen(
        "local names = { 'normal', 'multiply', 'screen', 'overlay', 'darken', 'lighten', 'colorDodge',
                'colorBurn', 'softLight', 'hardLight', 'difference', 'exclusion', 'hue', 'saturation',
                'color', 'luminosity', 'atop', 'behind', 'erase', 'darker', 'lighter' }
            return function()
                local cells = {}
                for index, name in names do
                    cells[index] = ui.Column {
                        ui.Stack {
                            ui.Stack({}):width(50):height(36):background({ hex = '#C07030' }):offset(-8, 0),
                            ui.Stack({}):width(50):height(36):background({ hex = '#3090C0' }):offset(8, 6):blend(name),
                        }:flatten(),
                        ui.Text(name):font('caption'),
                    }:gap(10):id(name)
                end
                return ui.Grid(4, cells):gap(14):padding(8)
            end",
    );
    looks_like(&app, "blendings", 0x7DAE_AE89_8EC2_7C91);
    assert_eq!(app.take_log(), "");
}

fn hold(app: &mut App, point: Point) {
    app.touch(Touch::Down(point)).expect("down");
    app.advance(600).expect("hold");
    app.touch(Touch::Up(point)).expect("up");
    app.advance(1000).expect("settle");
}

fn drag(app: &mut App, from: Point, to: Point) {
    app.touch(Touch::Down(from)).expect("down");
    app.touch(Touch::Move(to)).expect("move");
    app.touch(Touch::Up(to)).expect("up");
    app.advance(1000).expect("settle");
}

fn asked(app: &mut App) -> Vec<(String, String)> {
    let requests = app.take_requests().into_iter();
    requests.map(|one| (one.kind, one.text)).collect()
}

fn pair(kind: &str, text: &str) -> (String, String) {
    (kind.to_owned(), text.to_owned())
}

#[test]
fn words_in_a_field_can_be_cut_copied_and_replaced() {
    let mut app = screen(
        "local name = ui.state('Xin chào Việt Nam')
            return function()
                return ui.Column {
                    ui.Spacer():height(100),
                    ui.TextField('Name', name):frame({ maxWidth = math.huge }),
                }:padding(16):frame({ maxWidth = math.huge, maxHeight = math.huge, align = 'top' })
                    :onChange(name.value, print)
            end",
    );
    let word = at(75.0, 130.0);
    hold(&mut app, word);
    looks_like(&app, "field-word", 0xFCBA_9261_5730_C9B8);
    tap(&mut app, at(102.0, 88.0));
    assert_eq!(asked(&mut app), [pair("copy", "chào")]);
    hold(&mut app, word);
    tap(&mut app, at(60.0, 88.0));
    assert_eq!(asked(&mut app), [pair("copy", "chào")]);
    assert_eq!(app.take_log(), "Xin  Việt Nam\n");
    app.paste("mời\nbạn").expect("paste");
    assert_eq!(app.take_log(), "Xin mời bạn Việt Nam\n");
}

#[test]
fn text_can_be_selected_when_the_app_allows_it() {
    let mut app = screen(
        "return function()
                return ui.Column {
                    ui.Text('Only look at this line'),
                    ui.Text { 'The quick ', ui.Text('brown fox'):bold(), ' jumps over the lazy dog while the sun goes down' }
                        :selectable(),
                }:gap(40):padding(24):frame({ maxWidth = math.huge, maxHeight = math.huge })
                    :onTap(function() print('tapped') end)
            end",
    );
    hold(&mut app, at(180.0, 358.0));
    looks_like(&app, "text-plain", 0x8215_14D4_D2C2_E54D);
    hold(&mut app, at(140.0, 420.0));
    looks_like(&app, "text-word", 0xD0A2_652F_6375_988E);
    drag(&mut app, at(169.0, 437.0), at(120.0, 460.0));
    looks_like(&app, "text-more", 0x8664_2589_9F46_49C8);
    tap(&mut app, at(127.0, 375.0));
    let words = "brown fox jumps over the lazy dog w";
    assert_eq!(asked(&mut app), [pair("copy", words)]);
    looks_like(&app, "text-plain", 0x8215_14D4_D2C2_E54D);
}

#[test]
fn a_secret_can_be_replaced_but_not_copied() {
    let mut app = screen(
        "local pin = ui.state('sesame')
            return function()
                return ui.Column {
                    ui.Spacer():height(100),
                    ui.TextField('PIN', pin, { secure = true }):frame({ maxWidth = math.huge }),
                }:padding(16):frame({ maxWidth = math.huge, maxHeight = math.huge, align = 'top' })
                    :onChange(pin.value, print)
            end",
    );
    hold(&mut app, at(40.0, 130.0));
    looks_like(&app, "secret", 0x6FC1_AE38_9517_F83F);
    app.paste("open").expect("paste");
    assert_eq!(app.take_log(), "open\n");
    assert_eq!(asked(&mut app), []);
}

#[test]
fn phases_follow_each_other() {
    let mut app = screen(
        "local tries = ui.state(0)
            return function()
                return ui.Column {
                    ui.Phases({ 'small', 'large' }, function(phase)
                        print('always', phase)
                        return ui.Rectangle():fill('text'):frame({ width = if phase == 'small' then 40 else 200, height = 40 })
                    end, { curve = function() return { curve = 'linear', duration = 0.4 } end }),
                    ui.Phases({ 0, -20, 20 }, function(shift)
                        print('asked', shift)
                        return ui.Text('Wrong PIN'):offset(shift, 0)
                    end, { when = tries.value, curve = function() return { curve = 'easeOut', duration = 0.1 } end }),
                    ui.Button('Try', function() tries.value += 1 end),
                }:gap(20)
            end",
    );
    assert_eq!(app.take_log(), "always small\nasked 0\n");
    app.advance(201).expect("half");
    looks_like(&app, "phases-half", 0x005F_244C_69E6_1DAF);
    app.advance(200).expect("arrived");
    assert_eq!(app.take_log(), "always large\nalways small\n");
    let button = find(&app, "Try").key.expect("key");
    app.activate(button).expect("activate");
    for _ in 0..3 {
        app.advance(110).expect("phase");
    }
    let log = app.take_log();
    let asked: Vec<&str> = log
        .lines()
        .filter(|line| line.starts_with("asked"))
        .collect();
    assert_eq!(asked, ["asked 0", "asked -20", "asked 20", "asked 0"]);
}

#[test]
fn keyframes_move_each_value_on_its_own_track() {
    let mut app = screen(
        "local function show(values)
                return ui.Rectangle():fill('text'):frame({ width = 60, height = 60 })
                    :offset(0, values.height):scale(values.size)
            end
            local tracks = {
                height = {
                    { at = 0, value = 0 },
                    { at = 0.2, value = -120, curve = 'easeOut' },
                    { at = 0.4, value = 0, curve = 'easeIn' },
                },
                size = { { at = 0.1, value = 1 }, { at = 0.2, value = 1.5 }, { at = 0.4, value = 1 } },
            }
            for _, seconds in { 0, 0.1, 0.15, 0.2, 0.3, 0.4, 9 } do
                local values = ui.valuesAt(tracks, seconds)
                print(string.format('%.2f %.3f', values.height, values.size))
            end
            local steady = { { at = 0, value = 0 }, { at = 1, value = 10 }, { at = 2, value = 20 }, { at = 3, value = 30 } }
            local other = { { at = 0, value = 0 }, { at = 1, value = 10, curve = 'jump' }, { at = 2, value = 20, curve = 'bouncy' } }
            for _, seconds in { 0.9, 1, 1.5, 1.2 } do
                local values = ui.valuesAt({ steady = steady, other = other }, seconds)
                print(string.format('%.3f %.3f', values.steady, values.other))
            end
            local jumps = ui.state(0)
            return function()
                return ui.Column {
                    ui.Keyframes(tracks, show, { when = jumps.value }),
                    ui.Button('Jump', function() jumps.value += 1 end),
                }:gap(20)
            end",
    );
    assert_eq!(
        app.take_log(),
        "0.00 1.000\n-82.16 1.000\n-108.78 1.250\n-120.00 1.500\n-82.15 1.250\n0.00 1.000\n0.00 1.000\n\
         8.910 0.000\n10.000 10.000\n15.000 20.145\n12.000 18.737\n"
    );
    looks_like(&app, "keyframes-rest", 0xF7F3_B0AB_2063_4F5A);
    let button = find(&app, "Jump").key.expect("key");
    app.activate(button).expect("activate");
    for _ in 0..10 {
        app.advance(16).expect("step");
    }
    looks_like(&app, "keyframes-up", 0x7AEE_6A76_CF58_F692);
    app.advance(400).expect("down");
    app.advance(16).expect("still");
    looks_like(&app, "keyframes-rest", 0xF7F3_B0AB_2063_4F5A);
}

#[test]
fn views_enter_and_leave_in_their_own_ways() {
    let mut app = screen(
        "local shown = ui.state(false)
            local curve = { curve = 'linear', duration = 0.4 }
            local function card(title, move)
                return ui.Text(title):padding(12):frame({ width = 200 }):background('surface'):transition(move, curve)
            end
            return function()
                return ui.Column {
                    ui.Button('Switch', function() shown.value = not shown.value end),
                    shown.value and card('Blur', 'blur'),
                    shown.value and card('Push', 'push'),
                    shown.value and card('Up and fading', { { y = 40 }, 'fade' }),
                    shown.value and card('Grows, then drops', { enter = { scale = 0.2 }, leave = { { edge = 'bottom', opacity = 0 } } }),
                    shown.value and card('Shrinks', { scale = 0.2 }),
                }:gap(12):padding({ top = 60 }):frame({ maxWidth = math.huge, maxHeight = math.huge, align = 'top' })
            end",
    );
    let button = find(&app, "Switch").key.expect("key");
    app.activate(button).expect("activate");
    app.advance(200).expect("half in");
    looks_like(&app, "transitions-in", 0xA958_6715_1E0A_3C79);
    app.advance(400).expect("in");
    app.activate(button).expect("activate");
    app.advance(200).expect("half out");
    looks_like(&app, "transitions-out", 0x22EA_BF85_7C1F_F5BE);
    app.advance(400).expect("out");
    assert!(!app.is_moving());
}

#[test]
fn a_shared_view_flies_to_its_new_place() {
    let mut app = screen(
        "local open = ui.state(false)
            local function toggle() ui.animate({ curve = 'linear', duration = 0.4 }, function() open.value = not open.value end) end
            return function()
                local cover = ui.Rectangle():fill('accent'):shared('cover')
                return if open.value
                    then ui.Column { cover:frame({ width = 320, height = 320 }), ui.Text('Sunrise'):font('title'):shared('name'), ui.Button('Close', toggle) }
                        :gap(20):padding(20):frame({ maxWidth = math.huge, maxHeight = math.huge, align = 'top' })
                    else ui.Row { ui.Spacer(), ui.Text('Sunrise'):shared('name'), cover:frame({ width = 60, height = 60 }), ui.Button('Open', toggle) }
                        :gap(12):padding(20):frame({ maxWidth = math.huge, maxHeight = math.huge, align = 'bottom' })
            end",
    );
    looks_like(&app, "shared-small", 0x67FD_DDAD_DCFD_5717);
    let button = find(&app, "Open").key.expect("key");
    app.activate(button).expect("activate");
    app.advance(200).expect("half");
    looks_like(&app, "shared-half", 0x3452_9B2B_3327_B046);
    app.advance(400).expect("open");
    looks_like(&app, "shared-large", 0x8D3C_EEA0_A49A_9B97);
    let button = find(&app, "Close").key.expect("key");
    app.activate(button).expect("activate");
    app.advance(600).expect("closed");
    looks_like(&app, "shared-small", 0x67FD_DDAD_DCFD_5717);
}

#[test]
fn scrolling_tells_how_it_moves_and_shapes_what_is_near_the_edge() {
    let mut app = screen(
        "local phases = {}
            return function()
                local cards = {}
                for index = 1, 12 do
                    cards[index] = ui.Text(`Card {index}`):frame({ width = 300, height = 120 }):background('surface')
                        :scrollTransition({ before = { scale = 0.6, opacity = 0.2 }, after = { x = 120 } })
                end
                return ui.Scroll('vertical', cards):onScrollPhase(function(now, before) print(before, now) end)
            end",
    );
    looks_like(&app, "scroll-edge-start", 0x5987_3956_DCE5_1468);
    app.touch(Touch::Down(at(180.0, 400.0))).expect("down");
    app.touch(Touch::Move(at(180.0, 380.0))).expect("move");
    app.advance(16).expect("frame");
    app.touch(Touch::Move(at(180.0, 330.0))).expect("move");
    app.advance(16).expect("frame");
    looks_like(&app, "scroll-edge", 0x8E6B_A6D9_8F88_1D07);
    assert_eq!(app.take_log(), "idle dragging\n");
    app.touch(Touch::Up(at(180.0, 330.0))).expect("up");
    app.advance(16).expect("frame");
    for _ in 0..100 {
        app.advance(50).expect("rest");
    }
    assert_eq!(app.take_log(), "dragging coasting\ncoasting idle\n");
}

#[test]
fn content_changes_in_its_own_way() {
    let mut app = screen(
        "local count = ui.state(7)
            local curve = { curve = 'linear', duration = 0.4 }
            return function()
                return ui.Column {
                    ui.Text(count.value):font('largeTitle'):contentTransition('number'):animate(curve, count.value),
                    ui.Text(`{count.value} left`):padding(12):background('surface'):contentTransition('fade'):animate(curve, count.value),
                    ui.Icon(if count.value % 2 == 1 then 'star' else 'check'):contentTransition('symbol'):animate(curve, count.value),
                    ui.Button('Next', function() count.value += 1 end),
                }:gap(20)
            end",
    );
    let button = find(&app, "Next").key.expect("key");
    app.activate(button).expect("activate");
    app.advance(200).expect("half");
    looks_like(&app, "content-half", 0x0F62_5663_C843_3869);
    app.advance(250).expect("done");
    looks_like(&app, "content-done", 0xBB34_1F93_8871_1F55);
    assert!(!app.is_moving());
}

#[test]
fn vietnamese_is_written_with_telex() {
    let mut app = screen(
        "local note, mail = ui.state(''), ui.state('')
            return function()
                local wide = { maxWidth = math.huge }
                return ui.Column {
                    ui.TextField('Note', note):capitals('never'):frame(wide):height(40),
                    ui.TextField('Mail', mail):keyboard('email'):frame(wide):height(40),
                }:frame({ maxWidth = math.huge, maxHeight = math.huge, align = 'top' })
                    :onChange(note.value, print)
            end",
    );
    let write = |app: &mut App, keys: &str| {
        for key in keys.chars() {
            app.type_key(&KeyPress::Text(key.into())).expect("key");
        }
    };
    tap(&mut app, at(180.0, 20.0));
    write(&mut app, "tieengs ");
    assert_eq!(find(&app, "Note").value, "tieengs ");
    tap(&mut app, at(90.0, 772.0));
    write(&mut app, "Vieejt");
    looks_like(&app, "keyboard-telex", 0x190F_9B7C_C54D_9C22);
    assert_eq!(find(&app, "Note").value, "tieengs Việt");
    app.type_key(&KeyPress::Delete).expect("delete");
    write(&mut app, "n");
    assert_eq!(find(&app, "Note").value, "tieengs Viện");
    tap(&mut app, at(180.0, 60.0));
    write(&mut app, "lees");
    assert_eq!(find(&app, "Mail").value, "lees");
}

#[test]
fn gestures_can_wait_come_first_or_go_along() {
    let mut app = screen(
        "local function said(word) return function() print(word) end end
            local function box(view) return view:frame({ width = 360, height = 100 }) end
            return function()
                return ui.Column {
                    box(ui.Text('Like')):onTap(said('once')):onTap(said('twice'), 2),
                    box(ui.Stack { box(ui.Button('Inside', said('inside'))) }):onTap(said('first')):touches('first'),
                    box(ui.Stack { box(ui.Button('Inside', said('inside'))) }):onTap(said('along')):touches('along'),
                    box(ui.Stack { box(ui.Button('Inside', said('inside'))) }):onDrag(function(drag, ended) if ended then print(drag.moved.x) end end),
                }:frame({ maxWidth = math.huge, maxHeight = math.huge, align = 'top' })
            end",
    );
    let quick = |app: &mut App, y: f32| {
        app.touch(Touch::Down(at(180.0, y))).expect("down");
        app.touch(Touch::Up(at(180.0, y))).expect("up");
    };
    quick(&mut app, 50.0);
    assert_eq!(app.take_log(), "");
    app.advance(400).expect("wait");
    assert_eq!(app.take_log(), "once\n");
    quick(&mut app, 50.0);
    app.advance(100).expect("short");
    quick(&mut app, 50.0);
    app.advance(1000).expect("wait");
    assert_eq!(app.take_log(), "twice\n");
    quick(&mut app, 150.0);
    assert_eq!(app.take_log(), "first\n");
    quick(&mut app, 250.0);
    assert_eq!(app.take_log(), "inside\nalong\n");
    quick(&mut app, 350.0);
    drag(&mut app, at(180.0, 350.0), at(230.0, 350.0));
    assert_eq!(app.take_log(), "inside\n50\n");
}

#[test]
fn screens_keep_clear_of_the_edges() {
    let mut app = screen(
        "local open, note = ui.state(false), ui.state('')
            return function()
                local rows = {}
                for index = 1, 20 do rows[index] = ui.Text(`Row {index}`):frame({ width = 300, height = 60 }):background('surface') end
                local wide = { maxWidth = math.huge }
                return ui.Scroll('vertical', rows)
                    :safeAreaInset('top', ui.Text('Inbox'):frame(wide):height(50):background({ material = 'regular' }))
                    :safeAreaInset('bottom', ui.TextField('Reply', note):frame(wide):height(44):padding({ leading = 16 }):background({ material = 'regular' }))
                    :sheet(open, function() return ui.Text('Sheet'):height(200) end)
            end",
    );
    app.set_insets(Insets {
        top: 40.0,
        bottom: 24.0,
        ..Insets::default()
    })
    .expect("insets");
    looks_like(&app, "edges-start", 0x3757_41FD_1E2F_46FE);
    drag(&mut app, at(180.0, 500.0), at(180.0, 420.0));
    app.advance(3000).expect("rest");
    looks_like(&app, "edges-scrolled", 0x15EC_BE7B_DF60_E978);
    tap(&mut app, at(180.0, 750.0));
    looks_like(&app, "edges-typing", 0x2101_EFC8_8291_2304);
}

#[test]
fn a_view_can_fill_the_edges_too() {
    let mut app = screen(
        "return function()
                return ui.Stack {
                    ui.Rectangle():fill('accent'):ignoreSafeArea(),
                    ui.Scroll('vertical', { ui.Text(`{ui.env.safeTop} {ui.env.safeBottom}`):frame({ maxWidth = math.huge }):height(900):background('surface') })
                        :contentMargins({ top = 30, leading = 40, trailing = 40 }),
                }:frame({ maxWidth = math.huge, maxHeight = math.huge })
            end",
    );
    app.set_insets(Insets {
        top: 40.0,
        bottom: 24.0,
        ..Insets::default()
    })
    .expect("insets");
    looks_like(&app, "edges-filled", 0xCADD_3153_180E_1100);
}

#[test]
fn lines_corners_and_letters_have_their_own_shapes() {
    let app = screen(
        "local zigzag = function(pen) pen:move(10, 50):line(60, 10):line(110, 50):line(160, 10) end
            local room = { width = 170, height = 60 }
            local function line(stroke) return ui.Path(room, zigzag):stroke('text', stroke):frame(room) end
            return function()
                return ui.Column {
                    line({ width = 12, cap = 'butt', join = 'miter' }),
                    line({ width = 12, cap = 'square', join = 'bevel' }),
                    line({ width = 4, dash = { 12, 8 }, cap = 'butt' }),
                    line({ width = 6, dash = { 0, 12 } }),
                    ui.Rectangle():corner(16):stroke('accent', { width = 2, dash = { 8, 6 }, phase = 4 }):frame({ width = 200, height = 60 }),
                    ui.Text('Top only'):padding(12):background('surface'):border('separator', 2):corner({ topLeading = 20, topTrailing = 20 }),
                    ui.Stack { ui.Rectangle():fill('accent') }:frame({ width = 120, height = 60 }):corner({ topLeading = 30, bottomTrailing = 30 }):clip(),
                    ui.Text { 'Upright, ', ui.Text('slanted'):italic(), ' and ', ui.Text('both'):italic():bold() },
                    ui.Grid(3, {
                        ui.Text('wide'):frame({ maxWidth = math.huge }):background('surface'):gridSpan(2),
                        ui.Text('one'), ui.Text('two'), ui.Text('three'),
                        ui.Text('all'):frame({ maxWidth = math.huge }):background('surface'):gridSpan(3),
                    }):gap(8):frame({ width = 300 }),
                }:gap(16)
            end",
    );
    looks_like(&app, "shapes-lines", 0xD686_68DF_242E_9F92);
}

#[test]
fn views_know_when_they_are_seen() {
    let mut app = screen(
        "return function()
                local rows = {}
                for index = 1, 12 do
                    rows[index] = ui.Text(`Row {index}`):frame({ width = 300, height = 100 })
                        :onVisible(function(seen) if index == 1 or index == 9 then print(index, seen) end end)
                end
                return ui.Scroll('vertical', rows)
            end",
    );
    assert_eq!(app.take_log(), "1 true\n");
    app.touch(Touch::Down(at(180.0, 400.0))).expect("down");
    app.touch(Touch::Move(at(180.0, 360.0))).expect("move");
    assert_eq!(app.take_log(), "");
    app.touch(Touch::Move(at(180.0, 340.0))).expect("move");
    assert_eq!(app.take_log(), "9 true\n1 false\n");
}

#[test]
fn touches_can_reach_past_a_small_view_or_stay_in_a_circle() {
    let mut app = screen(
        "return function()
                return ui.Column {
                    ui.Icon('star'):frame({ width = 20, height = 20 }):onTap(function() print('small') end):hitShape('rectangle', 20),
                    ui.Circle():fill('accent'):frame({ width = 200, height = 200 }):onTap(function() print('round') end):hitShape('circle'),
                }:gap(100):padding({ top = 100 }):frame({ maxWidth = math.huge, maxHeight = math.huge, align = 'top' })
            end",
    );
    tap(&mut app, at(195.0, 135.0));
    assert_eq!(app.take_log(), "small\n");
    tap(&mut app, at(85.0, 225.0));
    assert_eq!(app.take_log(), "");
    tap(&mut app, at(180.0, 225.0));
    assert_eq!(app.take_log(), "round\n");
}

#[test]
fn settings_reach_the_app_and_change_how_it_looks() {
    let mut app = screen(
        "return function()
                local env = ui.env
                print(env.boldText, env.screenReader, env.lowPower, env.widthClass, env.orientation)
                return ui.Stack {
                    ui.Column { ui.Rectangle():fill('danger'), ui.Rectangle():fill('accent') },
                    ui.Column {
                        ui.Text('Plain words'),
                        ui.Text('Quiet words'):color('secondary'),
                        ui.Divider(),
                        ui.Text('Faint words'):color('tertiary'),
                    }:gap(12):padding(20):background({ material = 'regular' }):frame({ width = 240 }),
                }
            end",
    );
    assert_eq!(app.take_log(), "false false false compact portrait\n");
    app.set_setting(Setting::ScreenReader, true)
        .expect("reader");
    assert_eq!(app.take_log(), "false true false compact portrait\n");
    for setting in [
        Setting::BoldText,
        Setting::ReduceTransparency,
        Setting::MoreContrast,
    ] {
        app.set_setting(setting, true).expect("setting");
    }
    app.set_setting(Setting::ScreenReader, false)
        .expect("reader");
    assert!(
        app.take_log()
            .ends_with("true false false compact portrait\n")
    );
    looks_like(&app, "settings-clear", 0xFBE0_08FC_D3FD_3EE2);
}

#[test]
fn less_motion_fades_in_place() {
    let source = "local open = ui.state(false)
            return function()
                return ui.Column {
                    ui.Button('Open', function() ui.animate('linear', function() open.value = not open.value end) end),
                    ui.Rectangle():fill('accent'):frame({ width = 80, height = 80 }):offset(if open.value then 100 else 0, 0),
                    if open.value then ui.Rectangle():fill('danger'):frame({ width = 80, height = 80 }):transition('slide') else false,
                }:frame({ maxWidth = math.huge, maxHeight = math.huge, align = 'top' })
            end";
    let halfway = |calm: bool| {
        let mut app = screen(source);
        app.set_setting(Setting::ReduceMotion, calm)
            .expect("setting");
        app.touch(Touch::Down(at(180.0, 10.0))).expect("down");
        app.touch(Touch::Up(at(180.0, 10.0))).expect("up");
        app.advance(1).expect("start");
        app.advance(100).expect("halfway");
        app
    };
    looks_like(&halfway(false), "motion-usual", 0x0382_07DF_4673_25BF);
    looks_like(&halfway(true), "motion-calm", 0x6755_BBA2_F03D_899C);
}

#[test]
fn words_and_numbers_follow_the_language() {
    let mut app = screen(
        "return function()
                local day = ui.date({ year = 2026, month = 9, day = 2, hour = 14, minute = 5 })
                return ui.Column {
                    ui.Text(ui.formatDate(day, 'dddd, d MMMM yyyy')),
                    ui.Text(ui.formatDate(day, 'ddd d MMM h:mm a')),
                    ui.Text(ui.formatNumber(1234567.5, { places = 1, after = ' đ' })),
                }
            end",
    );
    assert!(labels(&app).contains("Wednesday, 2 September 2026\n"));
    app.set_language(Language::Vietnamese).expect("language");
    let lines = labels(&app);
    for line in [
        "Thứ Tư, 2 tháng 9 2026",
        "T4 2 thg 9 2:05 CH",
        "1.234.567,5 đ",
    ] {
        assert!(lines.contains(line), "{lines}");
    }
}

#[test]
fn a_date_picker_names_its_weekdays_in_the_language() {
    let mut app = screen(
        "local day = ui.state(ui.date({ year = 2026, month = 9, day = 2 }))
            local named = ui.DatePickerStyle(function(parts) return ui.Text(table.concat(parts.weekdays, ' ')) end)
            return function()
                return ui.Column { ui.DatePicker(day), ui.DatePicker(day):style(named) }
            end",
    );
    assert!(labels(&app).contains("M T W T F S S\n"));
    app.set_language(Language::Vietnamese).expect("language");
    assert!(labels(&app).contains("T2 T3 T4 T5 T6 T7 CN\n"));
    looks_like(&app, "weekdays", 0x606C_5C69_3A8D_0873);
}

fn labels(app: &App) -> String {
    let labels = app.spoken().into_iter().map(|item| item.label + "\n");
    labels.collect()
}

#[test]
fn random_numbers_follow_the_seed_of_the_system() {
    let drawn = |seed: u32| {
        let main = app(
            "return function() return function() return ui.Text(math.random(1, 1000000000)) end end",
        );
        let bundle = Bundle {
            main,
            seed,
            ..Bundle::default()
        };
        let app = open(&bundle, Screen::new(SIZE, 1.0, Theme::Light)).expect("open");
        labels(&app)
    };
    assert_eq!(drawn(7), drawn(7));
    assert_ne!(drawn(7), drawn(u32::MAX));
}

#[test]
fn more_controls_look_plain() {
    let app = screen(
        "local color = ui.state({ hex = '#3366CC' } :: ui.Color)
            local wanted = ui.state(true)
            return function()
                return ui.Column {
                    ui.ColorPicker('Paint', color),
                    ui.Row {
                        ui.Button('Small', print):controlSize('small'),
                        ui.Button('Usual', print),
                        ui.Button('Large', print):controlSize('large'),
                        ui.Text('Heavy'):weight('heavy'),
                    }:gap(16),
                    ui.Toggle('Hidden words', wanted):labels(false),
                    ui.Canvas(function(brush, size)
                        brush:fill(function(pen) pen:move(0, size.height):line(size.width / 2, 0):line(size.width, size.height):close() end, 'surface')
                        brush:stroke(function(pen) pen:arc(size.width / 2, size.height * 0.7, 24, 0, 300) end, 'accent', { width = 4 })
                        brush:place(ui.Text('Peak'), size.width / 2, size.height * 0.7)
                    end):frame({ width = 200, height = 120 }),
                    ui.Stack { ui.Icon('star'):position(0, 0), ui.Icon('heart'):position(100, 60) }:frame({ width = 100, height = 60 }):border('separator'),
                    ui.Split('horizontal', { ui.Text('Left'), ui.Text('Right') }):frame({ height = 80 }):border('separator'),
                }:gap(24):padding(24)
            end",
    );
    looks_like(&app, "more-controls", 0x5F7D_4459_C22E_F629);
}

#[test]
fn a_color_picker_mixes_a_color() {
    let mut app = screen(
        "local color = ui.state({ hex = '#FF0000' } :: any)
            return function()
                return ui.ColorPicker('Paint', color):onChange(color.value, function(new) print(new.hex) end)
            end",
    );
    app.activate(find(&app, "Paint").key.expect("key"))
        .expect("open");
    app.advance(1000).expect("settle");
    app.adjust(find(&app, "Strength").key.expect("key"), false)
        .expect("adjust");
    assert_eq!(app.take_log(), "#FF1919\n");
    app.adjust(find(&app, "Color").key.expect("key"), true)
        .expect("adjust");
    assert_eq!(app.take_log(), "#FFA319\n");
}

#[test]
fn changes_can_be_undone_and_done_again() {
    let mut app = screen(
        "local items = ui.list({ 'one' })
            local function remove(index, item)
                items:remove(index)
                ui.undo.add('Remove', function()
                    items:insert(index, item)
                    ui.undo.add('Remove', function() remove(index, item) end)
                end)
            end
            return function()
                return ui.Column {
                    ui.Text(`{#items.items} items, {ui.undo.next() or 'nothing'} or {ui.undo.nextRedo() or 'nothing'}`),
                    ui.Button('Remove', function() remove(1, 'one') end),
                    ui.Button('Undo', ui.undo.undo),
                    ui.Button('Redo', ui.undo.redo),
                }
            end",
    );
    let mut press = |label: &str| {
        app.activate(find(&app, label).key.expect("key"))
            .expect(label);
        labels(&app).lines().next().unwrap_or_default().to_owned()
    };
    assert_eq!(press("Remove"), "0 items, Remove or nothing");
    assert_eq!(press("Undo"), "1 items, nothing or Remove");
    assert_eq!(press("Redo"), "0 items, Remove or nothing");
    assert_eq!(press("Undo"), "1 items, nothing or Remove");
}

#[test]
fn queries_filter_and_sort_a_list() {
    let mut app = screen(
        "local notes = ui.list({ { name = 'b', age = 2 }, { name = 'a', age = 2 }, { name = 'c', age = 1 }, { name = 'd', age = 9 } })
            local young = ui.query(notes, { where = function(note) return note.age < 5 end, sort = '-age' })
            local first = ui.query(notes, { sort = 'name', most = 1 })
            return function()
                local names = {}
                for index, note in young.value do names[index] = note.name end
                return ui.Button(`{table.concat(names)} {first.value[1].name}`, function() notes:add({ name = 'A', age = 3 }) end)
            end",
    );
    assert_eq!(labels(&app), "bac a\n");
    app.activate(find(&app, "bac a").key.expect("key"))
        .expect("add");
    assert_eq!(labels(&app), "Abac A\n");
}

#[test]
fn lists_can_be_edited_and_links_caught() {
    let mut app = screen(
        "local editing, items = ui.state(false), ui.list({ 'first', 'two' })
            return function()
                return ui.Column {
                    ui.EditButton(editing),
                    ui.Link('Help', 'app:help'):onOpenLink(function(address) print(address) end),
                    ui.List(items.items, tostring, function(item)
                        return ui.Text(item):swipeActions({ trailing = { { label = 'Delete', role = 'danger', run = function()
                            items:remove(table.find(items.items, item) :: number)
                        end } } })
                    end):editing(editing),
                }
            end",
    );
    app.activate(find(&app, "Help").key.expect("key"))
        .expect("link");
    assert_eq!(app.take_log(), "app:help\n");
    assert_eq!(app.take_requests(), []);
    app.activate(find(&app, "Edit").key.expect("key"))
        .expect("edit");
    app.activate(find(&app, "Remove").key.expect("key"))
        .expect("remove");
    let left = labels(&app);
    assert!(!left.contains("first") && left.contains("two"), "{left}");
}

#[test]
fn a_split_screen_shows_one_side_on_a_narrow_phone() {
    let mut app = screen(
        "local shown = ui.state(false :: any)
            return function()
                return ui.SplitNavigation(shown,
                    function() return ui.Button('Open', function() shown.value = 'Mail' end) end,
                    function() return ui.Screen(shown.value or 'Nothing', { ui.Text('Detail') }) end)
            end",
    );
    assert_eq!(labels(&app), "Open\n");
    app.activate(find(&app, "Open").key.expect("key"))
        .expect("open");
    assert!(labels(&app).contains("Mail"));
    app.activate(find(&app, "Back").key.expect("key"))
        .expect("back");
    assert_eq!(labels(&app), "Open\n");
    app.resize(Size {
        width: 800.0,
        height: 600.0,
    })
    .expect("turn");
    let wide = labels(&app);
    assert!(wide.contains("Open") && wide.contains("Nothing"), "{wide}");
}

#[test]
fn dates_can_count() {
    let mut app = screen(
        "local start = ui.now()
            return function()
                return ui.Column {
                    ui.DateText(ui.add(start, { seconds = 90 }), 'timer'),
                    ui.DateText(ui.add(start, { hours = -3 }), 'relative'),
                    ui.DateText(ui.add(start, { days = 2 }), 'relative'),
                }
            end",
    );
    assert_eq!(labels(&app), "1:30\n3 hours ago\nin 2 days\n");
    app.advance(31_000).expect("wait");
    assert_eq!(labels(&app), "0:59\n3 hours ago\nin 1 day\n");
    app.set_language(Language::Vietnamese).expect("language");
    assert_eq!(labels(&app), "0:59\n3 giờ trước\n1 ngày nữa\n");
}

#[test]
fn an_app_waits_for_what_the_person_picks() {
    let mut app = screen(
        "return function()
                return ui.Column {
                    ui.Button('File', function()
                        local file = ui.phone.pickFile({ 'txt' })
                        print(if file then `{file.name}: {#file.data}` else 'no file')
                    end),
                    ui.Button('Save', function() print(ui.phone.saveFile('a.txt', 'a\\0b')) end),
                    ui.Button('Paste', function() print(ui.phone.clipboard()) end),
                }
            end",
    );
    let mut ask = |label: &str, answers: &[&[u8]]| {
        app.activate(find(&app, label).key.expect("key"))
            .expect(label);
        let request = app.take_requests().pop().expect("a request");
        assert_eq!(app.take_log(), "");
        app.advance(3_600_000).expect("wait");
        app.answer(request.number, answers).expect("answer");
        app.answer(request.number, answers)
            .expect("a second answer");
        (request.kind, request.text, request.data, app.take_log())
    };
    let (kind, text, _, log) = ask("File", &[b"notes.txt", b"\0\xFF"]);
    assert_eq!((kind.as_str(), text.as_str()), ("pickFile", "txt"));
    assert_eq!(log, "notes.txt: 2\n");
    assert_eq!(ask("File", &[]).3, "no file\n");
    let (_, text, data, log) = ask("Save", &[b""]);
    assert_eq!((text.as_str(), data.as_slice()), ("a.txt", &b"a\0b"[..]));
    assert_eq!(log, "true\n");
    assert_eq!(ask("Paste", &[b"words"]).3, "words\n");
}

#[test]
fn a_picture_from_far_away_arrives_and_is_forgotten() {
    let mut app = screen(
        "local address = ui.state('https://example.com/a.png')
            return function()
                if address.value == '' then return ui.Button('Gone', print) end
                return ui.Column {
                    ui.RemotePicture(address.value, { failed = ui.Text('failed'), placeholder = ui.Text('loading') }),
                    ui.Button('Next', function() address.value = if address.value == 'b' then '' else 'b' end),
                }
            end",
    );
    assert!(labels(&app).contains("loading"), "{}", labels(&app));
    let request = app.take_requests().pop().expect("a request");
    assert_eq!(request.kind, "getPicture");
    assert_eq!(request.text, "https://example.com/a.png");
    let before = fingerprint(&app);
    app.answer_with_pictures(
        request.number,
        &[png::encode_pixels(2, &[[200, 30, 30]; 4])],
    )
    .expect("answer");
    assert_ne!(fingerprint(&app), before);
    assert!(!labels(&app).contains("loading"), "{}", labels(&app));
    app.activate(find(&app, "Next").key.expect("key"))
        .expect("next");
    let request = app.take_requests().pop().expect("a request");
    app.answer_with_pictures(request.number, &[b"not a picture".to_vec()])
        .expect("answer");
    assert!(labels(&app).contains("failed"), "{}", labels(&app));
    app.activate(find(&app, "Next").key.expect("key"))
        .expect("next");
    assert!(labels(&app).contains("Gone"));
}

#[test]
fn large_pictures_are_refused_when_their_room_is_full() {
    let mut app = screen(
        "local held: { string } = {}
            return function()
                return ui.Column {
                    ui.Button('Pick', function()
                        local found = ui.phone.pickPhotos(10)
                        print(#found)
                        table.move(found, 1, #found, #held + 1, held)
                    end),
                    ui.Button('Forget', function()
                        for _, name in held do ui.phone.forgetPicture(name) end
                        table.clear(held)
                    end),
                }
            end",
    );
    let photo = png::encode_pixels(1600, &vec![[200, 30, 30]; 1600 * 1200]);
    let photos = vec![photo; 10];
    let mut pick = |label: &str| {
        press(&mut app, label);
        if let Some(request) = app.take_requests().pop() {
            app.answer_with_pictures(request.number, &photos)
                .expect("answer");
        }
        app.take_log()
    };
    assert_eq!(pick("Pick"), "4\n");
    assert_eq!(pick("Pick"), "0\n");
    assert_eq!(pick("Forget"), "");
    assert_eq!(pick("Pick"), "4\n");
}

fn press(app: &mut App, label: &str) {
    app.activate(find(app, label).key.expect("key"))
        .expect(label);
    app.advance(5000).expect("settle");
}

#[test]
fn a_section_folds_and_a_menu_can_stay_open() {
    let mut app = screen(
        "local open = ui.state(true)
            return function()
                return ui.Column {
                    ui.Section({ title = 'More', open = open, divided = true, prominent = true, margins = 8 }, { ui.Text('first'), ui.Text('second') }),
                    ui.Menu('Options', {
                        { label = 'Bold', keepOpen = true, run = function() print('bold') end },
                        { label = 'Done', run = function() print('done') end },
                    }, { indicator = true }),
                }
            end",
    );
    assert!(labels(&app).contains("first\nsecond"), "{}", labels(&app));
    press(&mut app, "More");
    assert!(!labels(&app).contains("first"), "{}", labels(&app));
    press(&mut app, "Options");
    press(&mut app, "Bold");
    press(&mut app, "Bold");
    press(&mut app, "Done");
    assert_eq!(app.take_log(), "bold\nbold\ndone\n");
    assert!(!labels(&app).contains("Bold"));
}

#[test]
fn a_table_is_sorted_by_the_column_that_was_tapped() {
    let mut app = screen(
        "local order = ui.state(nil)
            local items = { { name = 'b', size = 1 }, { name = 'a', size = 3 }, { name = 'c', size = 2 } }
            return function()
                return ui.Table({
                    { title = 'Name', value = function(item) return item.name end },
                    { title = 'Size', width = 80, align = 'trailing', value = function(item) return item.size end },
                }, items, function(item) return item.name end, { order = order })
            end",
    );
    assert_eq!(labels(&app), "Name\nSize\nb\n1\na\n3\nc\n2\n");
    press(&mut app, "Size");
    assert_eq!(labels(&app), "Name\nSize\nb\n1\nc\n2\na\n3\n");
    press(&mut app, "Size");
    assert_eq!(labels(&app), "Name\nSize\na\n3\nc\n2\nb\n1\n");
    press(&mut app, "Name");
    assert_eq!(labels(&app), "Name\nSize\na\n3\nb\n1\nc\n2\n");
}

#[test]
fn tabs_hide_and_keep_search_last_above_an_accessory() {
    let app = screen(
        "local function tab(value, role, hidden)
                return { value = value, label = value, icon = 'search', role = role, hidden = hidden, view = function() return ui.Text('page ' .. value) end }
            end
            local chosen = ui.state('a')
            return function()
                return ui.Tabs(chosen, { tab('find', 'search'), tab('a'), tab('gone', nil, true), tab('b') }, ui.Text('now playing'))
            end",
    );
    assert_eq!(labels(&app), "page a\nnow playing\na\nb\nfind\n");
}

#[test]
fn several_days_are_picked_and_a_cover_knows_it_is_shown() {
    let mut app = screen(
        "local days, shown = ui.state({ ui.date({ year = 2026, month = 5, day = 4 }) }), ui.state(false)
            local Inside = ui.component(function()
                return function() return ui.Text(if ui.isPresented() then 'over' else 'plain') end
            end)
            return function()
                local all = {}
                for _, date in days.value do table.insert(all, date.day) end
                table.sort(all)
                return ui.Column {
                    ui.DatesPicker(days),
                    ui.Text('picked ' .. table.concat(all, ' ')),
                    Inside {},
                    ui.Button('Open', function() shown.value = true end),
                }:cover(shown, function() return Inside {} end)
            end",
    );
    press(&mut app, "20");
    press(&mut app, "7");
    press(&mut app, "4");
    assert!(
        labels(&app).contains("picked 7 20\nplain"),
        "{}",
        labels(&app)
    );
    press(&mut app, "Open");
    assert!(labels(&app).contains("over"), "{}", labels(&app));
}

#[test]
fn a_list_tells_which_rows_are_in_sight() {
    let mut app = screen(
        "local items = {}
            for index = 1, 100 do items[index] = index end
            return function()
                return ui.List(items, function(item) return item end, function(item)
                    return ui.Text(item):height(100)
                end):onVisibleItems(function(names) print(names[1], names[#names]) end)
            end",
    );
    app.advance(100).expect("settle");
    let first = app.take_log();
    assert!(first.ends_with("1 6\n"), "{first}");
    flick(&mut app, at(180.0, 600.0), at(180.0, 200.0));
    let second = app.take_log();
    let mut ends = second.lines().last().expect("a line").split(' ');
    let mut row = || ends.next().and_then(|row| row.parse::<u32>().ok());
    let (first, last) = (row().expect("first"), row().expect("last"));
    assert!(first > 3 && (5..=6).contains(&(last - first)), "{second}");
}

#[test]
fn icons_and_buttons_take_the_shape_their_screen_gives_them() {
    let app = screen(
        "return function()
                return ui.Column {
                    ui.Icon('add'),
                    ui.Column { ui.Icon('add'), ui.Icon('check') }:iconStyle({ size = 'large', variant = 'circle' }),
                    ui.Icon('message'):iconStyle({ variant = 'slash' }),
                    ui.Button('Round', print):borderShape('capsule'),
                    ui.Button('Small corner', print):borderShape(6),
                    ui.Grid(2, { ui.Text('wide words here'), ui.Text('x'):gridAlign('trailing') }),
                    ui.Row { ui.Text('E = mc'), ui.Text('2'):font('caption'):baseline(6) },
                }:gap(16)
            end",
    );
    looks_like(&app, "icon-shapes", 0x3FB3_0D26_56BE_A578);
}

#[test]
fn charts_draw_their_marks_and_tell_their_values() {
    let mut app = screen(
        "local function day(number) return ui.date({ year = 2026, month = 3, day = number }) end
            local picked, slice = ui.state(nil), ui.state(nil)
            return function()
                local sales, line, cloud = {}, {}, {}
                for index, name in { 'Mon', 'Tue', 'Wed', 'Thu' } do
                    table.insert(sales, { x = name, y = index * 3, series = 'Tea' })
                    table.insert(sales, { x = name, y = 10 - index * 2, series = 'Coffee' })
                end
                for index = 1, 12 do
                    table.insert(line, { x = day(index), y = 50 + 30 * math.sin(index) })
                    table.insert(cloud, { x = day(index), y = 20 + index % 4 * 5 })
                end
                return ui.Column {
                    ui.Chart({ { draw = 'bars', points = sales }, { draw = 'rule', y = 12, name = 'goal', dash = { 4, 4 } } }, { title = 'Sales', selection = picked }),
                    ui.Chart({
                        { draw = 'area', points = line, bend = 'smooth', color = 'accent' },
                        { draw = 'line', points = line, bend = 'smooth', color = 'accent' },
                        { draw = 'points', points = cloud, color = 'danger' },
                    }, { title = 'Heat', y = { label = 'degrees' } }),
                    ui.Chart({ { draw = 'sectors', hole = 0.5, points = { { x = 'Rent', y = 5 }, { x = 'Food', y = 3 }, { x = 'Fun', y = 2 } } } }, { title = 'Money', selection = slice }),
                    ui.Text(tostring(picked.value) .. ' ' .. tostring(slice.value)),
                }:gap(16):padding(16)
            end",
    );
    app.advance(100).expect("settle");
    looks_like(&app, "charts", 0x1504_BE31_A742_72C6);
    let sales = find(&app, "Sales");
    assert!(
        sales
            .value
            .starts_with("Mon: Tea 3, Mon: Coffee 8, Tue: Tea 6")
    );
    tap(&mut app, at(170.0, 100.0));
    assert_eq!(find(&app, "Sales").value, "Tue: Tea 6, Tue: Coffee 6");
    let key = find(&app, "Sales").key.expect("key");
    app.adjust(key, true).expect("adjust");
    assert_eq!(find(&app, "Sales").value, "Wed: Tea 9, Wed: Coffee 4");
    tap(&mut app, at(230.0, 590.0));
    assert!(labels(&app).contains("Wed Rent"), "{}", labels(&app));
    looks_like(&app, "charts-picked", 0x4DEC_AC07_06BA_DCB9);
}

#[test]
fn a_wrong_chart_is_refused() {
    for (chart, message) in [
        ("{ { draw = 'pie' } }", "a chart draws"),
        ("{ { draw = 'rule' } }", "needs an x or a y"),
        ("{ { draw = 'line' } }", "needs a list of points"),
        (
            "{ { draw = 'line', points = { { x = 'a', y = 0 / 0 } } } }",
            "all numbers",
        ),
        (
            "{ { draw = 'line', points = { { x = 'a' } } } }",
            "needs a number as its y",
        ),
    ] {
        let error = problem(&format!(
            "return function() return function() return ui.Chart({chart}) end end"
        ));
        assert!(error.contains(message), "{chart}: {error}");
    }
}

const BOXES: &str = "local over, opened = ui.state(false), ui.state(false)
    local function box(name) return ui.Text(name):width(100):height(100):border('text') end
    return function()
        return ui.Column {
            box('card'):draggable('card', {
                preview = function() return box('flying'):background('accent') end,
                onEnd = function(dropped) print('end', dropped) end,
            }),
            box('fruit'):dropTarget({ accepts = function(item) return item == 'apple' end, onDrop = function() print('wrong') end }),
            box(if over.value then 'let go' else 'cards'):dropTarget({
                over = over,
                opens = function() opened.value = true end,
                onDrop = function(items, at) print(items[1], at.x, at.y) end,
            }),
            ui.Text(if opened.value then 'opened' else 'shut'),
        }:align('leading')
    end";

#[test]
fn a_card_is_carried_to_where_it_fits() {
    let mut app = screen(BOXES);
    let area = |app: &App, label: &str| find(app, label).area.origin;
    let card = area(&app, "card");
    let (from, wrong, right) = (
        at(card.x + 50.0, card.y + 50.0),
        at(card.x + 50.0, card.y + 150.0),
        at(card.x + 50.0, card.y + 260.0),
    );
    let carry = |app: &mut App, to: Point, last: Touch| {
        app.touch(Touch::Down(from)).expect("down");
        app.advance(600).expect("hold");
        app.touch(Touch::Move(wrong)).expect("move");
        app.touch(Touch::Move(to)).expect("move");
        app.advance(800).expect("wait");
        if to == right {
            looks_like(app, "carried", 0x286A_3A60_73DC_D754);
        } else {
            looks_like(app, "carried-wrong", 0xE43A_F81C_F224_E9B4);
        }
        app.touch(last).expect("let go");
        app.advance(1000).expect("settle");
        app.take_log()
    };
    assert_eq!(carry(&mut app, wrong, Touch::Up(wrong)), "end false\n");
    assert!(labels(&app).contains("shut"));
    assert_eq!(
        carry(&mut app, right, Touch::Up(right)),
        "card 50 60\nend true\n"
    );
    assert!(labels(&app).contains("cards\nopened"), "{}", labels(&app));
    assert_eq!(carry(&mut app, right, Touch::Cancel), "end false\n");
}

#[test]
fn a_screen_reader_picks_up_and_drops() {
    let mut app = screen(BOXES);
    app.set_setting(Setting::ScreenReader, true)
        .expect("setting");
    assert_eq!(find(&app, "cards").hint, "");
    press(&mut app, "card");
    assert_eq!(find(&app, "cards").hint, "Double tap to drop here");
    assert_eq!(find(&app, "fruit").hint, "");
    press(&mut app, "cards");
    assert_eq!(app.take_log(), "card 0 0\nend true\n");
    assert_eq!(find(&app, "cards").hint, "");
}

#[test]
fn rich_text_has_marks_and_links() {
    let mut app = screen(
        "return function()
                return ui.Column {
                    ui.RichText('This is **bold, *both* and** _slanted_, ~~gone~~ and `code()`. 2 * 3 * 4, snake_case_name.'),
                    ui.RichText('See [our page](https://example.com/a) or www.example.org/x, write to an.b@example.com, call 090 123 4567. In 2026.'),
                    ui.RichText('**as it is** www.example.org', { marks = false, links = false }),
                }:gap(16):padding(16):align('leading')
            end",
    );
    looks_like(&app, "rich-text", 0x6DEE_818E_AB65_6DEC);
    for (label, address) in [
        ("our page", "https://example.com/a"),
        ("www.example.org/x", "https://www.example.org/x"),
        ("an.b@example.com", "mailto:an.b@example.com"),
        ("090 123 4567", "tel:0901234567"),
    ] {
        press(&mut app, label);
        let asked = app.take_requests().pop().expect("a request");
        assert_eq!(
            (asked.kind.as_str(), asked.text.as_str()),
            ("open", address)
        );
    }
    let links = app
        .spoken()
        .into_iter()
        .filter(|item| item.role == Role::Link);
    assert_eq!(links.count(), 4);
}

#[test]
fn words_are_found_one_after_another() {
    let mut app = screen(
        "local finder = ui.finder()
            finder.shown.value = true
            return function()
                return ui.Column {
                    ui.RichText('The **th**ird thing'):frame({ maxWidth = math.huge }),
                    ui.RichText('Other', { show = function() print('show other') end }),
                    ui.Button('Ask', function() print(finder.count(), finder.current.value) end),
                }:gap(16):grow():findBar(finder)
            end",
    );
    app.advance(1000).expect("settle");
    app.type_key(&KeyPress::Text("th".into())).expect("type");
    app.advance(1000).expect("settle");
    assert!(labels(&app).contains("1/4"), "{}", labels(&app));
    looks_like(&app, "found", 0xB76C_4211_CE3D_6865);
    press(&mut app, "Previous");
    press(&mut app, "Ask");
    assert_eq!(app.take_log(), "show other\n4 4\n");
    press(&mut app, "Next");
    assert!(labels(&app).contains("1/4"));
    press(&mut app, "Done");
    press(&mut app, "Ask");
    assert_eq!(app.take_log(), "0 1\n");
}

#[test]
fn sizes_follow_the_container_and_guides_move_views() {
    let app = screen(
        "local function bar(name) return ui.Text(name):frame({ maxWidth = math.huge, maxHeight = math.huge }):background('surface') end
            return function()
                return ui.Column {
                    bar('half'):relativeFrame('horizontal', 0.5):height(40),
                    ui.Column { bar('third'):relativeFrame('both', function(length) return length / 4 end) }:container():width(200):height(200),
                    ui.Text('moved'):width(60):height(20):alignGuide('leading', function(size) return size.width / 2 end),
                }:align('leading')
            end",
    );
    let area = |label: &str| find(&app, label).area;
    assert_eq!(area("half").size.width, 180.0);
    assert_eq!(
        area("third").size,
        Size {
            width: 50.0,
            height: 50.0
        }
    );
    assert_eq!(area("moved").origin.x, area("half").origin.x - 30.0);
}

#[test]
fn keys_reach_shortcuts_when_nobody_is_typing() {
    let mut app = screen(
        "local note, open = ui.state(''), ui.state(true)
            return function()
                return ui.Column {
                    ui.TextField('Note', note),
                    if open.value then ui.Text('inner'):shortcut('Shift + Ctrl + S', function(keys) print('save', keys) end) else false,
                    ui.Button('Close', function() open.value = false end),
                }:onKey(function(key) print('key', key) return key == 'a' end)
            end",
    );
    app.press("ctrl+shift+s").expect("press");
    app.type_key(&KeyPress::Text("a".into())).expect("key");
    app.type_key(&KeyPress::Return).expect("key");
    assert_eq!(app.take_log(), "save ctrl+shift+s\nkey a\nkey return\n");
    press(&mut app, "Close");
    app.press("ctrl+shift+s").expect("press");
    assert_eq!(app.take_log(), "key ctrl+shift+s\n");
    press(&mut app, "Note");
    app.type_key(&KeyPress::Text("a".into())).expect("key");
    assert_eq!(app.take_log(), "");
    assert_eq!(find(&app, "Note").value, "a");
}

#[test]
fn an_icon_bounces_once_and_pulses_for_ever() {
    let mut app = screen(
        "local count = ui.state(0)
            return function()
                return ui.Column {
                    ui.Icon('add'):iconEffect('bounce', count.value),
                    ui.Button('More', function() count.value += 1 end),
                }
            end",
    );
    app.advance(2000).expect("settle");
    let still = fingerprint(&app);
    app.activate(find(&app, "More").key.expect("key"))
        .expect("more");
    app.advance(60).expect("move");
    assert_ne!(fingerprint(&app), still);
    app.advance(5000).expect("settle");
    assert_eq!(fingerprint(&app), still);
    let mut app = screen("return function() return ui.Icon('add'):iconEffect('pulse') end");
    app.advance(60_000).expect("wait");
    let before = fingerprint(&app);
    app.advance(300).expect("move");
    assert_ne!(fingerprint(&app), before);
}

#[test]
fn a_preview_shows_one_view_without_the_app() {
    let previews = "local ui = require('@choscormobile/ui')
        return {
            card = function() return ui.Text('only the card') end,
            ['dark card'] = function() return ui.Text('night'):theme('dark') end,
        }";
    let bundle = Bundle {
        main: "error('the app ran')".into(),
        modules: vec![("previews".into(), previews.into())],
        ..Bundle::default()
    };
    let shown = |name: &str| {
        let mut bundle = bundle.clone();
        bundle.show_preview(name).expect(name);
        open(&bundle, Screen::new(SIZE, 2.0, Theme::Light))
    };
    assert_eq!(labels(&shown("dark card").expect("a preview")), "night\n");
    let error = shown("cart").err().expect("no preview").to_string();
    assert!(error.contains("there are: card, dark card"), "{error}");
    assert!(bundle.clone().show_preview("\"] or error(\"").is_err());
    assert!(Bundle::default().show_preview("card").is_err());
}

fn settles_when_it_opens(open: &str) {
    let mut app = screen(&format!(
        "local isOpen, isReady = ui.state(false), ui.state(false)
            return function()
                return ui.Column({{
                    ui.Button('Open', function() {open} end),
                    if isReady.value
                        then ui.Rectangle():fill({{ hex = '#FF0000' }}):width(100):height(100)
                        elseif isOpen.value
                        then ui.Column({{ ui.Progress(), ui.Text('Wait'):onAppear(function() isReady.value = true end) }})
                        else false,
                }}):frame({{ maxWidth = math.huge, maxHeight = math.huge, align = 'top' }})
            end"
    ));
    let button = find(&app, "Open").area.origin;
    tap(&mut app, at(button.x + 5.0, button.y + 5.0));
    assert!(!app.is_moving(), "{open} never ends");
    let red = app.canvas().pixels().iter();
    let red = red.filter(|pixel| **pixel == 0xFFFF_0000).count();
    assert!(red > 199 * 199, "{open} leaves the view half shown");
}

#[test]
fn what_replaces_a_progress_sign_settles() {
    settles_when_it_opens("isOpen.value = true");
}

#[test]
fn a_view_that_comes_with_an_endless_animation_comes_once() {
    settles_when_it_opens(
        "ui.animate({ curve = 'linear', duration = 1, repeats = math.huge, reverses = true }, function() isReady.value = true end)",
    );
}

#[test]
fn a_held_button_repeats_and_a_tapped_one_does_not() {
    let mut app = screen(
        "local count = ui.state(0)
            return function()
                return ui.Button(count.value, function() count.value += 1 end):repeats():padding(40)
            end",
    );
    let middle = |app: &App, label: &str| {
        let area = find(app, label).area;
        at(area.origin.x + 5.0, area.origin.y + 5.0)
    };
    let point = middle(&app, "0");
    tap(&mut app, point);
    assert_eq!(labels(&app), "1\n");
    app.touch(Touch::Down(point)).expect("down");
    app.advance(750).expect("hold");
    app.touch(Touch::Up(point)).expect("up");
    assert_eq!(labels(&app), "5\n");
    app.advance(2000).expect("rest");
    assert_eq!(labels(&app), "5\n");
    tap(&mut app, point);
    assert_eq!(labels(&app), "6\n");
}

#[test]
fn views_know_what_is_around_them_and_where_they_are() {
    let mut app = screen(
        "local Inside = ui.component(function()
                return function()
                    local around = ui.around
                    return ui.Text(`{around.enabled} {around.editing} {around.controlSize}`)
                end
            end)
            return function()
                local rows = { Inside {}:disabled():controlSize('small') }
                for index = 1, 30 do
                    rows[index + 1] = ui.Text(index):height(60):effect(function(view, place)
                        if index == 9 then print(math.round(place.y)) end
                        return view:opacity(math.clamp(place.y / 400, 0, 1))
                    end)
                end
                return ui.Scroll('vertical', rows)
            end",
    );
    assert!(
        labels(&app).contains("false false small"),
        "{}",
        labels(&app)
    );
    let places =
        |log: String| -> Vec<f32> { log.lines().filter_map(|line| line.parse().ok()).collect() };
    app.advance(100).expect("settle");
    let before = places(app.take_log());
    flick(&mut app, at(180.0, 600.0), at(180.0, 400.0));
    let after = places(app.take_log());
    assert!(
        after.last().expect("a place") < before.last().expect("a place"),
        "{after:?}"
    );
}

#[test]
fn text_sizes_stay_within_the_limits_of_a_view() {
    let mut app = screen(
        "return function()
                return ui.Column {
                    ui.Text('free'),
                    ui.Column { ui.Text('held') }:textSize({ max = 1.2 }),
                    ui.Text('fixed'):textSize(1),
                }
            end",
    );
    let height = |app: &App, label: &str| find(app, label).area.size.height;
    let usual = height(&app, "free");
    app.set_text_scale(2.0).expect("text size");
    assert!(2.0f32.mul_add(-usual, height(&app, "free")).abs() < 1.0);
    assert!(1.2f32.mul_add(-usual, height(&app, "held")).abs() < 1.0);
    assert!((height(&app, "fixed") - usual).abs() < 1.0);
}

#[test]
fn an_app_cannot_pile_up_what_it_asks_for() {
    let mut app = screen(
        "local answers = 0
            return function()
                return ui.Button('Ask', function()
                    for index = 1, 200 do
                        ui.task(function()
                            local file = ui.phone.pickFile()
                            answers += 1
                            if answers == 136 then print('refused', answers, file) end
                        end)
                    end
                    local big = string.rep('x', 3_000_000)
                    for index = 1, 3 do
                        ui.task(function() print('saved', ui.phone.saveFile('a', big)) end)
                    end
                end)
            end",
    );
    press(&mut app, "Ask");
    assert_eq!(app.take_requests().len(), 64);
    assert_eq!(
        app.take_log(),
        "refused 136 nil\nsaved false\nsaved false\nsaved false\n"
    );
    let mut app = screen(
        "return function()
                return ui.Button('Ask', function()
                    local big = string.rep('x', 3_000_000)
                    for index = 1, 3 do
                        ui.task(function() print('saved', ui.phone.saveFile('a', big)) end)
                    end
                end)
            end",
    );
    press(&mut app, "Ask");
    assert_eq!(app.take_requests().len(), 1);
    assert_eq!(app.take_log(), "saved false\nsaved false\n");
}

#[test]
fn a_wrong_or_late_answer_changes_nothing() {
    let mut app = screen(
        "return function()
                return ui.Button('Ask', function() print(ui.phone.clipboard()) end)
            end",
    );
    app.answer(1, &[b"early"]).expect("early");
    press(&mut app, "Ask");
    let number = app.take_requests().pop().expect("a request").number;
    app.answer(number + 1, &[b"wrong"]).expect("wrong");
    assert_eq!(app.take_log(), "");
    app.answer(number, &[b"right"]).expect("right");
    app.answer(number, &[b"late"]).expect("late");
    assert_eq!(app.take_log(), "right\n");
    assert!(problem("ui.phone.saveFile('a', {})").contains("needs a name and the data"));
    assert!(
        problem("return function() return function() return ui.Text(ui.phone.clipboard()) end end")
            .contains("can't wait")
    );
}

#[test]
fn inner_corners_follow_the_card_around_them() {
    let app = screen(
        "local function card(gap, inside)
            return ui.Stack { inside:frame({ maxWidth = math.huge, maxHeight = math.huge }) }
                :padding(gap):frame({ width = 300, height = 130 }):background('surface'):corner(40):border('text')
        end
        return function()
            return ui.Column {
                card(10, ui.Text('Ten'):background('accent'):corner('concentric')),
                card(24, ui.Rectangle():fill('danger'):corner('concentric')),
                card(60, ui.Text('Least'):background('accent'):corner('concentric', 6)),
                card(8, ui.Stack {
                    ui.Text('Two deep'):frame({ maxWidth = math.huge, maxHeight = math.huge })
                        :background('accent'):corner('concentric'),
                }:padding(16):background('separator'):corner('concentric')),
                ui.Text('No card'):padding(12):background('accent'):corner('concentric', 4),
            }:gap(12)
        end",
    );
    looks_like(&app, "concentric", 0x8714_BD46_2DDD_8509);
    let found = problem(
        "return function() return function() return ui.Text('a'):corner('concentric', 'b') end end",
    );
    assert!(found.contains("least size is a number"), "{found}");
}

const SIDED: &str = "local function block(color, width, height)
        return ui.Stack({}):width(width):height(height):background(color)
    end
    return function()
        return ui.Column {
            ui.Row { block('accent', 40, 20), block('danger', 60, 30), ui.Spacer(), block('warning', 30, 40) }
                :padding({ leading = 30, trailing = 6 }):background('surface')
                :corner({ topLeading = 20, bottomTrailing = 8 }),
            ui.Grid(3, { block('accent', 20, 20), block('danger', 90, 20), block('success', 40, 20), block('text', 50, 20) })
                :gap(10):align('topLeading'),
            ui.Stack { block('separator', 200, 60), block('accent', 50, 20) }:align('bottomTrailing')
                :overlay(block('danger', 20, 20), 'topLeading'),
            ui.Column { block('accent', 120, 10), block('danger', 60, 10) }:gap(4):align('leading')
                :frame({ maxWidth = math.huge, align = 'leading' }),
            ui.Row { block('accent', 40, 20), ui.Rectangle():fill(ui.linearGradient({ 'danger', 'accent' }, 'leading', 'trailing')):width(80):height(20):flipsWithDirection() }
                :frame({ maxWidth = math.huge, align = 'trailing' }),
            ui.Scroll('horizontal', { block('danger', 200, 40), block('accent', 200, 40), block('warning', 200, 40):id('last') })
                :height(40),
        }:gap(12):direction(SIDE)
    end";

#[test]
fn right_to_left_is_the_mirror_of_left_to_right() {
    let side = |name: &str| screen(&SIDED.replace("SIDE", &format!("'{name}'")));
    let mut left = side("leftToRight");
    let mut right = side("rightToLeft");
    let matches = |left: &App, right: &App| {
        let width = usize::try_from(left.canvas().bounds().width()).expect("width");
        let rows = |app: &App| -> Vec<Vec<u32>> {
            let pixels = app.canvas().pixels();
            pixels.chunks_exact(width).map(<[u32]>::to_vec).collect()
        };
        let mut mirrored = rows(right);
        for row in &mut mirrored {
            row.reverse();
        }
        let wrong = rows(left)
            .iter()
            .zip(&mirrored)
            .filter(|(one, other)| one != other)
            .count();
        assert_eq!(wrong, 0);
    };
    looks_like(&right, "right-to-left", 0x14EE_561D_D02F_1671);
    matches(&left, &right);
    let before = fingerprint(&right);
    let strip = left.canvas().bounds().height() / 2;
    let y = f32::from(i16::try_from(strip).expect("height")) / 2.0 + 138.0;
    for step in [0.0, 30.0, 60.0, 90.0_f32] {
        let touch = |x: f32| {
            if step > 0.0 {
                Touch::Move(Point { x, y })
            } else {
                Touch::Down(Point { x, y })
            }
        };
        left.touch(touch(200.0 - step)).expect("left");
        right.touch(touch(160.0 + step)).expect("right");
        left.advance(16).expect("left");
        right.advance(16).expect("right");
    }
    assert_ne!(before, fingerprint(&right));
    matches(&left, &right);
    left.touch(Touch::Up(Point { x: 110.0, y })).expect("left");
    right
        .touch(Touch::Up(Point { x: 250.0, y }))
        .expect("right");
    left.advance(5000).expect("left");
    right.advance(5000).expect("right");
    matches(&left, &right);
}

#[test]
fn words_sliders_and_jumps_follow_the_direction() {
    let mut app = screen(
        "local level = ui.state(0)
        local scroller = ui.scroller()
        local function name() return ui.Text(ui.around.direction) end
        local Name = ui.component(function() return name end)
        return function()
            return ui.Column {
                ui.Text('Start'):frame({ maxWidth = math.huge, align = 'leading' }),
                ui.Row { ui.Icon('forward'), ui.Icon('heart'), Name({}) },
                ui.Slider(level, { min = 0, max = 100 }),
                ui.Scroll('horizontal', {
                    ui.Text('One'):width(300), ui.Text('Two'):width(300), ui.Text('Three'):width(300):id('three'),
                }):height(40):scroller(scroller),
                ui.Text('Jump'):onTap(function() scroller:scrollTo('three', 'trailing') end),
                ui.Text(`Level {level.value}`),
            }:gap(16):padding(20):direction('rightToLeft')
        end",
    );
    looks_like(&app, "right-to-left-words", 0xE384_BA96_0469_6BED);
    let area = |app: &App, name: &str| {
        let items = app.spoken();
        let item = items.iter().find(|item| item.label.starts_with(name));
        item.expect(name).area
    };
    let slider = area(&app, "Slider");
    tap(
        &mut app,
        Point {
            x: slider.origin.x + slider.size.width * 0.25,
            y: slider.origin.y + slider.size.height * 0.5,
        },
    );
    area(&app, "Level 75");
    let jump = area(&app, "Jump").origin;
    tap(
        &mut app,
        Point {
            x: jump.x + 4.0,
            y: jump.y + 4.0,
        },
    );
    let three = area(&app, "Three").origin.x;
    assert!((three - 20.0).abs() < 1.0, "{three}");
}

#[test]
fn what_is_presented_keeps_the_look_around_it() {
    let source = |around: &str, before: &str, kind: &str| {
        format!(
            "local on = ui.state(true)
            local function inside() return ui.Text('Seen'):color('accent'):padding(20) end
            return function()
                return ui.Column {{ ui.Column {{}}{before}:{kind}(on, inside) }}{around}
            end"
        )
    };
    let red = ":tint({ hex = '#FF0000' })";
    for kind in ["cover", "sheet"] {
        let has_red = |around: &str, before: &str| {
            let app = screen(&source(around, before, kind));
            app.canvas().pixels().contains(&0xFFFF_0000)
        };
        assert!(has_red(red, ""), "{kind}");
        assert!(!has_red("", red), "{kind}");
        assert!(!has_red("", ""), "{kind}");
    }
    let same = screen(
        "local on = ui.state(true)
        return function()
            return ui.Stack {}:cover(on, function() return ui.Text('Seen'):color('accent') end)
                :tint({ hex = '#FF0000' }):theme('dark'):font('largeTitle')
        end",
    );
    looks_like(&same, "presented-look", 0xB240_A085_BA20_5EB5);
}

#[test]
fn spaces_at_the_end_never_cut_a_text() {
    let seen = |words: &str| {
        fingerprint(&screen(&format!(
            "return function() return ui.Column {{ ui.Text('{words}'):lineLimit(1) }} end"
        )))
    };
    assert_eq!(seen("12:50"), seen("12:50  "));
    assert_eq!(seen("12:50"), seen("12:50     "));
    assert_ne!(seen("12:50"), seen("12:51"));
}

#[test]
fn a_stopwatch_shows_parts_of_a_second() {
    let source = app("return function()
            local started = ui.clock()
            return function()
                return ui.Column {
                    ui.Timeline(0.1, function() return ui.Text(string.format('%.1f', ui.clock() - started)) end),
                    ui.Text(string.format('since 1970: %.3f', started)),
                }
            end
        end");
    let bundle = Bundle {
        main: source,
        clock: Clock {
            milliseconds: 1_798_807_921_250,
            zone_minutes: 420,
        },
        ..Bundle::default()
    };
    let mut app = open(&bundle, Screen::new(SIZE, 1.0, Theme::Light)).expect("open");
    assert_eq!(labels(&app), "0.0\nsince 1970: 1798807921.250\n");
    for _ in 0..25 {
        app.advance(50).expect("wait");
    }
    let shown = labels(&app);
    assert!(
        shown.starts_with("1.2\n") || shown.starts_with("1.3\n"),
        "{shown}"
    );
}

#[test]
fn clock_and_calculator_icons_are_drawn() {
    let app = screen(
        "return function()
            return ui.Row { ui.Icon('stopwatch'), ui.Icon('timer'), ui.Icon('pin'), ui.Icon('calculator') }
                :gap(20):font(60)
        end",
    );
    looks_like(&app, "clock-icons", 0x9D24_8DFC_8728_B4F6);
}

const BENT: &str = "local open = ui.state(false)
    local taps = ui.state(0)
    local function card(name)
        return ui.Column {
            ui.Text(name):font('title'),
            ui.Text('Tilted words'),
            ui.Rectangle():fill(ui.linearGradient({ 'accent', 'danger' })):height(20),
        }:gap(8):padding(12):width(150):background('surface'):corner(16):border('accent', 2)
    end
    return function()
        return ui.Column {
            ui.Row {
                card('Side'):rotate3d(50, 'y'),
                card('Back'):rotate3d(180, 'y'),
            }:gap(16),
            ui.Row {
                card('Lean'):transform({ { 1, 0.3, 0 }, { 0, 1, 0 } }),
                card('Road'):transform({ { 1, 0, 0 }, { 0, 1, 0 }, { 0, 0.006, 1 } }),
            }:gap(16),
            card('Both'):rotate3d(40, { x = 1, y = 1 }, { anchor = 'leading', perspective = 0.5 })
                :opacity(0.6):blur(1):rotation(20),
            ui.Stack { card('Cut'):rotate3d(60, 'x') }:corner(24):background('separator'):clip():height(90),
            ui.Text(`Flip {taps.value}`):padding(24):background('accent'):corner(12)
                :rotate3d(if open.value then 60 else 0, 'y', { anchor = 'leading' })
                :onTap(function()
                    taps.value += 1
                    ui.animate('smooth', function() open.value = not open.value end)
                end),
        }:gap(28)
    end";

#[test]
fn views_tilt_and_bend() {
    let mut app = screen(BENT);
    looks_like(&app, "bent", 0x6653_9191_15EB_A8A6);
    let words = |app: &App| {
        let spoken = app.spoken();
        let flip = spoken.iter().find(|item| item.label.starts_with("Flip"));
        flip.expect("flip").area
    };
    let flat = words(&app);
    let end = Point {
        x: flat.origin.x + flat.size.width - 8.0,
        y: flat.origin.y + flat.size.height * 0.5,
    };
    app.touch(Touch::Down(end)).expect("down");
    app.touch(Touch::Up(end)).expect("up");
    app.advance(120).expect("frame");
    let halfway = fingerprint(&app);
    app.advance(5000).expect("settle");
    looks_like(&app, "bent-open", 0x4E2E_C693_4C07_FD79);
    assert_ne!(halfway, fingerprint(&app));
    let partly = fingerprint(&app);
    app.set_theme(Theme::Dark).expect("dark");
    app.set_theme(Theme::Light).expect("light");
    assert_eq!(partly, fingerprint(&app));
    let tilted = words(&app);
    assert!(tilted.size.width < flat.size.width * 0.7, "{tilted:?}");
    tap(&mut app, end);
    assert_eq!(words(&app), tilted);
    tap(
        &mut app,
        Point {
            x: flat.origin.x + 10.0,
            ..end
        },
    );
    assert!(words(&app).size.width > flat.size.width * 0.9);
}

#[test]
fn a_change_inside_a_bent_view_is_painted_where_it_shows() {
    let mut app = screen(
        "local taps = ui.state(0)
        return function()
            return ui.Column {
                ui.Text('Add'):padding(20):onTap(function() taps.value += 1 end),
                ui.Stack { ui.Text(taps.value):font('title') }:frame({ width = 80, height = 50 }):background('surface'):transform({ { 1, 0, 90 }, { 0.4, 1, 200 } }):blur(2),
            }
        end",
    );
    let add = app.spoken()[0].area;
    tap(
        &mut app,
        Point {
            x: add.origin.x + 10.0,
            y: add.origin.y + 10.0,
        },
    );
    let partly = fingerprint(&app);
    assert!(app.spoken().iter().any(|item| item.label == "1"));
    app.set_theme(Theme::Dark).expect("dark");
    app.set_theme(Theme::Light).expect("light");
    assert_eq!(partly, fingerprint(&app));
}

#[test]
fn views_seen_from_the_edge_or_behind_the_eye_are_not_drawn() {
    let blank = screen("return function() return ui.Spacer() end");
    for change in [
        "rotate3d(90, 'y', { perspective = 0 })",
        "transform({ { 0, 0, 0 }, { 0, 1, 0 } })",
        "transform({ { 1, 0, 0 }, { 0, 1, 0 }, { 0, 0, -1 } })",
        "transform({ { 1e6, 1e6, 1e6 }, { -1e6, 1e6, 1e6 }, { 1e6, 1e6, -1e6 } })",
    ] {
        let app = screen(&format!(
            "return function() return ui.Text('Gone'):background('accent'):{change} end"
        ));
        assert_eq!(fingerprint(&app), fingerprint(&blank), "{change}");
    }
    for (body, expected) in [
        ("rotate3d(0 / 0, 'y')", "needs numbers"),
        ("rotate3d(10, 'up')", "turns around x, y, z"),
        (
            "rotate3d(10, 'x', { anchor = 'middle' })",
            "no place 'middle'",
        ),
        ("rotate3d(10, 'x', { perspective = -1 })", "below 0"),
        ("transform({ { 1, 0 } })", "rows of three numbers"),
    ] {
        let found = problem(&format!(
            "return function() return function() return ui.Text('a'):{body} end end"
        ));
        assert!(found.contains(expected), "{found}");
    }
}

#[test]
fn a_screen_reader_moves_to_a_view_and_back() {
    let mut app = start(&app("return function()
        local wanted = ui.state(false)
        return function() return ui.Column({
            ui.Button('Check', function() wanted.value = true end),
            ui.Text('Wrong number'):screenReaderFocus(wanted),
            ui.Text(if wanted.value then 'reading' else 'elsewhere'),
        }) end end"));
    let place = find(&app, "Wrong number").listens;
    assert!(place.is_some());
    assert_eq!(find(&app, "Check").listens, None);
    let button = find(&app, "Check").key.expect("button");
    app.activate(button).expect("press");
    let asked = app.take_requests();
    let asked: Vec<_> = asked.iter().map(|one| (&*one.kind, &*one.text)).collect();
    let number = place.expect("place").0.to_string();
    assert_eq!(asked, [("listen", &*number)]);
    app.listen(place).expect("listen");
    assert!(find(&app, "reading").key.is_none());
    app.listen(None).expect("leave");
    find(&app, "elsewhere");
    app.listen(place).expect("listen");
    find(&app, "reading");
    assert_eq!(app.take_requests().len(), 0);
}

#[test]
fn a_keyboard_moves_a_ring_between_controls() {
    let mut app = start(&app("return function()
        local name, level, there = ui.state(''), ui.state(0.5), ui.state(false)
        return function() return ui.Column({
            ui.Button('First', function() print('first') end),
            ui.Button('Out', function() print('out') end):focusable(false),
            ui.Button('Off', function() print('off') end):disabled(),
            ui.TextField('Name', name),
            ui.Slider(level):describe({ label = 'Level' }),
            ui.Button('Last', function() there.value = true end):width(100),
            ui.Text(`card {there.value}`):focusable(there),
            ui.Text('plain'),
        }) end end"));
    let plain = fingerprint(&app);
    let press = |app: &mut App, keys: &str| {
        app.press(keys).expect("press");
        app.take_log()
    };
    press(&mut app, "tab");
    assert_ne!(fingerprint(&app), plain);
    assert_eq!(press(&mut app, "return"), "first\n");
    press(&mut app, "tab");
    app.type_key(&KeyPress::Text("Lan".into())).expect("type");
    assert_eq!(find(&app, "Name").value, "Lan");
    let before = find(&app, "Level").value;
    press(&mut app, "tab");
    app.type_key(&KeyPress::Right).expect("right");
    assert_ne!(find(&app, "Level").value, before);
    assert_eq!(find(&app, "Name").value, "Lan");
    press(&mut app, "tab");
    find(&app, "card false");
    press(&mut app, "space");
    find(&app, "card true");
    press(&mut app, "shift+tab");
    find(&app, "card false");
    press(&mut app, "tab");
    find(&app, "card true");
    press(&mut app, "tab");
    find(&app, "card false");
    assert_eq!(press(&mut app, "space"), "first\n");
    press(&mut app, "shift+tab");
    find(&app, "card true");
    tap(&mut app, Point { x: 350.0, y: 790.0 });
    find(&app, "card false");
    assert_eq!(press(&mut app, "return"), "");
}

#[test]
fn the_ring_scrolls_to_what_it_reaches_and_stays_in_a_sheet() {
    let mut app = start(&app("return function()
        local open = ui.state(false)
        return function()
            local rows = {}
            for index = 1, 60 do
                rows[index] = ui.Button(`Row {index}`, function()
                    print(`row {index}`)
                    open.value = true
                end)
            end
            return ui.Scroll('vertical', rows):sheet(open, function()
                return ui.Button('Inside', function() print('inside') end)
            end)
        end end"));
    assert!(!app.spoken().iter().any(|item| item.label == "Row 60"));
    for _ in 0..59 {
        app.press("tab").expect("tab");
    }
    let area = find(&app, "Row 59").area;
    assert!(area.origin.y > 0.0 && area.origin.y + area.size.height < 800.0);
    app.press("shift+tab").expect("back");
    app.press("return").expect("return");
    assert_eq!(app.take_log(), "row 58\n");
    app.advance(1000).expect("time");
    for _ in 0..5 {
        app.press("tab").expect("tab");
    }
    app.press("return").expect("return");
    assert_eq!(app.take_log(), "inside\n");
}

#[test]
fn groups_and_languages_reach_the_screen_reader() {
    let mail = screen(
        "return function() return ui.Column({
            ui.Text('Xin chào'):language('vi'),
            ui.Text('Lan'):describe({ group = 'Unread' }),
            ui.Text('Minh'),
        }) end",
    );
    let words = |label| {
        let found = find(&mail, label);
        (found.language, found.group)
    };
    assert_eq!(words("Xin chào"), ("vi".to_owned(), String::new()));
    assert_eq!(words("Lan"), (String::new(), "Unread".to_owned()));
    assert_eq!(words("Minh"), (String::new(), String::new()));
    let wrong =
        problem("return function() return function() return ui.Text('a'):language('viet') end end");
    assert!(wrong.contains("two small letters"));
}

#[test]
fn names_and_codes_are_written_without_telex() {
    let typed = |change: &str| {
        let source = app(&format!(
            "return function()
                local name = ui.state('')
                return function() return ui.Column({{
                    ui.TextField('Name', name){change},
                    ui.Text('[' .. name.value .. ']'),
                }}) end end"
        ));
        let mut app = start(&source);
        app.set_setting(Setting::Telex, true).expect("telex");
        let field = find(&app, "Name").key.expect("field");
        app.activate(field).expect("open");
        for letter in ["a", "a", "s"] {
            app.type_key(&KeyPress::Text(letter.to_owned()))
                .expect("type");
        }
        let spoken = app.spoken();
        let found = spoken.iter().find(|item| item.label.starts_with('['));
        found.expect("text").label.clone()
    };
    assert_eq!(typed(""), "[ấ]");
    assert_eq!(typed(":autocorrect(false)"), "[aas]");
    assert_eq!(typed(":contentType('username')"), "[aas]");
    assert_eq!(typed(":contentType('name')"), "[ấ]");
    let wrong = problem(
        "return function() return function()
        return ui.TextField('a', ui.state('')):contentType('shoe') end end",
    );
    assert!(wrong.contains("no content type 'shoe'"));
}

#[test]
fn a_view_becomes_a_picture() {
    let mut app = start(&app("return function()
        local found = ui.state('')
        local Inner = ui.component(function()
            return function() return ui.Text('7'):font(30):color('white') end
        end)
        local function card()
            return ui.Stack({ Inner({}) }):frame({ width = 60, height = 40 }):background('danger')
        end
        return function() return ui.Column({
            ui.Button('Draw', function()
                found.value = ui.render(card(), { width = 60, height = 40 }) or 'nothing'
            end),
            ui.Button('Huge', function()
                found.value = ui.render(card(), { width = 6000, height = 4000 }) or 'nothing'
            end),
            ui.Text(found.value),
            string.find(found.value, 'picture') and ui.Picture(found.value, { density = 2 }),
            card(),
        }):gap(10) end end"));
    let button = find(&app, "Draw").key.expect("button");
    app.activate(button).expect("press");
    app.advance(1000).expect("settle");
    looks_like(&app, "rendered-view", 0x8289_61B3_F3FF_BB82);
    let button = find(&app, "Huge").key.expect("button");
    app.activate(button).expect("press");
    find(&app, "nothing");
    assert_eq!(app.take_requests().len(), 0);
}

#[test]
fn letters_are_drawn_one_by_one() {
    let app = screen(
        "return function() return ui.Letters('Chào buổi sáng, hôm nay thế nào?', function(letter, index, count)
            return letter:offset(0, 6 * math.sin(index)):opacity(index / count)
        end):font('title'):padding(20) end",
    );
    looks_like(&app, "letters", 0xEDE4_0BB5_C4A1_1711);
    let words: Vec<_> = app.spoken().into_iter().map(|item| item.label).collect();
    assert_eq!(words, ["Chào buổi sáng, hôm nay thế nào?"]);
}

#[test]
fn views_that_come_and_go_leave_no_memory_behind() {
    let source = app("
        local round = ui.state(0)
        local Rows = ui.component(function()
            return function()
                local rows = {}
                for place = 1, 40 do rows[place] = ui.Text('a'):id(`a row with a long name {place}`) end
                return ui.Column(rows)
            end
        end)
        return function() return function()
            return ui.Column({ Rows({}):id(round.value) }):frame({ maxWidth = math.huge, maxHeight = math.huge })
                :onTap(function() round.value += 1 end)
        end end");
    let mut app = start(&source);
    let mut most_after = |rounds| {
        let memory = (0..rounds).map(|_| {
            tap(&mut app, Point { x: 180.0, y: 790.0 });
            app.memory_used()
        });
        memory.max().expect("memory")
    };
    let early = most_after(100);
    let late = most_after(400);
    assert!(late < early + early / 4, "{early} bytes, then {late}");
}

#[test]
fn a_view_stays_itself_while_thousands_of_others_come_and_go() {
    let source = app("
        local round = ui.state(0)
        return function() return function()
            return ui.Column({
                ui.Rectangle():fill({ hex = '#FF0000' }):id('kept'):height(400):transition('fade'),
                ui.Text('next'):id(round.value):height(100)
                    :onTap(function() ui.animate('linear', function() round.value += 1 end) end),
            })
        end end");
    let mut app = start(&source);
    for round in 0..2500 {
        let next = Point { x: 180.0, y: 600.0 };
        app.touch(Touch::Down(next)).expect("down");
        app.touch(Touch::Up(next)).expect("up");
        app.advance(16).expect("a moment");
        let middle = app.canvas().pixels()[720 * 600 + 360];
        assert_eq!(middle, 0xFFFF_0000, "round {round}");
        app.advance(5000).expect("settle");
    }
}
