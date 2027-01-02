mod common;

use choscormobile_shell::{
    Alarms, AppId, Edges, Guard, NewTexts, Report, Request, Shell, Slot, Surface,
};
use common::tap_and_pick;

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
    tap_and_pick(&mut shell, second, CLOCK);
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

const NOW: u64 = 1_798_000_000_123;

fn restarted(words: &[u64; 2], now: u64) -> Alarms<2> {
    let mut alarms = Alarms::<2>::NONE;
    for (place, word) in words.iter().enumerate() {
        alarms.restore(place, *word, now);
    }
    alarms
}

#[test]
fn an_alarm_rings_at_its_time_after_a_restart() {
    let shell = shell_with(&[CLOCK]);
    let mut alarms = Alarms::<2>::NONE;
    assert_eq!(alarms.to_words(NOW), [0; 2]);
    alarms.set(&shell, FIRST, Some(60_000));
    let words = alarms.to_words(NOW);
    alarms.advance(20_000);
    assert_eq!(alarms.to_words(NOW + 20_500), words, "its time stays");
    let mut later = restarted(&words, NOW + 50_000);
    assert_eq!(later.next_change(), Some(10_877), "up to a second late");
    assert_eq!(later.to_words(NOW + 50_000), words);
    assert!(later.advance(10_877));
    assert_eq!(ringing(&later), [CLOCK]);
}

#[test]
fn an_alarm_that_was_missed_or_still_rings_goes_on_until_it_is_silenced() {
    let shell = shell_with(&[CLOCK]);
    let mut alarms = Alarms::<2>::NONE;
    alarms.set(&shell, FIRST, Some(1000));
    let words = alarms.to_words(NOW);
    let mut missed = restarted(&words, NOW + 3_600_000);
    assert!(missed.advance(1));
    assert_eq!(ringing(&missed), [CLOCK]);
    assert_eq!(missed.to_words(NOW + 3_600_001), words);
    missed.silence(CLOCK);
    assert_eq!(missed.to_words(NOW + 3_600_002), [0; 2]);
}

#[test]
fn damaged_words_never_ring_twice_for_an_app_or_crash() {
    let word = (1 << 40) | (NOW / 1000 + 5);
    let alarms = restarted(&[word, word], NOW);
    assert_eq!(alarms.ringing().count(), 0);
    let count = |mut alarms: Alarms<2>| {
        alarms.advance(u32::MAX);
        ringing(&alarms).len()
    };
    assert_eq!(count(alarms), 1, "one alarm for each app");
    assert_eq!(count(restarted(&[1 << 40, 0], NOW)), 0, "no time");
    for word in [u64::MAX, 1, (1 << 40) - 1, 1 << 63 | 1] {
        let mut alarms = restarted(&[word, 0], NOW);
        assert_eq!(alarms.to_words(NOW), [word, 0]);
        alarms.restore(2, word, NOW);
        alarms.restore(usize::MAX, word, u64::MAX);
        assert!(count(alarms) <= 1);
    }
}
