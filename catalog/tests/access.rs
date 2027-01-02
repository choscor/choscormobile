use choscormobile_catalog::{Access, Connections, Permission};

type Places = Access<3>;

const MAPS: u32 = 1001;
const NEWS: u32 = 1002;
const FRESH: [u64; 4] = [7, 8, 9, 10];

const fn allowed(pass: u64) -> Permission {
    Permission::Allowed { pass }
}

fn with_maps_and_news() -> Places {
    let mut connections = Connections::default();
    connections.decide(MAPS, true);
    connections.decide(NEWS, true);
    let mut access = Places::LOCKED;
    access.unlock(connections);
    access.start(0, MAPS);
    access.start(1, NEWS);
    assert_eq!(access.ask(0, FRESH), Some(allowed(7)));
    assert_eq!(
        access.ask(1, [0, 0, 5, 6]),
        Some(allowed(5)),
        "zero is no pass"
    );
    assert_eq!(access.passes(), [7, 5, 0]);
    access
}

#[test]
fn only_an_allowed_app_gets_a_pass_and_only_while_the_phone_is_open() {
    let mut access = Places::LOCKED;
    access.start(0, MAPS);
    assert_eq!(access.ask(0, FRESH), None, "nothing is known yet");
    assert!(
        !access.decide(MAPS, true),
        "nobody decides on a locked phone"
    );
    access.unlock(Connections::default());
    assert_eq!(access.ask(0, FRESH), None, "the app has no place yet");
    access.start(0, MAPS);
    assert_eq!(access.ask(0, FRESH), Some(Permission::Undecided));
    assert!(access.decide(MAPS, false));
    assert_eq!(access.ask(0, FRESH), Some(Permission::Refused));
    assert_eq!(access.passes(), [0; 3]);
    assert!(access.decide(MAPS, true));
    assert_eq!(access.passes(), [0; 3], "a pass has to be asked for");
    assert_eq!(access.ask(0, [0; 4]), None);
    assert_eq!(access.ask(0, FRESH), Some(allowed(7)));
    assert_eq!(access.ask(3, FRESH), None, "there is no such place");
}

#[test]
fn a_pass_ends_with_the_app_the_permission_and_the_lock() {
    let mut left = with_maps_and_news();
    left.leave(0);
    assert_eq!(left.passes(), [0, 5, 0]);
    assert_eq!(left.ask(0, FRESH), None);

    let mut replaced = with_maps_and_news();
    replaced.start(0, NEWS);
    assert_eq!(replaced.passes(), [0, 5, 0], "nothing is left behind");

    let mut refused = with_maps_and_news();
    assert!(refused.decide(MAPS, false));
    assert_eq!(refused.passes(), [0, 5, 0]);

    let mut removed = with_maps_and_news();
    assert!(removed.forget(MAPS));
    assert_eq!(removed.passes(), [0, 5, 0]);
    assert_eq!(removed.ask(0, FRESH), Some(Permission::Undecided));

    let mut locked = with_maps_and_news();
    locked.lock();
    assert_eq!(locked.passes(), [0; 3]);
    assert_eq!(locked.ask(0, FRESH), None);
    assert_eq!(locked.connections(), None);
}
