mod common;

use std::collections::HashSet;

use choscormobile_shell::{
    AppId, CONTACTS, Colors, Edges, Preferences, Request, SCREEN_TIMES, SETTINGS, Shell, Slot,
    Surface, TEXT_SIZES,
};
use common::tap_and_pick;

const FLAGS: [&str; 4] = [
    "boldText",
    "moreContrast",
    "reduceMotion",
    "reduceTransparency",
];

fn every_choice() -> Vec<Preferences> {
    let mut all = vec![Preferences::NEW];
    let sizes = TEXT_SIZES.map(|size| size.to_string());
    let times = SCREEN_TIMES.map(|time| time.to_string());
    let choices = [
        ("language", vec!["en", "vi"]),
        ("colors", vec!["light", "dark", "automatic"]),
        ("textSize", sizes.iter().map(String::as_str).collect()),
        ("screenOffAfter", times.iter().map(String::as_str).collect()),
    ];
    let flags = FLAGS.map(|flag| (flag, vec!["false", "true"]));
    for (name, values) in choices.into_iter().chain(flags) {
        all = all
            .iter()
            .flat_map(|before| values.iter().map(|value| before.with(name, value).unwrap()))
            .collect();
    }
    all
}

#[test]
fn every_choice_comes_back_from_storage_and_from_its_own_words() {
    let all = every_choice();
    let words: HashSet<u64> = all.iter().map(|choice| choice.to_word()).collect();
    assert_eq!(words.len(), 2 * 3 * 5 * 5 * 16);
    for choice in all {
        assert_eq!(Preferences::from_word(choice.to_word()), Some(choice));
        let told = choice.to_string();
        let heard = told.split(' ').try_fold(Preferences::NEW, |all, part| {
            let (name, value) = part.split_once('=')?;
            all.with(name, value)
        });
        assert_eq!(heard, Some(choice));
    }
}

#[test]
fn a_damaged_word_is_refused_or_is_another_allowed_choice() {
    let words: HashSet<u64> = every_choice().iter().map(|all| all.to_word()).collect();
    for word in &words {
        for bit in 0..64 {
            let damaged = word ^ 1 << bit;
            let is_allowed = Preferences::from_word(damaged).is_some();
            assert_eq!(is_allowed, words.contains(&damaged));
        }
    }
    for word in [0, 1, u64::MAX, 1 << 63 | 1 << 40] {
        assert_eq!(Preferences::from_word(word), None);
    }
}

#[test]
fn unknown_names_and_values_change_nothing() {
    for (name, value) in [
        ("language", "fr"),
        ("colors", "Light"),
        ("textSize", "101"),
        ("textSize", "-85"),
        ("screenOffAfter", "0"),
        ("screenOffAfter", "99999999999"),
        ("boldText", "1"),
        ("passcode", "true"),
        ("", ""),
    ] {
        assert_eq!(Preferences::NEW.with(name, value), None, "{name}={value}");
    }
}

#[test]
fn automatic_colors_change_twice_a_day_when_they_say() {
    let mut changes = Vec::new();
    for minute in 0..24 * 60 {
        let next = (minute + 1) % (24 * 60);
        let changes_now = Colors::Automatic.are_dark(minute) != Colors::Automatic.are_dark(next);
        let wait = Colors::Automatic.minutes_to_change(minute);
        assert_eq!(wait == Some(1), changes_now);
        if changes_now {
            changes.push(next);
        } else {
            let later = Colors::Automatic.minutes_to_change(next);
            assert_eq!(wait, later.map(|later| later + 1));
        }
    }
    assert_eq!(changes, [6 * 60, 18 * 60]);
}

#[test]
fn only_settings_in_front_changes_settings() {
    for app in (0..12).chain([1000]).map(AppId) {
        let mut shell = Shell::<2>::new(Edges::new(360, 800, 32, 24));
        shell.request(Surface::Home, Request::Open(app), |_| {});
        let surface = Surface::App(Slot(0));
        assert_eq!(shell.may_change_settings(surface), app == SETTINGS);
        assert!(!shell.may_change_settings(Surface::App(Slot(1))));
        tap_and_pick(&mut shell, surface, CONTACTS);
        assert!(!shell.may_change_settings(surface), "{app:?} picks");
        assert!(!shell.may_change_settings(Surface::App(Slot(1))));
        shell.request(Surface::Home, Request::GoHome, |_| {});
        assert!(!shell.may_change_settings(surface), "{app:?} is behind");
        shell.lock(|_| {});
        assert!(!shell.may_change_settings(surface));
        assert!(!shell.may_change_settings(Surface::Home));
    }
}

#[test]
fn only_settings_asks_to_remove_and_the_home_screen_forgets_when_it_is_left() {
    let removed = AppId(1000);
    let ask =
        |shell: &mut Shell<2>, from| shell.request(from, Request::AskToRemove(removed), |_| {});
    let surface = Surface::App(Slot(0));
    for app in (0..12).map(AppId) {
        let mut shell = Shell::<2>::new(Edges::new(360, 800, 32, 24));
        assert!(!ask(&mut shell, Surface::Home) && !ask(&mut shell, surface));
        shell.request(Surface::Home, Request::Open(app), |_| {});
        assert_eq!(ask(&mut shell, surface), app == SETTINGS);
        assert_eq!(shell.may_remove(), (app == SETTINGS).then_some(removed));
        if app != SETTINGS {
            continue;
        }
        assert_eq!(shell.in_front(), Surface::Home);
        assert!(!ask(&mut shell, surface), "it is no longer in front");
        let mut dismissed = shell.clone();
        dismissed.request(Surface::Home, Request::Dismiss, |_| {});
        let mut left = shell.clone();
        left.request(Surface::Home, Request::Open(CONTACTS), |_| {});
        shell.lock(|_| {});
        for shell in [dismissed, left, shell] {
            assert_eq!(shell.may_remove(), None);
        }
    }
}

#[test]
fn only_the_home_screen_answers_an_app_in_front_and_only_while_it_asks() {
    let (app, other) = (AppId(1000), AppId(1001));
    let surface = Surface::App(Slot(0));
    let ask =
        |shell: &mut Shell<2>, app| shell.request(surface, Request::AskToConnect(app), |_| {});
    let mut shell = Shell::<2>::new(Edges::new(360, 800, 32, 24));
    shell.request(Surface::Home, Request::Open(app), |_| {});
    assert!(!shell.may_decide(Surface::Home, app), "nobody asked");
    assert!(!ask(&mut shell, other), "not for another app");
    assert!(ask(&mut shell, app));
    assert_eq!(shell.may_connect(), Some(app));
    assert_eq!(shell.in_front(), Surface::Home);
    assert!(!ask(&mut shell, app), "it is no longer in front");
    assert!(shell.may_decide(Surface::Home, app));
    assert!(!shell.may_decide(Surface::Home, other));
    assert!(!shell.may_decide(surface, app));
    let mut answered = shell.clone();
    assert!(answered.request(Surface::Home, Request::LetConnect(app), |_| {}));
    assert_eq!(answered.in_front(), surface, "the app is open again");
    let mut left = shell.clone();
    left.request(Surface::Home, Request::Open(CONTACTS), |_| {});
    shell.lock(|_| {});
    for shell in [answered, left, shell] {
        assert_eq!(shell.may_connect(), None);
        assert!(!shell.may_decide(Surface::Home, app));
    }
}

#[test]
fn a_picker_and_a_locked_phone_ask_for_nothing() {
    let mut shell = Shell::<2>::new(Edges::new(360, 800, 32, 24));
    shell.request(Surface::Home, Request::Open(AppId(1000)), |_| {});
    tap_and_pick(&mut shell, Surface::App(Slot(0)), CONTACTS);
    let picker = Surface::App(Slot(1));
    assert_eq!(shell.in_front(), picker);
    assert!(!shell.request(picker, Request::AskToConnect(CONTACTS), |_| {}));
    shell.lock(|_| {});
    let app = Surface::App(Slot(0));
    assert!(!shell.request(app, Request::AskToConnect(AppId(1000)), |_| {}));
}
