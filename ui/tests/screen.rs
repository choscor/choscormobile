use choscormobile_ui::{
    Align, Axis, Color, Curve, Event, Insets, Key, Kind, PixelRect, Point, Pose, Press, Screen,
    Size, Theme, Timing, Touch, TouchUse, Transition, View, decode,
};

const SIZE: Size = Size {
    width: 100.0,
    height: 100.0,
};

fn text(words: &str) -> View {
    View::new(Kind::Text(words.into()), Vec::new())
}

fn block(width: f32, height: f32, color: Color) -> View {
    let mut view = View::new(Kind::Spacer, Vec::new());
    view.style.width = Some(width);
    view.style.height = Some(height);
    view.style.background = Some(color);
    view.style.grow = None;
    View::new(Kind::Stack, vec![view])
}

fn draw(view: View) -> Screen {
    let mut screen = Screen::new(SIZE, 1.0, Theme::Light);
    screen.show(view);
    screen
}

fn area_of(screen: &Screen, color: Color) -> PixelRect {
    let wanted = color.resolve(Theme::Light);
    let wanted = u32::from_be_bytes([0xFF, wanted.red, wanted.green, wanted.blue]);
    let mut area = PixelRect::default();
    for (row, line) in (0..).zip(screen.canvas().pixels().chunks(100)) {
        for (column, &pixel) in (0..).zip(line) {
            if pixel == wanted {
                let dot = PixelRect {
                    left: column,
                    top: row,
                    right: column + 1,
                    bottom: row + 1,
                };
                area = area.union(dot);
            }
        }
    }
    area
}

const fn rect(left: i32, top: i32, right: i32, bottom: i32) -> PixelRect {
    PixelRect {
        left,
        top,
        right,
        bottom,
    }
}

#[test]
fn columns_stack_with_gaps_and_center() {
    let mut column = View::new(
        Kind::Column,
        vec![
            block(20.0, 10.0, Color::Accent),
            block(40.0, 10.0, Color::Danger),
        ],
    );
    column.style.gap = 20.0;
    let screen = draw(column);
    assert_eq!(area_of(&screen, Color::Accent), rect(40, 30, 60, 40));
    assert_eq!(area_of(&screen, Color::Danger), rect(30, 60, 70, 70));
}

#[test]
fn spacers_push_views_apart() {
    let mut row = View::new(
        Kind::Row,
        vec![
            block(10.0, 10.0, Color::Accent),
            View::new(Kind::Spacer, Vec::new()),
            block(10.0, 20.0, Color::Danger),
        ],
    );
    row.style.align = Align::Top;
    row.style.padding = Insets::all(5.0);
    let screen = draw(row);
    assert_eq!(area_of(&screen, Color::Accent), rect(5, 40, 15, 50));
    assert_eq!(area_of(&screen, Color::Danger), rect(85, 40, 95, 60));
}

#[test]
fn growing_views_share_the_room() {
    let grow = |share: f32, color: Color| {
        let mut view = View::new(Kind::Stack, Vec::new());
        view.style.grow = Some(share);
        view.style.height = Some(10.0);
        view.style.background = Some(color);
        view
    };
    let row = View::new(
        Kind::Row,
        vec![grow(1.0, Color::Accent), grow(3.0, Color::Danger)],
    );
    let screen = draw(row);
    assert_eq!(area_of(&screen, Color::Accent), rect(0, 45, 25, 55));
    assert_eq!(area_of(&screen, Color::Danger), rect(25, 45, 100, 55));
}

#[test]
fn disabled_views_ignore_touches() {
    let mut view = block(50.0, 50.0, Color::Accent);
    view.style.key = Some(Key(7));
    view.style.touch = TouchUse::TAPS;
    let middle = Point { x: 50.0, y: 50.0 };
    let mut screen = draw(view.clone());
    assert_eq!(screen.touch(Touch::Down(middle)), []);
    assert_eq!(
        screen.touch(Touch::Up(middle)),
        [Event::Tap(Key(7), 1, Point { x: 25.0, y: 25.0 })]
    );
    view.style.disabled = true;
    screen.show(View::new(Kind::Stack, vec![view]));
    screen.touch(Touch::Down(middle));
    assert_eq!(screen.touch(Touch::Up(middle)), []);
}

fn scroller() -> View {
    let mut rows = vec![block(100.0, 40.0, Color::Accent)];
    rows.extend((0..9).map(|_| block(100.0, 40.0, Color::Danger)));
    let mut scroll = View::new(Kind::Scroll(Axis::Down), rows);
    scroll.style.key = Some(Key(1));
    scroll
}

fn swipe(screen: &mut Screen, from: f32, to: f32, milliseconds: u32) {
    screen.touch(Touch::Down(Point { x: 50.0, y: from }));
    screen.advance(milliseconds);
    screen.touch(Touch::Move(Point { x: 50.0, y: to }));
    screen.touch(Touch::Up(Point { x: 50.0, y: to }));
}

#[test]
fn scrolling_follows_the_finger_and_stops_at_the_ends() {
    let mut screen = draw(scroller());
    assert_eq!(area_of(&screen, Color::Accent), rect(0, 0, 100, 40));
    swipe(&mut screen, 60.0, 90.0, 1000);
    assert_eq!(area_of(&screen, Color::Accent), rect(0, 0, 100, 40));
    screen.touch(Touch::Down(Point { x: 50.0, y: 60.0 }));
    screen.touch(Touch::Move(Point { x: 50.0, y: 35.0 }));
    screen.advance(1000);
    screen.touch(Touch::Up(Point { x: 50.0, y: 35.0 }));
    assert_eq!(area_of(&screen, Color::Accent), rect(0, 0, 100, 15));
    screen.show(scroller());
    assert_eq!(area_of(&screen, Color::Accent), rect(0, 0, 100, 15));
}

#[test]
fn a_quick_swipe_keeps_moving_then_stops() {
    let mut screen = draw(scroller());
    swipe(&mut screen, 60.0, 40.0, 16);
    assert!(screen.is_moving());
    let mut frames = 0;
    while screen.is_moving() {
        screen.advance(16);
        frames += 1;
        assert!(frames < 1000);
    }
    assert!(frames > 5);
    assert_eq!(area_of(&screen, Color::Accent), PixelRect::default());
    screen.advance(u32::MAX);
}

#[test]
fn scrolling_cancels_the_press_underneath() {
    let mut scroll = scroller();
    scroll.children[1].style.key = Some(Key(2));
    scroll.children[1].style.touch = TouchUse::TAPS.and(TouchUse::PRESSES);
    let mut screen = draw(scroll);
    let start = Point { x: 50.0, y: 60.0 };
    assert_eq!(
        screen.touch(Touch::Down(start)),
        [Event::Press(Key(2), true)]
    );
    let moved = Point { x: 50.0, y: 40.0 };
    assert_eq!(
        screen.touch(Touch::Move(moved)),
        [Event::Press(Key(2), false)]
    );
    assert_eq!(screen.touch(Touch::Up(moved)), []);
}

#[test]
fn vietnamese_letters_are_drawn() {
    let blank = draw(text("")).canvas().pixels().to_vec();
    let missing = draw(text("\u{FFFF}")).canvas().pixels().to_vec();
    for letter in "aăâđêôơưạảãáàặẳẵắằậẩẫấầẹẻẽéèệểễếềịỉĩíìọỏõóòộổỗốồợởỡớờụủũúùựửữứừỵỷỹýỳ₫".chars()
    {
        let drawn = draw(text(&letter.to_string())).canvas().pixels().to_vec();
        assert!(drawn != blank && drawn != missing, "{letter}");
    }
}

#[test]
fn damaged_messages_never_crash() {
    let mut message = vec![1, 2, 2, 0, 0, 128, 65, 7, 0, 0, 0, 65, 5, 0, 0, 0];
    message.extend([
        4, 3, 0, 0, 0, b'a', b' ', b'b', 2, 8, 0, 1, 9, 0, 3, 0, 0, 0, 0,
    ]);
    message.extend([
        7, 2, 0, 0, 0, b'o', b'k', 0, 0, 0, 0, 0, 1, 4, 3, 2, 1, 1, 11, 1, 0, 0, 0, 0, 0, 0, 0,
    ]);
    message.extend([5, 2, 3, 0, 0, 200, 66, 6, 0, 3, 0, 0, 0, 0]);
    message.extend([6, 0, 1, 11, 2, 0, 0, 0, 1, 0, 0, 0]);
    message.extend([
        3, 6, 11, 3, 0, 0, 0, 14, 103, 1, 0, 0, 18, 0, 0, 0, 0, 128, 63,
    ]);
    message.extend([26, 0, 0, 128, 64, 0, 0, 0, 192, 27, 0, 0, 0, 64]);
    message.push(24);
    for value in [
        0.0, 1.0, 4.0, -4.0, 0.5, 0.0, 8.0, -1.0, 0.0, 0.0, 9.0, 2.0, 0.5, 0.0_f32,
    ] {
        message.extend(value.to_le_bytes());
    }
    message.extend([1, 0, 0, 30, 67, 0, 0, 200, 65]);
    message.extend([10, 0, 0, 0, 255, 255, 255, 255, 1, 2, 0, 0, 0]);
    message.extend([10, 4, 0, 0, 200, 66, 0, 0, 200, 66, 3, 0, 0, 0]);
    message.extend([0, 0, 0, 0, 0, 0, 0, 0, 0]);
    message.extend([
        2, 0, 0, 200, 66, 0, 0, 0, 0, 0, 0, 200, 66, 0, 0, 200, 66, 4,
    ]);
    message.extend([
        0, 0, 128, 64, 1, 2, 1, 0, 0, 64, 64, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 64, 63,
    ]);
    message.extend([
        2, 33, 0, 0, 160, 65, 30, 2, 0, 0, 0, 63, 0, 0, 0, 63, 0, 0, 0, 0,
    ]);
    message.extend([2, 0, 0, 0, 0, 0, 3, 0, 0, 128, 63, 3, 99, 4, 0, 0, 0, 0]);
    message.extend([11, 1, 0, 0, 160, 65, 4, 32, 1, 7, 0, 0, 0, 65, 6, 0, 7]);
    message.extend([
        31, 0, 12, 0, 0, 128, 64, 0, 0, 0, 0, 0, 0, 0, 64, 1, 0, 0, 0,
    ]);
    message.extend([10, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 128, 63, 0, 0, 0, 0, 0]);
    message.extend([8, 4, 0, 0, 0, b'b', b'a', b'c', b'k', 16]);
    message.extend([36, 0, 37, 0, 0, 0, 63, 1, 38, 1, 0, 39, 0, 0, 128, 63]);
    message.extend([
        40, 0, 0, 128, 191, 41, 1, 0, 0, 0, 0, 1, 9, 0, 0, 0, 0, 0, 0, 63,
    ]);
    message.extend([42, 1, 43, 1, 0, 0, 0, b'a']);
    message.extend([0; 16]);
    message.extend([1, 1, 0]);
    message.extend([44, 1, 46, 0, 0, 128, 63, 47, 0, 0, 128, 63, 48, 2]);
    message.extend([49, 0, 0, 0, 63, 50, 1, 51, 1, 52, 2, 0, 0, 0, 0]);
    decode(&message).expect("sound");

    let mut random = 0x9E37_79B9_7F4A_7C15_u64;
    let mut next = |limit: usize| {
        random ^= random << 13;
        random ^= random >> 7;
        random ^= random << 17;
        usize::try_from(random % u64::try_from(limit).expect("limit")).expect("index")
    };
    let mut accepted = 0;
    let mut screen = Screen::new(SIZE, 1.0, Theme::Light);
    for _ in 0..20_000 {
        let mut damaged = message.clone();
        for _ in 0..=next(3) {
            let place = next(damaged.len());
            damaged[place] = u8::try_from(next(256)).expect("byte");
        }
        damaged.truncate(damaged.len() - next(2) * next(4));
        if let Ok(view) = decode(&damaged) {
            accepted += 1;
            screen.show(view);
            let point = Point {
                x: 50.0,
                y: f32::from(u8::try_from(next(100)).expect("byte")),
            };
            screen.touch(Touch::Down(point));
            screen.touch(Touch::Second(Point { x: 10.0, y: 90.0 }));
            screen.advance(30);
            screen.touch(Touch::Up(point));
        }
    }
    assert!(accepted > 1_000, "{accepted}");
}

#[test]
fn hostile_messages_are_refused() {
    let deep: Vec<u8> = [1, 0, 1, 0, 0, 0].repeat(100_000);
    assert!(decode(&deep).is_err());
    assert!(decode(&[1, 0, 255, 255, 255, 255]).is_err());
    assert!(decode(&[4, 255, 255, 255, 255]).is_err());
    assert!(decode(&[5, 0, 0, 0, 0, 0, 1]).is_err());
    assert!(decode(&[5, 1, 11, 0, 0, 0, 128, 0, 0, 0, 0]).is_err());
}

#[test]
fn a_crowded_row_squeezes_its_longest_view_first() {
    let long = text("these words need more than one line");
    let mut mark = block(30.0, 10.0, Color::Danger);
    mark.style.background = Some(Color::Accent);
    let screen = draw(View::new(Kind::Row, vec![long, mark]));
    let area = area_of(&screen, Color::Danger);
    assert_eq!((area.width(), area.height()), (30, 10));
}

const STEADY: Curve = Curve::Bezier {
    points: [0.0, 0.0, 1.0, 1.0],
    milliseconds: 100,
};

fn placed(at: f32, curve: Option<Timing>) -> View {
    let mut row = View::new(
        Kind::Row,
        vec![
            block(at, 10.0, Color::Danger),
            block(10.0, 10.0, Color::Accent),
        ],
    );
    row.style.width = Some(100.0);
    row.style.align = Align::Leading;
    row.style.animate = curve;
    row
}

#[test]
fn moved_views_glide_to_their_new_place() {
    let mut screen = draw(placed(20.0, None));
    assert_eq!(area_of(&screen, Color::Accent), rect(20, 45, 30, 55));
    screen.show(placed(60.0, Some(STEADY.into())));
    assert!(screen.is_moving());
    assert_eq!(area_of(&screen, Color::Accent), rect(20, 45, 30, 55));
    screen.advance(50);
    assert_eq!(area_of(&screen, Color::Accent), rect(40, 45, 50, 55));
    screen.show(placed(60.0, None));
    assert_eq!(area_of(&screen, Color::Accent), rect(40, 45, 50, 55));
    screen.advance(50);
    assert!(!screen.is_moving());
    assert_eq!(area_of(&screen, Color::Accent), rect(60, 45, 70, 55));
}

#[test]
fn an_interrupted_glide_continues_from_where_it_is() {
    let mut screen = draw(placed(20.0, None));
    screen.show(placed(60.0, Some(STEADY.into())));
    screen.advance(50);
    screen.show(placed(20.0, Some(STEADY.into())));
    assert_eq!(area_of(&screen, Color::Accent), rect(40, 45, 50, 55));
    screen.advance(50);
    assert_eq!(area_of(&screen, Color::Accent), rect(30, 45, 40, 55));
}

#[test]
fn changes_without_a_curve_are_immediate() {
    let mut screen = draw(placed(20.0, None));
    screen.show(placed(60.0, None));
    assert!(!screen.is_moving());
    assert_eq!(area_of(&screen, Color::Accent), rect(60, 45, 70, 55));
}

const BELOW: Pose = Pose {
    share: Point { x: 0.0, y: 1.0 },
    ..Pose::STILL
};

fn drawer(open: bool) -> View {
    let mut children = vec![block(100.0, 100.0, Color::Danger)];
    if open {
        let mut panel = block(100.0, 40.0, Color::Accent);
        panel.style.transition = Some(Transition {
            enter: BELOW,
            leave: BELOW,
            timing: STEADY.into(),
        });
        children.push(panel);
    }
    let mut stack = View::new(Kind::Stack, children);
    stack.style.align = Align::Bottom;
    stack
}

#[test]
fn views_slide_in_and_out() {
    let mut screen = draw(drawer(false));
    screen.show(drawer(true));
    assert!(area_of(&screen, Color::Accent).is_empty());
    screen.advance(50);
    assert_eq!(area_of(&screen, Color::Accent), rect(0, 80, 100, 100));
    screen.advance(50);
    assert_eq!(area_of(&screen, Color::Accent), rect(0, 60, 100, 100));
    screen.show(drawer(false));
    assert_eq!(area_of(&screen, Color::Accent), rect(0, 60, 100, 100));
    screen.advance(75);
    assert_eq!(area_of(&screen, Color::Accent), rect(0, 90, 100, 100));
    screen.advance(25);
    assert!(area_of(&screen, Color::Accent).is_empty());
    assert!(!screen.is_moving());
}

#[test]
fn the_first_screen_does_not_slide_in() {
    let screen = draw(drawer(true));
    assert!(!screen.is_moving());
    assert_eq!(area_of(&screen, Color::Accent), rect(0, 60, 100, 100));
}

#[test]
fn springs_come_to_rest() {
    for (stiffness, damping) in [
        (1.0, 0.5),
        (158.0, 25.0),
        (40_000.0, 400.0),
        (40_000.0, 0.5),
    ] {
        let spring = Curve::Spring { stiffness, damping };
        let mut screen = draw(placed(20.0, None));
        screen.show(placed(60.0, Some(spring.into())));
        for _ in 0..100 {
            screen.advance(100);
        }
        assert!(!screen.is_moving());
        assert_eq!(area_of(&screen, Color::Accent), rect(60, 45, 70, 55));
    }
}

#[test]
fn shifted_and_scaled_views_are_touched_where_they_are_drawn() {
    let mut view = block(20.0, 20.0, Color::Accent);
    view.style.shift = Point { x: 20.0, y: 0.0 };
    view.style.zoom = 2.0;
    view.style.key = Some(Key(7));
    view.style.touch = TouchUse::TAPS;
    let mut screen = draw(view);
    assert_eq!(area_of(&screen, Color::Accent), rect(50, 30, 90, 70));
    let inside = Point { x: 85.0, y: 35.0 };
    screen.touch(Touch::Down(inside));
    assert!(screen.touch(Touch::Up(inside)).contains(&Event::Tap(
        Key(7),
        1,
        Point { x: 35.0, y: 5.0 }
    )));
    let outside = Point { x: 45.0, y: 50.0 };
    screen.touch(Touch::Down(outside));
    assert_eq!(screen.touch(Touch::Up(outside)), Vec::new());
}

#[test]
fn added_views_appear_where_they_will_stay() {
    let column = |wide: bool| {
        let mut children = vec![block(20.0, 10.0, Color::Accent)];
        if wide {
            let mut added = block(80.0, 10.0, Color::Danger);
            added.style.transition = Some(Transition {
                enter: Pose::STILL,
                leave: Pose::STILL,
                timing: STEADY.into(),
            });
            children.push(added);
        }
        let mut column = View::new(Kind::Column, children);
        column.style.animate = Some(STEADY.into());
        column
    };
    let mut screen = draw(column(false));
    screen.show(column(true));
    for _ in 0..4 {
        assert_eq!(area_of(&screen, Color::Danger), rect(10, 50, 90, 60));
        screen.advance(30);
    }
}

fn touchable(key: u32, uses: TouchUse, inside: View) -> View {
    let mut view = View::new(Kind::Stack, vec![inside]);
    view.style.key = Some(Key(key));
    view.style.touch = uses;
    view
}

const MIDDLE: Point = Point { x: 50.0, y: 50.0 };

#[test]
fn holding_still_is_a_long_press_and_not_a_tap() {
    let inner = touchable(1, TouchUse::TAPS, block(60.0, 60.0, Color::Accent));
    let mut screen = draw(touchable(2, TouchUse::HOLDS, inner));
    screen.touch(Touch::Down(MIDDLE));
    assert!(screen.is_moving());
    screen.advance(499);
    assert_eq!(screen.take_reports(), []);
    screen.advance(1);
    assert_eq!(screen.take_reports(), [Event::Hold(Key(2))]);
    assert_eq!(screen.touch(Touch::Up(MIDDLE)), []);
    screen.touch(Touch::Down(MIDDLE));
    screen.touch(Touch::Move(Point { x: 70.0, y: 50.0 }));
    screen.advance(1000);
    assert_eq!(screen.take_reports(), []);
}

#[test]
fn quick_taps_are_counted() {
    let mut screen = draw(touchable(
        1,
        TouchUse::TAPS,
        block(60.0, 60.0, Color::Accent),
    ));
    let mut tap = |pause| {
        screen.advance(pause);
        screen.touch(Touch::Down(MIDDLE));
        screen.touch(Touch::Up(MIDDLE))
    };
    for (pause, count) in [(0, 1), (200, 2), (200, 3), (400, 1)] {
        assert_eq!(
            tap(pause),
            [Event::Tap(Key(1), count, Point { x: 30.0, y: 30.0 })]
        );
    }
}

#[test]
fn a_sideways_slide_leaves_taps_and_scrolling_alone() {
    let inner = touchable(1, TouchUse::TAPS, block(100.0, 300.0, Color::Accent));
    let row = touchable(2, TouchUse::SLIDES_ACROSS, inner);
    let mut scroll = View::new(Kind::Scroll(Axis::Down), vec![row]);
    scroll.style.key = Some(Key(3));
    let mut screen = draw(scroll);
    screen.touch(Touch::Down(MIDDLE));
    assert_eq!(
        screen.touch(Touch::Up(MIDDLE)),
        [Event::Tap(Key(1), 1, MIDDLE)]
    );
    screen.touch(Touch::Down(MIDDLE));
    screen.advance(10);
    let events = screen.touch(Touch::Move(Point { x: 30.0, y: 52.0 }));
    let phases: Vec<_> = events
        .iter()
        .map(|event| match event {
            Event::Drag {
                key, phase, speed, ..
            } => (*key, *phase, speed.x),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(
        phases,
        [(Key(2), Press::Began, 0.0), (Key(2), Press::Moved, -1000.0)]
    );
    screen.touch(Touch::Up(Point { x: 30.0, y: 52.0 }));
    screen.touch(Touch::Down(MIDDLE));
    assert_eq!(screen.touch(Touch::Move(Point { x: 52.0, y: 20.0 })), []);
    screen.touch(Touch::Cancel);
}

#[test]
fn two_fingers_pinch() {
    let mut screen = draw(touchable(
        1,
        TouchUse::PINCHES,
        block(100.0, 100.0, Color::Accent),
    ));
    let second = Point { x: 60.0, y: 50.0 };
    let apart = Point { x: 70.0, y: 50.0 };
    screen.touch(Touch::Down(MIDDLE));
    let pinch = |phase, to| Event::Pinch {
        key: Key(1),
        phase,
        from: [MIDDLE, second],
        to: [MIDDLE, to],
    };
    assert_eq!(
        screen.touch(Touch::Second(second)),
        [pinch(Press::Began, second)]
    );
    assert_eq!(
        screen.touch(Touch::Second(apart)),
        [pinch(Press::Moved, apart)]
    );
    assert_eq!(screen.touch(Touch::SecondUp), [pinch(Press::Ended, apart)]);
    assert_eq!(screen.touch(Touch::Up(MIDDLE)), []);
}
