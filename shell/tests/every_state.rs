use std::collections::{HashMap, HashSet};
use std::thread;

use choscormobile_shell::{
    AppId, Area, Attempt, Edges, Effect, FREE_TRIES, Guard, Key, Light, Outcome, Phase, Request,
    Shell, Slot, Surface, Touch, View, WAIT_FOR_ANSWER,
};

const SLOTS: usize = 2;
const INSTALLED: u32 = 3;
const FINGERS: u8 = 2;
const EDGES: Edges = Edges::new(100, 200, 10, 10);
const WINDOW: (i32, i32) = (50, 100);
const STRIP: (i32, i32) = (50, 195);
const PLACES: [(i32, i32); 4] = [WINDOW, STRIP, (50, 5), (95, 195)];
const SURFACES: [Surface; 3] = [Surface::Home, Surface::App(Slot(0)), Surface::App(Slot(1))];

type Small = Shell<SLOTS>;
type Held = HashSet<(Surface, u8)>;

#[derive(Clone, Copy, Debug)]
enum Input {
    Touch(Touch),
    Request(Surface, Request),
    Stopped(Surface),
    Answered(Surface),
    TookEvent(Surface),
    Drew(Surface),
    Wait(u32),
    Lock,
    Unlock,
    GoBack(Slot, bool),
    Darken,
    Wake,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct World {
    shell: Small,
    held: Vec<(u8, u8)>,
    live: [Option<AppId>; SLOTS],
    home_runs: bool,
}

const fn touch(finger: u8, phase: Phase, (x, y): (i32, i32)) -> Input {
    Input::Touch(Touch {
        finger,
        phase,
        x,
        y,
    })
}

fn every_input() -> Vec<Input> {
    let mut inputs = Vec::new();
    for finger in 0..FINGERS {
        for phase in [Phase::Down, Phase::Move, Phase::Up, Phase::Cancel] {
            inputs.extend(PLACES.map(|place| touch(finger, phase, place)));
        }
    }
    for (surface, are_dark) in [
        (SURFACES[0], true),
        (SURFACES[1], true),
        (SURFACES[1], false),
    ] {
        inputs.push(Input::Request(surface, Request::DarkBars(are_dark)));
    }
    for surface in SURFACES {
        for app in (0..INSTALLED).map(AppId) {
            inputs.push(Input::Request(surface, Request::Open(app)));
            inputs.push(Input::Request(surface, Request::Close(app)));
        }
        inputs.push(Input::Request(surface, Request::Pick(AppId(0))));
        inputs.push(Input::Request(surface, Request::EndPick));
        inputs.push(Input::Request(surface, Request::MakeRoom));
        inputs.push(Input::Request(surface, Request::GoHome));
        inputs.push(Input::Request(surface, Request::Dismiss));
        inputs.push(Input::Stopped(surface));
        inputs.push(Input::Answered(surface));
        inputs.push(Input::TookEvent(surface));
        inputs.push(Input::Drew(surface));
    }
    inputs.extend([
        Input::Wait(WAIT_FOR_ANSWER),
        Input::Lock,
        Input::Unlock,
        Input::GoBack(Slot(0), true),
        Input::GoBack(Slot(0), false),
        Input::GoBack(Slot(1), true),
        Input::Darken,
        Input::Wake,
    ]);
    inputs
}

fn apply(shell: &mut Small, input: Input) -> Vec<Effect> {
    let mut effects = Vec::new();
    let mut effect = |effect| effects.push(effect);
    match input {
        Input::Touch(touch) => shell.touch(touch, &mut effect),
        Input::Request(from, request) => {
            let before = shell.clone();
            let is_allowed = shell.request(from, request, &mut effect);
            let is_picker = matches!(from, Surface::App(slot) if before.picks_for(slot).is_some());
            let may_ask = match request {
                Request::Pick(_) => {
                    let is_wanted = matches!(from, Surface::App(slot) if before.was_tapped(slot));
                    is_wanted && !is_picker
                }
                Request::EndPick => is_picker,
                Request::MakeRoom => from != Surface::Home,
                _ => from == Surface::Home,
            };
            if matches!(request, Request::MakeRoom) {
                assert_eq!(shell.view(), before.view(), "the app that needs room stays");
                let running = |shell: &Small| shell.recent().count();
                assert_eq!(running(&before) - running(shell), usize::from(is_allowed));
            }
            if let Request::DarkBars(are_dark) = request {
                let is_running =
                    matches!(from, Surface::App(slot) if before.app_in(slot).is_some());
                assert_eq!(is_allowed, is_running, "an app turns only its own bars");
                let is_seen = is_allowed && before.in_front() == from;
                let expected = if is_seen {
                    are_dark
                } else {
                    before.has_dark_bars()
                };
                assert_eq!(shell.has_dark_bars(), expected);
                assert_eq!(shell.view(), before.view());
            } else if before.is_locked() || !may_ask || before.in_front() != from {
                assert!(
                    !is_allowed,
                    "only what is in front on an unlocked phone may ask, and each for its own"
                );
                assert_eq!(*shell, before, "a refused request changes nothing");
            }
        }
        Input::Stopped(surface) => shell.stopped(surface, &mut effect),
        Input::Answered(surface) => shell.answered(surface),
        Input::TookEvent(surface) => shell.took_event(surface),
        Input::Drew(surface) => shell.drew(surface, EDGES.window, &mut effect),
        Input::Wait(time) => shell.advance(time, &mut effect),
        Input::Lock => shell.lock(&mut effect),
        Input::Unlock => shell.unlock(&mut effect),
        Input::GoBack(slot, is_wanted) => shell.go_back(slot, is_wanted, &mut effect),
        Input::Darken => shell.darken(&mut effect),
        Input::Wake => shell.wake(&mut effect),
    }
    effects
}

const fn number(surface: Surface) -> u8 {
    match surface {
        Surface::Home => 0,
        Surface::App(slot) => slot.0 + 1,
    }
}

fn step(before: &World, input: Input) -> World {
    let mut after = before.clone();
    let mut held: Held = before
        .held
        .iter()
        .map(|(surface, finger)| (SURFACES[usize::from(*surface)], *finger))
        .collect();
    if let Input::Stopped(surface) = input {
        held.retain(|(holder, _)| *holder != surface);
        match surface {
            Surface::Home => after.home_runs = false,
            Surface::App(slot) => after.live[usize::from(slot.0)] = None,
        }
    }
    let front = before.shell.in_front();
    let effects = apply(&mut after.shell, input);
    for effect in &effects {
        match *effect {
            Effect::Start(slot, app) => {
                let place = &mut after.live[usize::from(slot.0)];
                assert_eq!(*place, None, "a slot is started only when empty");
                let was_asked = matches!(
                    input,
                    Input::Request(Surface::Home, Request::Open(wanted)) if wanted == app
                );
                assert!(was_asked, "only the home screen starts apps");
                *place = Some(app);
            }
            Effect::StartPicker(slot, app) => {
                let place = &mut after.live[usize::from(slot.0)];
                assert_eq!(*place, None, "a slot is started only when empty");
                let asker = after.shell.picks_for(slot).map(Surface::App);
                assert_eq!(asker, Some(front), "only the app in front asks to pick");
                assert!(matches!(input, Input::Request(from, Request::Pick(wanted))
                    if from == front && wanted == app));
                *place = Some(app);
            }
            Effect::PickEnded(asker) => {
                let Surface::App(picker) = front else {
                    panic!("a picker is in front until it ends");
                };
                assert_eq!(before.shell.picks_for(picker), Some(asker));
                assert!(after.live[usize::from(asker.0)].is_some());
            }
            Effect::Stop(slot) => {
                let stopped = after.live[usize::from(slot.0)].take();
                assert!(stopped.is_some(), "only a running app is stopped");
                held.retain(|(holder, _)| *holder != Surface::App(slot));
            }
            Effect::Pause(surface) | Effect::Resume(surface) => {
                let runs = match surface {
                    Surface::Home => after.home_runs,
                    Surface::App(slot) => after.live[usize::from(slot.0)].is_some(),
                };
                assert!(runs, "a stopped program is not told to rest or go on");
            }
            Effect::Touch(surface, touch) => check_touch(&after, &mut held, surface, touch, front),
            Effect::StopHome => {
                assert!(after.home_runs);
                after.home_runs = false;
                held.retain(|(holder, _)| *holder != Surface::Home);
            }
            Effect::StartHome => {
                assert!(!after.home_runs);
                after.home_runs = true;
            }
            Effect::Draw(area) => assert_eq!(area, area.intersect(&EDGES.screen)),
            Effect::Report => {}
        }
    }
    check_valid(before, input, &after, &held, &effects);
    after.held = held
        .iter()
        .map(|(surface, finger)| (number(*surface), *finger))
        .collect();
    after.held.sort_unstable();
    after
}

fn check_touch(world: &World, held: &mut Held, surface: Surface, touch: Touch, front: Surface) {
    let (runs, origin) = match surface {
        Surface::App(slot) => (world.live[usize::from(slot.0)].is_some(), EDGES.window),
        Surface::Home => (world.home_runs, EDGES.screen),
    };
    assert!(runs, "a stopped program gets no touches");
    assert_eq!(surface, front, "only what was in front gets touches");
    let (x, y) = (touch.x + origin.left, touch.y + origin.top);
    assert!(
        EDGES.window.contains(x, y),
        "no program learns about touches on the bar or the strip"
    );
    let key = (surface, touch.finger);
    match touch.phase {
        Phase::Down => assert!(held.insert(key), "a finger goes down once"),
        Phase::Move => assert!(held.contains(&key), "only a held finger moves"),
        Phase::Up | Phase::Cancel => assert!(held.remove(&key), "only a held finger lifts"),
    }
}

fn check_valid(before: &World, input: Input, after: &World, held: &Held, effects: &[Effect]) {
    let shell = &after.shell;
    for (slot, app) in (0..).map(Slot).zip(after.live) {
        assert_eq!(shell.app_in(slot), app);
    }
    let front = shell.in_front();
    assert!(
        held.iter().all(|(surface, _)| *surface == front),
        "no finger stays with an app that is out of view"
    );
    if matches!(input, Input::Darken) {
        assert!(held.is_empty(), "no finger stays down on a dark screen");
    }
    if let View::App(slot) = shell.view() {
        let latest = shell.recent().next().map(|(slot, _)| slot);
        let expected = shell.picks_for(slot).unwrap_or(slot);
        assert_eq!(
            latest,
            Some(expected),
            "the shown app runs and is the latest"
        );
    }
    check_return(before, input, shell);
    check_taps(before, input, after, effects);
    if shell.is_locked() {
        assert_eq!(shell.view(), View::Home, "a locked phone shows no app");
        assert_eq!(shell.motion(), None, "a locked phone shows no app");
    }
    let picks = |place: &Slot| shell.picks_for(*place).is_some();
    let pickers: Vec<Slot> = (0..).map(Slot).take(SLOTS).filter(picks).collect();
    for picker in &pickers {
        assert_eq!(front, Surface::App(*picker), "a picker lives only in front");
    }
    let asker = match before.shell.in_front() {
        Surface::App(slot) => before.shell.picks_for(slot),
        Surface::Home => None,
    };
    if let Some(asker) = asker.filter(|_| pickers.is_empty()) {
        let is_told = effects.contains(&Effect::PickEnded(asker));
        assert!(
            is_told || after.live[usize::from(asker.0)].is_none(),
            "an app that asked hears when picking ends"
        );
    }
    let live = after.live.iter().flatten().count() - pickers.len();
    let recent: HashSet<_> = shell.recent().map(|(slot, _)| slot).collect();
    assert_eq!(recent.len(), live, "every running app is in the switcher");
    assert_eq!(shell.recent().count(), live, "no app is listed twice");
    let apps: HashSet<_> = shell.recent().map(|(_, app)| app).collect();
    assert_eq!(apps.len(), live, "no app runs twice");
    if shell.view() != before.shell.view() {
        assert!(effects.contains(&Effect::Report));
        assert!(effects.contains(&Effect::Draw(EDGES.screen)));
    }
}

fn check_taps(before: &World, input: Input, after: &World, effects: &[Effect]) {
    for slot in (0..).map(Slot).take(SLOTS) {
        let surface = Surface::App(slot);
        let is_tap = effects.iter().any(|effect| {
            matches!(effect, Effect::Touch(to, touch) if *to == surface && touch.phase == Phase::Up)
        });
        let was_tapped = before.shell.was_tapped(slot);
        if after.shell.was_tapped(slot) {
            assert!(was_tapped || is_tap, "only the person's tap counts");
            assert_eq!(after.shell.in_front(), surface, "a tap is not kept");
        } else {
            assert!(!is_tap || after.live[usize::from(slot.0)].is_none());
        }
    }
    if let Input::Request(Surface::App(slot), Request::Pick(_)) = input {
        let is_picking = after.shell.view() != before.shell.view();
        assert!(!is_picking || before.shell.was_tapped(slot));
    }
}

fn check_return(before: &World, input: Input, shell: &Small) {
    let returns_to = shell.returns_to();
    if let Some(slot) = returns_to {
        assert!(
            shell.app_in(slot).is_some(),
            "only a running app comes back"
        );
        assert!(shell.picks_for(slot).is_none(), "a picker never comes back");
        assert_eq!(shell.view(), View::Home);
    }
    let was = before.shell.returns_to();
    if matches!(input, Input::Lock) {
        let expected = match before.shell.view() {
            View::App(slot) => Some(before.shell.picks_for(slot).unwrap_or(slot)),
            _ => was,
        };
        assert_eq!(returns_to, expected, "the app that was open is remembered");
    } else {
        assert!(returns_to.is_none() || returns_to == was);
    }
    if let Input::GoBack(slot, is_wanted) = input {
        let may = is_wanted
            && was == Some(slot)
            && !before.shell.is_locked()
            && before.shell.trouble().is_none();
        let expected = if may {
            View::App(slot)
        } else {
            before.shell.view()
        };
        assert_eq!(shell.view(), expected);
    }
}

fn check_going_home_works(shell: &Small) {
    for finger in 0..=FINGERS {
        let mut shell = shell.clone();
        apply(&mut shell, touch(finger, Phase::Down, STRIP));
        apply(&mut shell, touch(finger, Phase::Up, STRIP));
        assert_eq!(shell.view(), View::Home, "a tap on the strip goes home");
    }
}

fn check_picture(shell: &Small) {
    const BLANK: u32 = 9;
    let source = |surface, _, _| match surface {
        Surface::Home => 0,
        Surface::App(slot) => 0x0101_0101 * (u32::from(slot.0) + 1),
    };
    let mut pictures = HashMap::new();
    shell.compose(EDGES.screen, BLANK, source, |x, y, color| {
        pictures.insert((x, y), color);
    });
    assert_eq!(pictures.len(), 20_000, "every pixel is drawn");
    let is_settled = shell.motion().is_none();
    for ((x, y), color) in pictures {
        if !EDGES.window.contains(x, y) {
            assert_eq!(color, 0, "an app never covers the bar or the strip");
        } else if is_settled {
            match shell.view() {
                View::App(slot) => {
                    let own = source(Surface::App(slot), x, y);
                    assert!(color == own || color == BLANK);
                }
                View::Home => assert_eq!(color, 0, "nothing covers the home screen"),
                View::Switcher => {
                    let in_card = shell.cards().any(|(_, _, card)| card.contains(x, y));
                    assert!(in_card || color == 0, "an app stays inside its card");
                }
            }
        }
    }
}

fn successors(worlds: &[World], inputs: &[Input], seen: &HashSet<World>) -> HashSet<World> {
    let mut found = HashSet::new();
    for world in worlds {
        check_going_home_works(&world.shell);
        for input in inputs {
            let next = step(world, *input);
            if !seen.contains(&next) {
                found.insert(next);
            }
        }
    }
    found
}

#[test]
fn every_reachable_state_is_safe_and_can_go_home() {
    let inputs = every_input();
    let start = World {
        shell: Small::new(EDGES),
        held: Vec::new(),
        live: [None; SLOTS],
        home_runs: true,
    };
    let mut seen = HashSet::from([start.clone()]);
    let mut pictured = HashSet::new();
    let mut newest = vec![start];
    let helpers = thread::available_parallelism().map_or(1, usize::from);
    while !newest.is_empty() {
        for world in &newest {
            let cards: Vec<_> = world.shell.cards().collect();
            let picture = (world.shell.view(), cards, world.shell.motion().copied());
            if pictured.insert(picture) {
                check_picture(&world.shell);
            }
        }
        let share = newest.len().div_ceil(helpers);
        let found: Vec<HashSet<World>> = thread::scope(|scope| {
            let working: Vec<_> = newest
                .chunks(share)
                .map(|worlds| scope.spawn(|| successors(worlds, &inputs, &seen)))
                .collect();
            working
                .into_iter()
                .map(|helper| helper.join().expect("every check holds"))
                .collect()
        });
        newest.clear();
        for world in found.into_iter().flatten() {
            if seen.insert(world.clone()) {
                newest.push(world);
            }
        }
        assert!(seen.len() < 4_000_000, "too many states to check");
    }
    println!("{} states, {} pictures", seen.len(), pictured.len());
    assert!(seen.len() > 1000, "the search stopped early");
}

#[test]
fn a_frozen_app_is_stopped_in_time_and_an_idle_one_stays() {
    let mut shell = Small::new(EDGES);
    let app = Surface::App(Slot(0));
    let open = Input::Request(Surface::Home, Request::Open(AppId(1)));
    apply(&mut shell, open);
    apply(&mut shell, Input::Answered(app));
    apply(&mut shell, Input::Wait(WAIT_FOR_ANSWER * 2));
    assert_eq!(shell.in_front(), app);
    apply(&mut shell, touch(0, Phase::Down, WINDOW));
    apply(&mut shell, Input::Wait(WAIT_FOR_ANSWER - 1));
    apply(&mut shell, touch(0, Phase::Move, WINDOW));
    assert_eq!(shell.in_front(), app);
    apply(&mut shell, Input::TookEvent(app));
    apply(&mut shell, Input::Wait(WAIT_FOR_ANSWER - 1));
    assert_eq!(shell.in_front(), app, "a slow app that answers stays");
    let effects = apply(&mut shell, Input::Wait(1));
    assert!(effects.contains(&Effect::Stop(Slot(0))));
    assert_eq!(shell.view(), View::Home);
}

#[test]
fn cards_do_not_overlap_or_leave_the_window() {
    for (width, height) in [(360, 640), (720, 1600), (1080, 2400)] {
        let edges = Edges::new(width, height, height / 25, height / 33);
        let cards: [Area; 6] = core::array::from_fn(|place| edges.card(place, 6));
        for (place, card) in cards.iter().enumerate() {
            assert!(!card.is_empty());
            assert_eq!(card.intersect(&edges.window), *card);
            for other in &cards[place + 1..] {
                assert!(card.intersect(other).is_empty());
            }
        }
    }
}

#[test]
fn only_a_checked_passcode_opens_the_phone() {
    let outcomes = [
        Outcome::Missing,
        Outcome::Closed,
        Outcome::Opened,
        Outcome::Wrong,
        Outcome::Failed,
    ];
    let mut seen = HashSet::from([Guard::NEW]);
    let mut newest = vec![Guard::NEW];
    while let Some(guard) = newest.pop() {
        let mut found = Vec::new();
        for outcome in outcomes {
            let mut next = guard;
            next.learn(outcome);
            let was_checked = guard.key() == Key::Checking && outcome == Outcome::Opened;
            assert!(!next.is_open() || guard.is_open() || was_checked);
            assert!(!next.has_opened_store() || guard.has_opened_store() || was_checked);
            found.push(next);
        }
        for wrong in 0..=FREE_TRIES + 1 {
            let mut next = guard;
            next.recall(wrong);
            assert_eq!(next.key(), guard.key());
            assert!(next.wrong_tries() >= guard.wrong_tries());
            assert!(next.rests() >= guard.rests());
            found.push(next);
        }
        let mut next = guard;
        let attempt = next.attempt();
        if guard.key() != Key::Missing && guard.rests() > 0 {
            assert_eq!(attempt, None, "a resting phone takes no passcode");
        }
        if attempt == Some(Attempt::Create) {
            assert_eq!(
                guard.key(),
                Key::Missing,
                "only a new phone gets a passcode"
            );
        }
        if attempt == Some(Attempt::Renew) {
            assert_eq!(guard.key(), Key::Renewing, "the old passcode comes first");
        }
        found.push(next);
        let mut next = guard;
        assert_eq!(next.renew(), guard.key() == Key::Open);
        assert!(next == guard || next.key() == Key::Closed && next.will_renew());
        found.push(next);
        let mut next = guard;
        assert_eq!(next.keep_passcode(), guard.key() == Key::Renewing);
        assert!(next == guard || next.is_open());
        found.push(next);
        let mut next = guard;
        next.close();
        assert!(!next.is_open() && !next.has_opened_store() && !next.will_renew());
        found.push(next);
        let mut next = guard;
        next.advance(u32::MAX);
        assert_eq!(next.key(), guard.key());
        found.push(next);
        for next in found {
            if next.wrong_tries() <= FREE_TRIES * 3 && seen.insert(next) {
                newest.push(next);
            }
        }
    }
    println!("{} states of the lock", seen.len());
    assert!(seen.len() > 100, "the search stopped early");
}

#[test]
fn the_screen_lights_up_only_after_home_drew_what_it_was_told() {
    let wait = 30_000;
    let mut light = Light::On { left: wait };
    assert!(!light.advance(wait - 1));
    light.touched(wait);
    assert!(!light.advance(wait - 1));
    assert!(light.advance(1), "nobody touched it for long enough");
    light.darken();
    light.touched(wait);
    assert!(!light.home_answered(wait));
    assert!(!light.advance(u32::MAX));
    assert_eq!(light, Light::Off, "only waking ends the darkness");
    assert_eq!(light.next_change(), None, "a dark screen waits for nothing");
    assert!(light.wake());
    assert!(!light.wake(), "a phone that wakes is not woken again");
    for _ in 0..3 {
        assert!(light.home_answered(wait) && !light.is_on());
        light.home_has_news();
    }
    assert!(light.home_answered(wait) && !light.is_on());
    assert!(light.home_answered(wait) && light.is_on());
    assert!(!light.home_answered(wait));
    assert!(!light.wake(), "a lit phone needs no waking");
}

#[test]
fn guessing_gets_slower() {
    let mut guard = Guard::NEW;
    guard.learn(Outcome::Closed);
    let mut waited = 0_u64;
    for _ in 0..20 {
        guard.advance(guard.rests());
        assert_eq!(guard.attempt(), Some(Attempt::Unlock));
        guard.learn(Outcome::Wrong);
        waited += u64::from(guard.rests());
    }
    let hour = 3_600_000;
    assert_eq!(guard.rests(), hour);
    assert!(waited > 9 * u64::from(hour), "20 guesses took {waited} ms");
    let mut restarted = Guard::NEW;
    restarted.learn(Outcome::Closed);
    restarted.recall(guard.wrong_tries());
    assert_eq!(restarted.rests(), hour);
    assert_eq!(restarted.attempt(), None);
}
