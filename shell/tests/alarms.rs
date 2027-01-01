use choscormobile_shell::{
    Alarms, AppId, Edges, Guard, NewTexts, Report, Request, Shell, Slot, Surface,
};

const EDGES: Edges = Edges::new(100, 200, 10, 10);
const CLOCK: AppId = AppId(1);
const NOTES: AppId = AppId(2);
const FIRST: Surface = Surface::App(Slot(0));

fn shell_with(apps: &[AppId]) -> Shell<3> {
    let mut shell = Shell::new(EDGES);
    for app in apps {
        home(&mut shell);
        assert!(shell.request(Surface::Home, Request::Open(*app), |_| {}));
    }
    shell
}

fn home(shell: &mut Shell<3>) {
    shell.lock(|_| {});
    shell.unlock(|_| {});
}

fn ringing(alarms: &Alarms<2>) -> Vec<AppId> {
    alarms.ringing().collect()
}

#[test]
fn an_alarm_rings_on_time_and_once() {
    let shell = shell_with(&[CLOCK]);
    let mut alarms = Alarms::<2>::NONE;
    assert!(alarms.set(&shell, FIRST, Some(1000)));
    assert_eq!(alarms.next_change(), Some(1000));
    assert!(!alarms.advance(999));
    assert_eq!(ringing(&alarms).len(), 0);
    assert!(alarms.advance(1));
    assert_eq!(ringing(&alarms), [CLOCK]);
    assert_eq!(alarms.next_change(), None);
    assert!(!alarms.advance(u32::MAX));
    alarms.silence(CLOCK);
    assert_eq!(ringing(&alarms).len(), 0);
}

#[test]
fn only_the_app_in_front_sets_an_alarm_and_only_its_own() {
    let mut shell = shell_with(&[CLOCK, NOTES]);
    let mut alarms = Alarms::<2>::NONE;
    let second = Surface::App(Slot(1));
    assert!(!alarms.set(&shell, FIRST, Some(1)), "in the background");
    assert!(!alarms.set(&shell, Surface::Home, Some(1)));
    assert!(!alarms.set(&shell, Surface::App(Slot(2)), Some(1)));
    assert!(alarms.set(&shell, second, Some(1)));
    alarms.advance(1);
    assert_eq!(ringing(&alarms), [NOTES]);
    shell.request(second, Request::Pick(CLOCK), |_| {});
    assert!(
        !alarms.set(&shell, Surface::App(Slot(2)), Some(1)),
        "a picker"
    );
    assert!(!alarms.set(&shell, second, Some(1)), "behind a picker");
    shell.lock(|_| {});
    assert!(!alarms.set(&shell, second, None), "locked");
    assert_eq!(ringing(&alarms), [NOTES]);
}

#[test]
fn an_app_has_one_alarm_and_the_places_are_limited() {
    let shells = [1, 2, 3].map(|app| shell_with(&[AppId(app)]));
    let mut alarms = Alarms::<2>::NONE;
    assert!(alarms.set(&shells[0], FIRST, Some(5)));
    assert!(alarms.set(&shells[0], FIRST, Some(9)));
    assert_eq!(alarms.next_change(), Some(9));
    assert!(alarms.set(&shells[1], FIRST, Some(0)));
    assert!(!alarms.set(&shells[2], FIRST, Some(1)), "full");
    assert!(alarms.set(&shells[0], FIRST, None));
    assert!(alarms.set(&shells[2], FIRST, Some(3)));
    alarms.forget(AppId(3));
    assert_eq!(alarms.next_change(), Some(1));
}

#[test]
fn opening_the_app_silences_only_an_alarm_that_rings() {
    let shell = shell_with(&[CLOCK]);
    let mut alarms = Alarms::<2>::NONE;
    alarms.set(&shell, FIRST, Some(1000));
    alarms.silence_seen(&shell);
    alarms.silence(CLOCK);
    assert!(alarms.advance(1000), "silencing early changes nothing");
    alarms.silence_seen(&shell_with(&[NOTES]));
    assert_eq!(ringing(&alarms), [CLOCK]);
    alarms.silence_seen(&shell);
    assert_eq!(ringing(&alarms).len(), 0);
}

#[test]
fn a_ringing_alarm_is_reported_locked_or_not() {
    let mut shell = shell_with(&[CLOCK]);
    let mut alarms = Alarms::<2>::NONE;
    alarms.set(&shell, FIRST, Some(1));
    let report = |shell: &Shell<3>, alarms: &Alarms<2>| {
        Report(shell, &Guard::WITHOUT_LOCK, alarms, &NewTexts::NONE).to_string()
    };
    assert!(!report(&shell, &alarms).contains("ring"));
    alarms.advance(1);
    home(&mut shell);
    assert!(report(&shell, &alarms).contains(" ring=1"));
    shell.lock(|_| {});
    assert!(report(&shell, &alarms).contains(" ring=1"));
}
