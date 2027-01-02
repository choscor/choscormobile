use choscormobile_kcore::capability::{Badge, Capability, EndpointId, ProcessId};
use choscormobile_kcore::guarded::{Guarded, WrongMoment};
use choscormobile_kcore::system::{Message, Parcel, Status};

const ENDPOINT: EndpointId = EndpointId(0);
const UNKNOWN_ENDPOINT: EndpointId = EndpointId(1);
const NOBODY: ProcessId = ProcessId(2);
const RECEIVE: Capability = Capability::Receive { endpoint: ENDPOINT };
const SEND: Capability = Capability::Send {
    endpoint: ENDPOINT,
    badge: Badge(7),
};
const EMPTY: Parcel = Parcel {
    message: Message([0; 4]),
    right: Capability::Empty,
};

type Small = Guarded<2, 1, 2>;

fn a_waiting_server_and_a_client() -> (Small, ProcessId, ProcessId) {
    let mut system = Small::new();
    let server = system.create_process(&[RECEIVE]).expect("server");
    let client = system.create_process(&[SEND]).expect("client");
    system.receive(server, 0).expect("the server runs");
    (system, server, client)
}

fn is_refused<Answer>(
    system: &Small,
    step: impl FnOnce(&mut Small) -> Result<Answer, WrongMoment>,
) -> bool {
    let mut after = system.clone();
    step(&mut after).is_err() && **system == *after
}

#[test]
fn a_process_that_waits_or_does_not_exist_changes_nothing() {
    let (system, server, _) = a_waiting_server_and_a_client();
    for idle in [server, NOBODY] {
        assert!(is_refused(&system, |system| system.call(idle, 0, EMPTY)));
        assert!(is_refused(&system, |system| system.receive(idle, 0)));
        assert!(is_refused(&system, |system| system.reply(idle, EMPTY)));
        assert!(is_refused(&system, |system| system.reply_and_receive(idle, 0, EMPTY)));
        assert!(is_refused(&system, |system| system.pause(idle)));
        assert!(is_refused(&system, |system| system.wait_for_stop(idle, 0)));
        assert!(is_refused(&system, |system| system.drop_right(idle, 0)));
        assert!(is_refused(&system, |system| system.create_send_right(
            idle,
            0,
            Badge(1)
        )));
    }
}

#[test]
fn only_a_live_process_stops_and_only_a_stopped_one_restarts() {
    let (mut system, server, client) = a_waiting_server_and_a_client();
    assert!(is_refused(&system, |system| system.restart(client, &[])));
    assert!(is_refused(&system, |system| system.stop(NOBODY)));
    assert!(is_refused(&system, |system| system
        .stop_receiving(NOBODY, Status::Notified)));
    assert!(is_refused(&system, |system| system
        .stop_calling(NOBODY, Status::DeadlinePassed)));
    assert!(is_refused(&system, |system| system.resume(NOBODY, Status::Notified)));
    system.stop(server).expect("the server lives");
    assert!(is_refused(&system, |system| system.stop(server)));
    let too_many = [Capability::Empty; 3];
    let unknown = [Capability::Receive {
        endpoint: UNKNOWN_ENDPOINT,
    }];
    assert!(is_refused(&system, |system| system.restart(server, &too_many)));
    assert!(is_refused(&system, |system| system.restart(server, &unknown)));
    system
        .restart(server, &[RECEIVE])
        .expect("the server stopped");
}

#[test]
fn a_right_to_something_unknown_is_never_passed_on() {
    let (system, _, client) = a_waiting_server_and_a_client();
    let parcel = Parcel {
        right: Capability::Receive {
            endpoint: UNKNOWN_ENDPOINT,
        },
        ..EMPTY
    };
    assert!(is_refused(&system, |system| system.call(client, 0, parcel)));
    assert!(is_refused(&system, |system| system.reply(client, parcel)));
}
