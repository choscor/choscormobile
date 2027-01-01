use choscormobile_catalog::{Live, MOST_LIVE_APPS, MOST_LIVE_SET_BYTES};
use choscormobile_package::{Extent, Face, LiveCard, Moment, Widget};

fn card(name: &str, is_running: bool, bytes: usize) -> Widget {
    let face = |extent| Face {
        extent,
        moments: Vec::from_iter(is_running.then(|| Moment {
            minute: 7,
            link: name.into(),
            view: vec![extent as u8; bytes],
        })),
    };
    Widget {
        name: name.into(),
        title: format!("The {name}"),
        about: String::new(),
        faces: vec![face(Extent::Compact), face(Extent::Expanded)],
    }
}

fn clock(timer: bool, stopwatch: bool) -> Vec<u8> {
    Widget::write_all(&[card("timer", timer, 20), card("stopwatch", stopwatch, 20)])
}

#[test]
fn only_cards_with_something_to_show_are_listed() {
    let mut live = Live::default();
    assert!(!live.show(1, &clock(false, false)));
    assert!(live.show(1, &clock(false, true)));
    assert!(!live.show(1, &clock(false, true)), "nothing new");
    let view = |name: &str, extent| (String::from(name), vec![extent as u8; 20]);
    let shown = LiveCard {
        about: "1\t1\tThe stopwatch\tcompact,expanded\n".into(),
        ends: Some(7),
        views: vec![
            view("1 1 compact", Extent::Compact),
            view("1 1 expanded", Extent::Expanded),
        ],
    };
    assert_eq!(live.cards(), [shown]);
    assert!(live.show(1, &clock(false, false)));
    assert_eq!(live, Live::default());
}

#[test]
fn the_newest_apps_come_first_and_the_oldest_leaves() {
    let mut live = Live::default();
    for app in 0..=3 {
        assert!(live.show(app, &clock(true, false)));
    }
    let apps = |live: &Live| -> Vec<String> {
        let cards = live.cards();
        let first = |card: &LiveCard| card.about.chars().take(1).collect();
        cards.iter().map(first).collect()
    };
    assert_eq!(apps(&live), ["3", "2", "1"]);
    assert!(live.show(1, &clock(true, true)));
    assert_eq!(apps(&live), ["1", "1", "3", "2"]);
    assert!(live.forget(3) && !live.forget(3));
    assert_eq!(apps(&live), ["1", "1", "2"]);
}

#[test]
fn cards_come_back_and_damage_is_never_a_crash() {
    let mut live = Live::default();
    assert_eq!(Live::unpack(&live.pack()), Some(live.clone()));
    let large = Widget::write_all(&[card("large", true, 32_000)]);
    for app in 0..3 {
        live.show(app, &large);
    }
    let packed = live.pack();
    assert_eq!(live.cards().len(), MOST_LIVE_APPS);
    assert!(packed.len() <= MOST_LIVE_SET_BYTES);
    assert_eq!(Live::unpack(&packed), Some(live));
    let mut small = Live::default();
    small.show(1, &clock(true, true));
    small.show(1000, &clock(true, false));
    let packed = small.pack();
    for length in 0..packed.len() {
        if let Some(found) = Live::unpack(&packed[..length]) {
            assert_eq!(found.pack(), packed[..length]);
        }
        for bit in 0..8 {
            let mut damaged = packed.clone();
            damaged[length] ^= 1 << bit;
            if let Some(found) = Live::unpack(&damaged) {
                assert_eq!(found.pack(), damaged);
                drop(found.cards());
            }
        }
    }
}

#[test]
fn widgets_and_cards_that_are_too_large_are_not_shown() {
    let mut live = Live::default();
    let mut widget = card("timer", true, 20);
    widget.faces.truncate(1);
    widget.faces[0].extent = Extent::Small;
    assert!(!live.show(1, &Widget::write_all(&[widget])));
    assert!(!live.show(1, &Widget::write_all(&[card("timer", true, 40_000)])));
    assert!(!live.show(1, b"nonsense"));
}
