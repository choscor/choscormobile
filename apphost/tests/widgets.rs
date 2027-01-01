use std::fs;
use std::time::{Duration, Instant};

use choscormobile_apphost::app::{
    App, Bundle, Control, HOME_KIT, KIT, Request, Widget, build, start,
};
use choscormobile_apphost::gallery;
use choscormobile_apphost::png;
use choscormobile_ui::{Point, Screen, Size, Theme, Touch, read_frame};

const SIZE: Size = Size {
    width: 360.0,
    height: 400.0,
};
const WALKS: &str = "
    local ui = require('@choscormobile/ui')
    local Row = ui.component(function(props)
        return function()
            return ui.Row({ ui.Icon('clock'):color('accent'), ui.Text(props.text):bold() }):gap(6)
        end
    end)
    return function()
        local walks = ui.state(3)
        ui.widget('walks', {
            title = 'Next walk',
            about = 'When the dog goes out',
            sizes = { 'medium', 'small' },
            views = function(size)
                local entries = {}
                for index = 1, walks.value do
                    table.insert(entries, {
                        at = index * 3600,
                        link = `walks/{index}`,
                        view = ui.Column({
                            Row({ text = `{size} {index}` }),
                            ui.Button('Done', function() print('no') end),
                        }):padding(12):gap(8):frame({ maxWidth = 1000, maxHeight = 1000 })
                            :background({ hex = '#FFE9C7' }):onTap(function() print('no') end),
                    })
                end
                return entries
            end,
        })
        return function()
            return ui.Button('Fewer', function() walks.value = 2 end)
        end
    end";

fn screen() -> Screen {
    Screen::new(SIZE, 2.0, Theme::Light)
}

fn open(source: &str) -> App {
    start(source, screen()).expect("the app should start")
}

fn sent(app: &mut App) -> Option<Vec<Widget>> {
    let requests = app.take_requests();
    let found = requests.iter().rfind(|request| request.kind == "widgets");
    found.map(|request| Widget::read_all(&request.data).expect("widgets"))
}

fn view_of(body: &str) -> Vec<u8> {
    let source = format!(
        "local ui = require('@choscormobile/ui')
        return function()
            ui.widget('one', {{ title = 'One', views = function() return {body} end }})
            return function() return ui.Text('app') end
        end"
    );
    let mut app = open(&source);
    app.advance(1000).expect("advance");
    let widgets = sent(&mut app).expect("sent");
    let moment = widgets[0].faces[0].moments.first();
    let log = app.take_log();
    moment.unwrap_or_else(|| panic!("{log}")).view.clone()
}

fn home(body: &str) -> App {
    let source = format!(
        "local ui = require('@choscormobile/ui')
        local home = require('@choscormobile/home')
        return function() return function() return {body} end end"
    );
    let bundle = Bundle {
        main: source,
        ..Bundle::default()
    };
    let kit: Vec<_> = [HOME_KIT].into_iter().chain(KIT).collect();
    let program = build(&bundle, &kit).expect("build");
    App::open(&program, screen()).expect("home")
}

fn framed() -> App {
    home(
        "ui.Stack({ home.Widget('one') }):frame({ width = 160, height = 160 })
            :corner(24):onTap(function() print('opened') end)",
    )
}

fn pixels(app: &App) -> Vec<u32> {
    app.canvas().pixels().to_vec()
}

fn fingerprint(pixels: &[u32]) -> u64 {
    pixels.iter().fold(0, |hash: u64, &pixel| {
        (hash ^ u64::from(pixel)).wrapping_mul(0x0100_0000_01B3)
    })
}

fn outside_changed(before: &[u32], after: &[u32]) -> usize {
    let changed = before.iter().zip(after).enumerate();
    changed
        .filter(|(place, (one, other))| {
            let (x, y) = (place % 720, place / 720);
            let is_inside = (200..520).contains(&x) && (240..560).contains(&y);
            !is_inside && one != other
        })
        .count()
}

#[test]
fn an_app_describes_its_widgets() {
    let mut app = open(WALKS);
    assert!(sent(&mut app).is_none());
    assert!(app.next_change().is_some_and(|change| change <= 1000));
    app.advance(1000).expect("advance");
    let widgets = sent(&mut app).expect("sent");
    assert_eq!(widgets.len(), 1);
    let widget = &widgets[0];
    assert_eq!(
        (widget.name.as_str(), widget.title.as_str()),
        ("walks", "Next walk")
    );
    let faces = widget.faces.iter();
    let faces: Vec<_> = faces
        .map(|face| {
            let moments = face.moments.iter();
            let moments = moments.map(|moment| (moment.minute, moment.link.as_str()));
            (face.extent.name(), moments.collect::<Vec<_>>())
        })
        .collect();
    let moments = vec![(60, "walks/1"), (120, "walks/2"), (180, "walks/3")];
    assert_eq!(faces, [("small", moments.clone()), ("medium", moments)]);
    assert_eq!(app.next_change(), None);
}

#[test]
fn widgets_follow_the_state_they_read() {
    let mut app = open(WALKS);
    app.advance(1000).expect("advance");
    assert!(sent(&mut app).is_some());
    let middle = Point { x: 180.0, y: 200.0 };
    for _ in 0..2 {
        app.touch(Touch::Down(middle)).expect("down");
        app.touch(Touch::Up(middle)).expect("up");
    }
    assert!(sent(&mut app).is_none());
    app.advance(1000).expect("advance");
    let widgets = sent(&mut app).expect("sent again");
    assert_eq!(widgets[0].faces[0].moments.len(), 2);
    app.advance(5000).expect("advance");
    assert!(sent(&mut app).is_none());
}

#[test]
fn widgets_are_sent_when_the_app_leaves() {
    let mut app = open(WALKS);
    app.set_active(false).expect("background");
    assert!(sent(&mut app).is_some());
}

#[test]
fn a_widget_is_drawn_and_hears_no_touches() {
    let view = view_of(
        "ui.Column({ ui.Text('7:30'):font('title'), ui.Button('Go', function() print('no') end) })
            :frame({ maxWidth = 1000, maxHeight = 1000 }):background({ hex = '#FFE9C7' })",
    );
    let mut home = framed();
    let empty = pixels(&home);
    home.add_frame("one", &view).expect("frame");
    let shown = pixels(&home);
    fs::create_dir_all("../target/pictures").expect("folder");
    fs::write("../target/pictures/widget.png", png::encode(home.canvas())).expect("picture");
    let orange = shown.iter().filter(|&&pixel| pixel == 0xFFFF_E9C7).count();
    assert!(orange > 60_000, "{orange}");
    assert_eq!(outside_changed(&empty, &shown), 0);
    for y in [130.0, 200.0, 220.0] {
        let point = Point { x: 180.0, y };
        home.touch(Touch::Down(point)).expect("down");
        home.touch(Touch::Up(point)).expect("up");
        home.advance(1000).expect("settle");
    }
    assert_eq!(home.take_log(), "opened\nopened\nopened\n");
    assert!(home.spoken().iter().any(|item| item.label.contains("7:30")));
    home.remove_frame("one");
    assert_eq!(fingerprint(&pixels(&home)), fingerprint(&empty));
}

#[test]
fn a_widget_cannot_draw_outside_its_frame() {
    for body in [
        "ui.Text('wide'):background('danger'):frame({ width = 900, height = 900 }):background('danger')",
        "ui.Rectangle():color('danger'):offset(90, 40):shadow(60)",
        "ui.Rectangle():color('danger'):scale(6):rotation(30)",
        "ui.Rectangle():color('danger'):rotate3d(50, 'y'):scale(3)",
        "ui.Rectangle():color('danger'):ignoreSafeArea():blur(20)",
        "ui.Rectangle():color('danger'):overlay(ui.Text('over'):background('danger'):offset(0, 90))",
        "ui.Text('huge'):font(300):color('danger'):fixedSize()",
        "ui.Rectangle():color('danger'):frame({ width = 400, height = 400 }):blend('erase')",
    ] {
        let mut home = framed();
        let empty = pixels(&home);
        home.add_frame("one", &view_of(body)).expect(body);
        let shown = pixels(&home);
        assert!(shown != empty, "{body}");
        assert_eq!(outside_changed(&empty, &shown), 0, "{body}");
    }
}

#[test]
fn says_what_a_widget_cannot_hold() {
    for (body, reason) in [
        (
            "ui.Scroll('vertical', {})",
            "a widget can't hold a scroll view",
        ),
        (
            "ui.TextField('Name', ui.state(''))",
            "a widget can't hold a text field",
        ),
        ("5", "must return a view or a list of entries"),
        ("{ { at = 1 } }", "needs a view"),
        (
            "{ { link = 'a\\nb', view = ui.Text('a') } }",
            "a widget's link is text",
        ),
    ] {
        let source = format!(
            "local ui = require('@choscormobile/ui')
            return function()
                ui.widget('one', {{ title = 'One', views = function() return {body} end }})
                return function() return ui.Text('app') end
            end"
        );
        let mut app = open(&source);
        let error = app.advance(1000).expect_err(body).to_string();
        assert!(error.contains(reason), "{error}");
    }
}

#[test]
fn a_view_that_is_too_large_is_left_out() {
    let source = WALKS.replace(
        "ui.Button('Done', function() print('no') end)",
        "ui.Column(index == 2 and table.create(300, ui.Text('a')) or {})",
    );
    let mut app = open(&source);
    app.advance(1000).expect("advance");
    let widgets = sent(&mut app).expect("sent");
    let minutes = widgets[0].faces[0].moments.iter();
    let minutes: Vec<_> = minutes.map(|moment| moment.minute).collect();
    assert_eq!(minutes, [60, 180]);
    assert!(app.take_log().contains("the widget 'walks': "));
}

const RICH: &str = "ui.Column({
    ui.Row({ ui.Icon('clock'), ui.Text('Hello there'):lineLimit(1):shrinkText(0.5), ui.Spacer() }):gap(4),
    ui.Stack({ ui.Circle():color('accent'), ui.Text('12'):font(40):rotation(10) }):shadow(8),
    ui.Grid(3, { ui.Text('a'), ui.Text('b'), ui.Capsule():color('danger') }):gap(2),
    ui.FitFirst({ ui.Text('a long line of words'), ui.Text('short') }),
    ui.Path({ width = 10, height = 10 }, function(pen)
        pen:move(0, 0) pen:curve(4, 9, 6, 1, 10, 10) pen:line(0, 10) pen:close()
    end):stroke('danger', 2):blur(3):opacity(0.5),
}):padding(8):background(ui.linearGradient({ 'accent', 'danger' })):corner(12):clip()";

#[test]
fn damaged_views_never_harm_the_home_screen() {
    let view = view_of(RICH);
    let mut home = framed();
    home.add_frame("one", &view).expect("frame");
    home.remove_frame("one");
    let empty = pixels(&home);
    let mut seed = 0x2545_F491_4F6C_DD1D_u64;
    let mut next = |most: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        usize::try_from(seed % u64::try_from(most).expect("most")).expect("number")
    };
    let (mut drawn, mut slowest) = (0, 0);
    for _ in 0..4000 {
        let mut damaged = view.clone();
        for _ in 0..=next(4) {
            let at = next(damaged.len());
            damaged[at] = match next(4) {
                0 => 0xFF,
                1 => 0x7F,
                2 => u8::try_from(next(16)).expect("byte"),
                _ => u8::try_from(next(256)).expect("byte"),
            };
        }
        let start = Instant::now();
        if home.add_frame("one", &damaged).is_ok() {
            drawn += 1;
            assert_eq!(outside_changed(&empty, &pixels(&home)), 0);
        }
        slowest = slowest.max(start.elapsed().as_millis());
    }
    println!("{drawn} drawn, slowest {slowest} ms");
    assert!(drawn > 400, "{drawn}");
    for end in 0..view.len() {
        assert!(read_frame(&view[..end]).is_err());
    }
}

#[test]
fn the_heaviest_widgets_stay_bounded() {
    let nested = |wrap: &str, times: usize, inner: &str| {
        (0..times).fold(inner.to_owned(), |body, _| wrap.replace('@', &body))
    };
    let many = |count: usize, view: &str| {
        format!(
            "(function() local all = {{}} for index = 1, {count} do table.insert(all, {view}) end return ui.Stack(all) end)()"
        )
    };
    let words = "string.rep('wide words ', 60)";
    let whole = "ui.Rectangle():color('danger'):opacity(0.5):frame({ width = 300, height = 300 })";
    for (name, body) in [
        (
            "rows",
            nested(
                "ui.Row({ @, ui.Text('aaaa aaaa'):shrinkText(0.1):lineLimit(1) })",
                20,
                &format!("ui.Text({words})"),
            ),
        ),
        (
            "lines",
            nested(
                "ui.Column({ ui.Row({ @, ui.Text('aaaa aaaa') }):padding(1), ui.Text('b') })",
                11,
                &format!("ui.Text({words})"),
            ),
        ),
        (
            "fits",
            nested(
                "ui.FitFirst({ ui.Row({ @, ui.Spacer() }), ui.Text('a') })",
                10,
                &format!("ui.Text({words}):shrinkText(0.1):lineLimit(1)"),
            ),
        ),
        ("layers", many(190, whole)),
        (
            "blurs",
            nested(
                "ui.Stack({ @ }):blur(200):frame({ width = 300, height = 300 })",
                5,
                whole,
            ),
        ),
        (
            "frost",
            many(
                5,
                "ui.Stack({}):background({ material = 'thin' }):frame({ width = 300, height = 300 })",
            ),
        ),
        (
            "bends",
            nested("ui.Stack({ @ }):rotate3d(20, 'y')", 5, whole),
        ),
        (
            "turned text",
            many(
                12,
                "ui.Text(string.rep('abcdefghij ', 60)):font(300):rotation(index)",
            ),
        ),
        (
            "text",
            many(
                180,
                "ui.Text('abcdefghijklmnopqrstuvwxyz0123456789'):font(20 + index / 2)",
            ),
        ),
        (
            "dashes",
            many(
                4,
                "ui.Path({ width = 10, height = 10 }, function(pen) pen:move(0, 0) for turn = 1, 110 do pen:curve(turn % 10, 9, 90, 1, index % 10, turn % 9) end end):stroke('danger', 200, { dash = { 0.1 } }):scale(10)",
            ),
        ),
        (
            "curves",
            many(
                4,
                "ui.Path({ width = 10, height = 10 }, function(pen) pen:move(0, 0) for turn = 1, 110 do pen:curve(turn % 10, 9, 90, 1, index % 10, turn % 9) end end):stroke('danger', 200):scale(10)",
            ),
        ),
    ] {
        let view = view_of(&body);
        let mut home = framed();
        let start = Instant::now();
        let shown = home.add_frame("one", &view);
        let time = start.elapsed();
        println!("{name}: {} bytes, {} ms", view.len(), time.as_millis());
        assert_eq!(shown, Ok(()), "{name}");
        assert!(time < Duration::from_secs(3), "{name}: {time:?}");
    }
}

#[test]
fn a_widget_that_costs_too_much_is_refused() {
    let many = |count: usize, view: &str| {
        format!(
            "ui.Stack((function() local all = {{}}
            for index = 1, {count} do table.insert(all, {view}) end return all end)())"
        )
    };
    let path = "ui.Path({ width = 9, height = 9 }, function(pen)
        pen:move(0, 0) for turn = 1, 99 do pen:line(turn, 9) end end):color('danger')";
    for (most, view) in [
        (198, "ui.Spacer()"),
        (5, "ui.Text('a'):blur(2)"),
        (5, "ui.Text('a'):background({ material = 'thin' })"),
        (5, "ui.Text('a'):mask(ui.Circle())"),
        (16, "ui.Text('a'):shadow(2)"),
        (81, "ui.Text(string.rep('a', 100))"),
        (5, path),
    ] {
        let sends = |count: usize| {
            let source = WALKS
                .replace(
                    "ui.Button('Done', function() print('no') end)",
                    &many(count, view),
                )
                .replace("Row({ text = `{size} {index}` }),", "")
                .replace("walks.value do", "1 do");
            let mut app = open(&source);
            app.advance(1000).expect("advance");
            let widgets = sent(&mut app).expect("sent");
            widgets[0].faces[0].moments.len() == 1
        };
        assert!(sends(most), "{view}");
        assert!(!sends(most + 1), "{view}");
    }
}

#[test]
fn widgets_that_look_the_same_are_not_sent_again() {
    let source = WALKS.replace("1, walks.value do", "1, math.min(walks.value, 1) do");
    let mut app = open(&source);
    app.advance(1000).expect("advance");
    assert!(sent(&mut app).is_some());
    let middle = Point { x: 180.0, y: 200.0 };
    app.touch(Touch::Down(middle)).expect("down");
    app.touch(Touch::Up(middle)).expect("up");
    assert!(app.next_change().is_some());
    app.advance(1000).expect("advance");
    assert!(sent(&mut app).is_none());
}

#[test]
fn touches_written_by_hand_are_removed() {
    let plain = read_frame(&view_of("ui.Rectangle():color('danger')")).expect("plain");
    let mut bytes = view_of("ui.Rectangle():color('danger'):opacity(1)");
    let opacity = [&[13], &1.0_f32.to_le_bytes()[..]].concat();
    let found = bytes.windows(5).position(|part| part == opacity);
    let touch = [&[14], &3_u32.to_le_bytes()[..]].concat();
    let at = found.expect("opacity");
    bytes.splice(at..at + 5, touch);
    assert_eq!(read_frame(&bytes).expect("frame").style, plain.style);
}

const SAMPLE: &str = include_str!("../../apps/walks.luau");
const TOGGLE: Point = Point { x: 180.0, y: 235.0 };

fn tap(app: &mut App, point: Point) {
    app.touch(Touch::Down(point)).expect("down");
    app.touch(Touch::Up(point)).expect("up");
    app.advance(1000).expect("advance");
}

fn data<'a>(requests: &'a [Request], kind: &str) -> Option<&'a [u8]> {
    let found = requests.iter().rfind(|request| request.kind == kind);
    found.map(|request| &request.data[..])
}

fn walk_is_on(requests: &[Request]) -> Option<bool> {
    let controls = Control::read_all(data(requests, "controls")?).expect("controls");
    let [control] = &controls[..] else {
        panic!("one control")
    };
    assert_eq!(
        (control.name.as_str(), control.title.as_str()),
        ("outside", "Walk")
    );
    control.is_on
}

fn cards(requests: &[Request]) -> Vec<(&'static str, usize)> {
    let cards = Widget::read_live(data(requests, "live").expect("live")).expect("cards");
    let faces = cards[0].faces.iter();
    faces
        .map(|face| (face.extent.name(), face.moments.len()))
        .collect()
}

#[test]
fn live_cards_and_quick_controls_follow_the_app() {
    let mut app = open(SAMPLE);
    app.advance(1000).expect("advance");
    let first = app.take_requests();
    assert_eq!(walk_is_on(&first), Some(false));
    assert_eq!(cards(&first), [("compact", 0), ("expanded", 0)]);
    tap(&mut app, TOGGLE);
    let outside = app.take_requests();
    assert_eq!(walk_is_on(&outside), Some(true));
    assert_eq!(cards(&outside), [("compact", 1), ("expanded", 1)]);
    app.use_control("outside").expect("control");
    app.use_control("no such control").expect("nothing");
    app.advance(1000).expect("advance");
    let back = app.take_requests();
    assert_eq!(walk_is_on(&back), Some(false));
    assert_eq!(cards(&back), [("compact", 0), ("expanded", 0)]);
}

#[test]
fn a_link_reaches_the_app() {
    let mut app = open(SAMPLE);
    app.open_link("something else").expect("link");
    app.advance(1000).expect("advance");
    assert_eq!(walk_is_on(&app.take_requests()), Some(false));
    app.open_link("walk").expect("link");
    app.advance(1000).expect("advance");
    assert_eq!(walk_is_on(&app.take_requests()), Some(true));
    open(WALKS).open_link("walk").expect("nobody listens");
}

#[test]
fn live_cards_and_widgets_are_never_mixed_up() {
    let mut app = open(SAMPLE);
    app.advance(1000).expect("advance");
    let requests = app.take_requests();
    let (widgets, live) = (data(&requests, "widgets"), data(&requests, "live"));
    assert!(widgets.and_then(Widget::read_all).is_some());
    assert!(widgets.and_then(Widget::read_live).is_none());
    assert!(live.and_then(Widget::read_all).is_none());
}

#[test]
fn a_quick_control_needs_a_known_icon() {
    let mut app = open(&SAMPLE.replace("icon = \"heart\"", "icon = \"bank\""));
    app.advance(1000).expect("advance");
    assert_eq!(data(&app.take_requests(), "controls"), Some(&[][..]));
    assert!(app.take_log().contains("quick controls need icons"));
}

#[test]
fn the_gallery_shows_widgets_and_live_cards() {
    let mut app = open(SAMPLE);
    app.advance(1000).expect("advance");
    tap(&mut app, TOGGLE);
    let tall = Size {
        height: 900.0,
        ..SIZE
    };
    let tall = Screen::new(tall, 2.0, Theme::Light);
    let gallery = gallery::open(&mut app, tall, 0).expect("gallery");
    let words: Vec<_> = gallery
        .spoken()
        .into_iter()
        .map(|item| item.label)
        .collect();
    let titles = words.iter().filter(|label| label.contains(", "));
    assert_eq!(titles.count(), 4);
    for wanted in [
        "Next walk, small",
        "Next walk, medium",
        "Outside now, compact",
        "Walking",
    ] {
        assert!(
            words.iter().any(|label| label == wanted),
            "{wanted}: {words:?}"
        );
    }
}
