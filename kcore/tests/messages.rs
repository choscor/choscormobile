use choscormobile_kcore::capability::{Badge, Capability, EndpointId, ProcessId};
use choscormobile_kcore::invariants::Violation;
use choscormobile_kcore::system::{
    Activity, Delivery, Message, ReceivedRight, SetupError, Status, System, Urgency,
};

type TestSystem = System<4, 2, 2>;
const SERVICE: EndpointId = EndpointId(0);
const MESSAGE: Message = Message([1, 2, 3, 4]);

const fn send(badge: u64) -> Capability {
    Capability::Send {
        endpoint: SERVICE,
        badge: Badge(badge),
    }
}

const RECEIVE: Capability = Capability::Receive { endpoint: SERVICE };

fn server_and_two_clients() -> (TestSystem, ProcessId, ProcessId, ProcessId) {
    let mut system = TestSystem::new();
    let server = system.create_process(&[RECEIVE]).unwrap();
    let first = system.create_process(&[send(10)]).unwrap();
    let second = system.create_process(&[send(20)]).unwrap();
    (system, server, first, second)
}

const fn status_of(system: &mut TestSystem, process: ProcessId) -> Status {
    system.take_delivery(process).unwrap().status
}

#[test]
fn a_call_reaches_the_server_with_the_badge_of_the_capability() {
    let (mut system, server, client, _) = server_and_two_clients();
    system.receive(server, 0);
    system.call(client, 0, MESSAGE.into());
    assert_eq!(
        system.take_delivery(server),
        Some(Delivery {
            status: Status::Completed,
            badge: Badge(10),
            message: MESSAGE,
            right: ReceivedRight::Nothing,
        })
    );
    assert_eq!(
        system.reply(server, Message([9; 4]).into()),
        Status::Completed
    );
    assert_eq!(
        system.take_delivery(client).unwrap().message,
        Message([9; 4])
    );
}

#[test]
fn waiting_callers_are_served_in_order() {
    let (mut system, server, first, second) = server_and_two_clients();
    system.call(second, 0, MESSAGE.into());
    system.call(first, 0, MESSAGE.into());
    system.receive(server, 0);
    assert_eq!(system.take_delivery(server).unwrap().badge, Badge(20));
    system.reply_and_receive(server, 0, MESSAGE.into());
    assert_eq!(system.take_delivery(server).unwrap().badge, Badge(10));
}

#[test]
fn using_a_missing_or_wrong_capability_is_denied() {
    let (mut system, server, client, _) = server_and_two_clients();
    for slot in [1, 2, u64::MAX] {
        system.call(client, slot, MESSAGE.into());
        assert_eq!(status_of(&mut system, client), Status::Denied);
    }
    system.receive(client, 0);
    assert_eq!(status_of(&mut system, client), Status::Denied);
    system.call(server, 0, MESSAGE.into());
    assert_eq!(status_of(&mut system, server), Status::Denied);
}

#[test]
fn a_reply_works_once() {
    let (mut system, server, client, _) = server_and_two_clients();
    system.call(client, 0, MESSAGE.into());
    system.receive(server, 0);
    assert_eq!(system.reply(server, MESSAGE.into()), Status::Completed);
    assert_eq!(
        system.reply(server, MESSAGE.into()),
        Status::NothingToReplyTo
    );
}

#[test]
fn stopping_the_server_releases_every_caller() {
    let (mut system, server, first, second) = server_and_two_clients();
    system.call(first, 0, MESSAGE.into());
    system.call(second, 0, MESSAGE.into());
    system.receive(server, 0);
    system.stop(server);
    assert_eq!(status_of(&mut system, first), Status::PeerStopped);
    assert_eq!(status_of(&mut system, second), Status::PeerStopped);
    system.call(first, 0, MESSAGE.into());
    assert_eq!(status_of(&mut system, first), Status::PeerStopped);
}

#[test]
fn stopping_a_waiting_client_leaves_the_server_working() {
    let (mut system, server, first, second) = server_and_two_clients();
    system.call(first, 0, MESSAGE.into());
    system.receive(server, 0);
    system.stop(first);
    assert_eq!(
        system.reply(server, MESSAGE.into()),
        Status::NothingToReplyTo
    );
    system.receive(server, 0);
    system.call(second, 0, MESSAGE.into());
    assert_eq!(status_of(&mut system, server), Status::Completed);
}

#[test]
fn a_server_that_receives_again_without_replying_releases_its_client() {
    let (mut system, server, client, _) = server_and_two_clients();
    system.call(client, 0, MESSAGE.into());
    system.receive(server, 0);
    system.receive(server, 0);
    assert_eq!(status_of(&mut system, client), Status::Abandoned);
}

#[test]
fn a_server_can_call_another_service_before_replying() {
    let mut system = TestSystem::new();
    let driver_endpoint = EndpointId(1);
    let driver = system
        .create_process(&[Capability::Receive {
            endpoint: driver_endpoint,
        }])
        .unwrap();
    let service = system
        .create_process(&[
            RECEIVE,
            Capability::Send {
                endpoint: driver_endpoint,
                badge: Badge(1),
            },
        ])
        .unwrap();
    let app = system.create_process(&[send(5)]).unwrap();
    system.receive(driver, 0);
    system.receive(service, 0);
    system.call(app, 0, MESSAGE.into());
    assert_eq!(status_of(&mut system, service), Status::Completed);
    system.call(service, 1, MESSAGE.into());
    assert_eq!(status_of(&mut system, driver), Status::Completed);
    assert_eq!(system.violation(), None);
    system.reply(driver, MESSAGE.into());
    assert_eq!(status_of(&mut system, service), Status::Completed);
    assert_eq!(system.reply(service, MESSAGE.into()), Status::Completed);
    assert_eq!(status_of(&mut system, app), Status::Completed);
}

#[test]
fn a_right_travels_with_a_message_and_works_for_its_receiver() {
    let (mut system, server, first, second) = server_and_two_clients();
    let created = system.create_send_right(server, 0, Badge(77));
    assert_eq!(created, Ok(ReceivedRight::InSlot(1)));
    system.call(first, 0, MESSAGE.into());
    system.receive(server, 0);
    let parcel = system.pack(server, MESSAGE, 2).unwrap();
    system.reply(server, parcel);
    let received = system.take_delivery(first).unwrap();
    assert_eq!(received.right, ReceivedRight::InSlot(1));
    assert_eq!(system.capability(first, 1), send(77));
    assert_eq!(system.capability(second, 1), Capability::Empty);
    assert_eq!(system.pack(second, MESSAGE, 2), None);
}

#[test]
fn a_right_that_does_not_fit_is_reported() {
    let (mut system, server, first, _) = server_and_two_clients();
    system.create_send_right(server, 0, Badge(77)).unwrap();
    for expected in [ReceivedRight::InSlot(1), ReceivedRight::NoFreeSlot] {
        system.call(first, 0, MESSAGE.into());
        system.receive(server, 0);
        let parcel = system.pack(server, MESSAGE, 2).unwrap();
        system.reply(server, parcel);
        assert_eq!(system.take_delivery(first).unwrap().right, expected);
    }
    assert_eq!(
        system.create_send_right(server, 0, Badge(1)),
        Err(Status::NoFreeSlot)
    );
}

#[test]
fn dropping_the_last_receive_right_releases_callers() {
    let (mut system, server, first, _) = server_and_two_clients();
    system.call(first, 0, MESSAGE.into());
    assert_eq!(system.drop_right(server, 0), Status::Completed);
    assert_eq!(status_of(&mut system, first), Status::PeerStopped);
    assert_eq!(system.drop_right(server, 0), Status::Denied);
}

#[test]
fn a_supervisor_notices_a_stop_and_restarts_the_service() {
    let (mut system, server, client, _) = server_and_two_clients();
    let supervisor = system
        .create_process(&[Capability::Supervise { process: server }])
        .unwrap();
    assert_eq!(system.may_restart(supervisor, 0), Err(Status::NotStopped));
    assert_eq!(system.may_restart(client, 0), Err(Status::Denied));
    system.wait_for_stop(supervisor, 0);
    assert_eq!(system.take_delivery(supervisor), None);
    system.stop(server);
    assert_eq!(status_of(&mut system, supervisor), Status::Completed);
    assert_eq!(system.may_restart(supervisor, 0), Ok(server));
    system.restart(server, &[RECEIVE]);
    system.call(client, 0, MESSAGE.into());
    system.receive(server, 0);
    assert_eq!(status_of(&mut system, server), Status::Completed);
}

#[test]
fn received_rights_survive_the_trip_through_a_register() {
    for right in [
        ReceivedRight::Nothing,
        ReceivedRight::InSlot(0),
        ReceivedRight::InSlot(u8::MAX),
        ReceivedRight::NoFreeSlot,
    ] {
        assert_eq!(ReceivedRight::from_number(right.to_number()), right);
    }
}

const NOBODY: [bool; 4] = [false; 4];

#[test]
fn ready_processes_take_turns() {
    let (mut system, server, first, second) = server_and_two_clients();
    let equal = [Urgency(3); 4];
    assert_eq!(
        system.next_to_run_after(server, &equal, &NOBODY),
        Some(first)
    );
    assert_eq!(
        system.next_to_run_after(first, &equal, &NOBODY),
        Some(second)
    );
    assert_eq!(
        system.next_to_run_after(second, &equal, &NOBODY),
        Some(server)
    );
    system.receive(server, 0);
    assert_eq!(
        system.next_to_run_after(second, &equal, &NOBODY),
        Some(first)
    );
    system.stop(first);
    system.stop(second);
    assert_eq!(system.next_to_run_after(second, &equal, &NOBODY), None);
}

#[test]
fn the_most_urgent_ready_process_runs() {
    let (mut system, server, first, second) = server_and_two_clients();
    let urgencies = [Urgency(2), Urgency(1), Urgency(1), Urgency(9)];
    for previous in [server, first, second] {
        assert_eq!(
            system.next_to_run_after(previous, &urgencies, &NOBODY),
            Some(server)
        );
    }
    assert!(system.may_run(server, &urgencies, &NOBODY));
    assert!(!system.may_run(first, &urgencies, &NOBODY));
    system.receive(server, 0);
    assert!(!system.may_run(server, &urgencies, &NOBODY));
    assert!(
        system.may_run(first, &urgencies, &NOBODY) && system.may_run(second, &urgencies, &NOBODY)
    );
    assert_eq!(
        system.next_to_run_after(first, &urgencies, &NOBODY),
        Some(second)
    );
    assert_eq!(
        system.next_to_run_after(second, &urgencies, &NOBODY),
        Some(first)
    );
}

#[test]
fn setup_rejects_what_it_cannot_represent() {
    let mut system = TestSystem::new();
    let unknown = Capability::Receive {
        endpoint: EndpointId(2),
    };
    assert_eq!(
        system.create_process(&[unknown]),
        Err(SetupError::UnknownObject)
    );
    assert_eq!(
        system.create_process(&[Capability::PowerOff; 3]),
        Err(SetupError::TooManyCapabilities)
    );
    for _ in 0..4 {
        system.create_process(&[]).unwrap();
    }
    assert_eq!(system.create_process(&[]), Err(SetupError::NoFreeProcess));
}

#[test]
fn the_invariant_check_notices_broken_states() {
    let (valid, server, client, _) = server_and_two_clients();
    let broken_by = |change: &dyn Fn(&mut TestSystem)| {
        let mut system = valid.clone();
        change(&mut system);
        system.violation()
    };
    assert_eq!(broken_by(&|_| ()), None);
    assert_eq!(
        broken_by(
            &|s| s.processes[client.index()].activity = Activity::Sending { endpoint: SERVICE }
        ),
        Some(Violation::WaitingWithoutTheRight)
    );
    assert_eq!(
        broken_by(&|s| s.endpoints[0].receiver = Some(server)),
        Some(Violation::ReceiverDisagreesWithActivity)
    );
    assert_eq!(
        broken_by(&|s| s.processes[server.index()].owes_reply_to = Some(client)),
        Some(Violation::ReplyOwedToTheWrongProcess)
    );
    assert_eq!(
        broken_by(&|s| s.processes[server.index()].activity = Activity::Stopped),
        Some(Violation::StoppedProcessKeepsAuthority)
    );
}
