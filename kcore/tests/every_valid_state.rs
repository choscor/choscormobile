use choscormobile_kcore::capability::{Badge, Capability, EndpointId, ProcessId};
use choscormobile_kcore::queue::WaitQueue;
use choscormobile_kcore::system::{Activity, Delivery, Message, Process, Status, System};

const PROCESSES: usize = 3;
const ENDPOINTS: usize = 2;
const SLOTS: usize = 2;
type SmallSystem = System<PROCESSES, ENDPOINTS, SLOTS>;
type SmallProcess = Process<SLOTS>;

const MESSAGE: Message = Message([1, 2, 3, 4]);
const WAITING_DELIVERY: Delivery = Delivery::status_only(Status::Completed);

fn process_ids() -> impl Iterator<Item = ProcessId> {
    (0..PROCESSES).map(ProcessId::from_index)
}

fn endpoint_ids() -> impl Iterator<Item = EndpointId> {
    (0..ENDPOINTS).map(EndpointId::from_index)
}

fn every_capability() -> Vec<Capability> {
    let mut all = vec![Capability::Empty, Capability::PowerOff];
    for endpoint in endpoint_ids() {
        all.push(Capability::Receive { endpoint });
        all.push(Capability::Send {
            endpoint,
            badge: badge_of(endpoint),
        });
    }
    all
}

fn badge_of(endpoint: EndpointId) -> Badge {
    Badge(u64::from(endpoint.0) + 1)
}

fn every_activity() -> Vec<Activity> {
    let mut all = vec![Activity::Absent, Activity::Ready, Activity::Stopped];
    for endpoint in endpoint_ids() {
        all.push(Activity::Sending { endpoint });
        all.push(Activity::Receiving { endpoint });
    }
    all.extend(process_ids().map(|server| Activity::AwaitingReply { server }));
    all
}

fn is_plausible(process: &SmallProcess) -> bool {
    let holds = |wanted| process.capabilities.contains(&wanted);
    let empty_handed = process.capabilities == [Capability::Empty; SLOTS]
        && process.owes_reply_to.is_none()
        && process.delivery.is_none();
    match process.activity {
        Activity::Absent | Activity::Stopped => empty_handed,
        Activity::Ready => true,
        Activity::Sending { endpoint } => {
            process.delivery.is_none()
                && holds(Capability::Send {
                    endpoint,
                    badge: badge_of(endpoint),
                })
        }
        Activity::Receiving { endpoint } => {
            process.delivery.is_none()
                && process.owes_reply_to.is_none()
                && holds(Capability::Receive { endpoint })
        }
        Activity::AwaitingReply { .. } => process.delivery.is_none(),
    }
}

fn every_plausible_process() -> Vec<SmallProcess> {
    let capabilities = every_capability();
    let debts: Vec<_> = process_ids().map(Some).chain([None]).collect();
    let mut all = Vec::new();
    for activity in every_activity() {
        for first in &capabilities {
            for second in &capabilities {
                for owes_reply_to in &debts {
                    for delivery in [None, Some(WAITING_DELIVERY)] {
                        let mut process = Process {
                            activity,
                            capabilities: [*first, *second],
                            owes_reply_to: *owes_reply_to,
                            delivery,
                            ..Process::ABSENT
                        };
                        if let Activity::Sending { endpoint } = activity {
                            process.outgoing_badge = badge_of(endpoint);
                        }
                        if is_plausible(&process) {
                            all.push(process);
                        }
                    }
                }
            }
        }
    }
    all
}

fn debts_match(debtor: usize, debts: &SmallProcess, client: usize, waits: &SmallProcess) -> bool {
    let owes = debts.owes_reply_to == Some(ProcessId::from_index(client));
    let waiting = waits.activity
        == Activity::AwaitingReply {
            server: ProcessId::from_index(debtor),
        };
    owes == waiting
}

fn pair_matches(left: usize, a: &SmallProcess, right: usize, b: &SmallProcess) -> bool {
    debts_match(left, a, right, b) && debts_match(right, b, left, a)
}

const ARRIVAL_ORDERS: [[usize; PROCESSES]; 6] = [
    [0, 1, 2],
    [0, 2, 1],
    [1, 0, 2],
    [1, 2, 0],
    [2, 0, 1],
    [2, 1, 0],
];

fn systems_with(processes: &[SmallProcess; PROCESSES]) -> Vec<SmallSystem> {
    let mut found: Vec<SmallSystem> = Vec::new();
    for order in ARRIVAL_ORDERS {
        let mut system = SmallSystem::new();
        system.processes = *processes;
        for process in process_ids() {
            let record = &mut system.processes[process.index()];
            if matches!(record.activity, Activity::Sending { .. }) {
                record.outgoing = waiting_message(process);
            }
        }
        for index in order {
            let process = ProcessId::from_index(index);
            match processes[index].activity {
                Activity::Sending { endpoint } => {
                    let queue: &mut WaitQueue<PROCESSES> =
                        &mut system.endpoints[endpoint.index()].senders;
                    assert!(queue.push_last(process));
                }
                Activity::Receiving { endpoint } => {
                    system.endpoints[endpoint.index()].receiver = Some(process);
                }
                _ => {}
            }
        }
        if system.violation().is_none() && !found.contains(&system) {
            found.push(system);
        }
    }
    found
}

fn waiting_message(sender: ProcessId) -> Message {
    Message([100 + u64::from(sender.0); 4])
}

fn changed_others(before: &SmallSystem, after: &SmallSystem, actor: ProcessId) -> Vec<ProcessId> {
    process_ids()
        .filter(|process| *process != actor)
        .filter(|process| before.processes[process.index()] != after.processes[process.index()])
        .collect()
}

fn check_call(before: &SmallSystem, caller: ProcessId, slot: u64) {
    check(before, |after| {
        after.call(caller, slot, MESSAGE);
        for server in changed_others(before, after, caller) {
            let Capability::Send { endpoint, badge } = before.capability(caller, slot) else {
                panic!("a call without the right changed another process");
            };
            assert_eq!(
                before.processes[server.index()].activity,
                Activity::Receiving { endpoint }
            );
            let delivery = Delivery {
                status: Status::Completed,
                badge,
                message: MESSAGE,
            };
            assert_eq!(after.processes[server.index()].delivery, Some(delivery));
        }
    });
}

fn check_receive(before: &SmallSystem, server: ProcessId, slot: u64) {
    check(before, |after| {
        after.receive(server, slot);
        let Some(client) = after.processes[server.index()].owes_reply_to else {
            return;
        };
        let Capability::Receive { endpoint } = before.capability(server, slot) else {
            assert_eq!(before.processes[server.index()].owes_reply_to, Some(client));
            return;
        };
        if before.processes[client.index()].activity == (Activity::Sending { endpoint }) {
            let delivery = Delivery {
                status: Status::Completed,
                badge: badge_of(endpoint),
                message: waiting_message(client),
            };
            assert_eq!(after.processes[server.index()].delivery, Some(delivery));
        } else {
            assert_eq!(before.processes[server.index()].owes_reply_to, Some(client));
        }
    });
}

fn check_reply(before: &SmallSystem, server: ProcessId) {
    check(before, |after| {
        after.reply(server, MESSAGE);
        let client = before.processes[server.index()].owes_reply_to;
        let changed = changed_others(before, after, server);
        let others: Vec<_> = client.into_iter().filter(|id| *id != server).collect();
        assert_eq!(changed, others);
    });
}

fn check_create(before: &SmallSystem, granted: Capability) {
    let mut after = before.clone();
    let had_room = before
        .processes
        .iter()
        .any(|process| process.activity == Activity::Absent);
    let created = after.create_process(&[granted]);
    assert_eq!(created.is_ok(), had_room);
    assert_eq!(after.violation(), None);
    if let Ok(created) = created {
        assert_eq!(
            after.processes[created.index()].capabilities,
            [granted, Capability::Empty]
        );
        assert_eq!(changed_others(before, &after, created), Vec::new());
    }
}

fn authority_did_not_grow(before: &SmallSystem, after: &SmallSystem) -> bool {
    before
        .processes
        .iter()
        .zip(&after.processes)
        .all(|(before, after)| {
            before
                .capabilities
                .iter()
                .zip(&after.capabilities)
                .all(|(before, after)| after == before || *after == Capability::Empty)
        })
}

fn check(before: &SmallSystem, step: impl FnOnce(&mut SmallSystem)) {
    let mut after = before.clone();
    step(&mut after);
    assert_eq!(after.violation(), None, "{before:#?}\nbecame\n{after:#?}");
    assert!(authority_did_not_grow(before, &after));
}

fn check_every_step(before: &SmallSystem) -> u64 {
    let mut steps = 0;
    for granted in every_capability() {
        check_create(before, granted);
        steps += 1;
    }
    for process in process_ids() {
        let record = &before.processes[process.index()];
        if record.is_live() {
            check(before, |system| {
                system.stop(process);
                let stopped = &system.processes[process.index()];
                assert_eq!(stopped.activity, Activity::Stopped);
                assert_eq!(stopped.capabilities, [Capability::Empty; SLOTS]);
            });
            steps += 1;
        }
        if record.activity != Activity::Ready || record.delivery.is_some() {
            continue;
        }
        check_reply(before, process);
        steps += 1;
        for slot in 0..=SLOTS as u64 {
            check_call(before, process, slot);
            check_receive(before, process, slot);
            check(before, |system| {
                system.reply_and_receive(process, slot, MESSAGE);
            });
            steps += 3;
        }
    }
    steps
}

#[test]
fn every_step_from_every_valid_state_leads_to_a_valid_state() {
    let choices = every_plausible_process();
    let (mut states, mut steps) = (0_u64, 0_u64);
    for first in choices.iter().filter(|a| pair_matches(0, a, 0, a)) {
        for second in choices.iter().filter(|b| pair_matches(1, b, 1, b)) {
            if !pair_matches(0, first, 1, second) {
                continue;
            }
            for third in &choices {
                if pair_matches(2, third, 2, third)
                    && pair_matches(0, first, 2, third)
                    && pair_matches(1, second, 2, third)
                {
                    for system in systems_with(&[*first, *second, *third]) {
                        states += 1;
                        steps += check_every_step(&system);
                    }
                }
            }
        }
    }
    println!("{states} valid states, {steps} steps");
    assert!(states > 1_000_000);
}
