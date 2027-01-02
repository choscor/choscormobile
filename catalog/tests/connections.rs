use choscormobile_catalog::{App, Catalog, Connections};

fn decided(decisions: &[(u32, bool)]) -> Connections {
    let mut connections = Connections::default();
    for (app, is_allowed) in decisions {
        connections.decide(*app, *is_allowed);
    }
    connections
}

#[test]
fn nobody_may_connect_until_the_person_decides() {
    let mut connections = Connections::default();
    assert_eq!(connections.may_connect(7), None);
    assert!(connections.decide(7, true));
    assert!(!connections.decide(7, true), "nothing changed");
    assert_eq!(connections.may_connect(7), Some(true));
    assert_eq!(connections.may_connect(8), None);
    assert!(connections.decide(7, false));
    assert_eq!(connections.may_connect(7), Some(false));
    assert!(connections.forget(7));
    assert!(!connections.forget(7));
    assert_eq!(connections.may_connect(7), None);
}

#[test]
fn decisions_come_back_from_storage_and_damaged_ones_do_not() {
    let connections = decided(&[(1003, true), (0, false), (u32::MAX, true)]);
    let bytes = connections.pack();
    assert_eq!(Connections::unpack(&bytes), Some(connections));
    assert_eq!(Connections::unpack(&[]), Some(Connections::default()));
    for length in (0..bytes.len()).filter(|length| length % 5 != 0) {
        assert_eq!(Connections::unpack(&bytes[..length]), None);
    }
    for wrong in 2..=u8::MAX {
        let mut bytes = bytes.clone();
        bytes[4] = wrong;
        assert_eq!(Connections::unpack(&bytes), None);
    }
    let twice = [bytes.as_slice(), &bytes[..5]].concat();
    assert_eq!(Connections::unpack(&twice), None, "one app, two decisions");
}

#[test]
fn settings_reads_each_decision_beside_its_app() {
    let app = |name: &str| App {
        name: name.to_owned(),
        ..App::default()
    };
    let catalog = Catalog::new(vec![app("Clock"), app("Maps"), app("News")]);
    let connections = decided(&[(1, true), (2, false)]);
    let text = catalog.describe_space((1, 2), |_| 0, &connections);
    let last = |line: &str| line.rsplit('\t').next().map(str::to_owned);
    let words: Vec<_> = text.lines().skip(1).filter_map(last).collect();
    assert_eq!(words, ["", "allowed", "refused"]);
}
