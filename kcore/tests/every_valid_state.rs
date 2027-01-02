use choscormobile_kcore::capability::{Badge, Capability, EndpointId, ProcessId};
use choscormobile_kcore::system::{
    Activity, Delivery, Message, Parcel, Process, ReceivedRight, Status, System,
};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::thread;

const PROCESSES: usize = 3;
const ENDPOINTS: usize = 2;
const SLOTS: usize = 2;
type SmallSystem = System<PROCESSES, ENDPOINTS, SLOTS>;
type SmallProcess = Process<SLOTS>;

const MESSAGE: Message = Message([1, 2, 3, 4]);
const WAITING_DELIVERY: Delivery = Delivery::status_only(Status::Completed);
const NEW_BADGE: Badge = Badge(99);

fn process_ids() -> impl Iterator<Item = ProcessId> {
    (0..PROCESSES).map(ProcessId::from_index)
}

fn endpoint_ids() -> impl Iterator<Item = EndpointId> {
    (0..ENDPOINTS).map(EndpointId::from_index)
}

const fn badge_of(endpoint: EndpointId) -> Badge {
    Badge(endpoint.0 as u64 + 1)
}

const fn send_to(endpoint: EndpointId) -> Capability {
    Capability::Send {
        endpoint,
        badge: badge_of(endpoint),
    }
}

fn every_capability() -> Vec<Capability> {
    let mut all = vec![Capability::Empty];
    for endpoint in endpoint_ids() {
        all.push(Capability::Receive { endpoint });
        all.push(send_to(endpoint));
    }
    all.extend(process_ids().map(|process| Capability::Supervise { process }));
    all
}

fn every_pair_of_capabilities() -> Vec<[Capability; SLOTS]> {
    let all = every_capability();
    all.iter()
        .enumerate()
        .flat_map(|(index, first)| all[index..].iter().map(|second| [*first, *second]))
        .flat_map(|[first, second]| {
            if first == Capability::Empty && second != Capability::Empty {
                vec![[first, second], [second, first]]
            } else {
                vec![[first, second]]
            }
        })
        .collect()
}

const RIGHTS_IN_TRANSIT: [Capability; 3] = [
    Capability::Empty,
    Capability::Receive {
        endpoint: EndpointId(0),
    },
    Capability::Supervise {
        process: ProcessId(0),
    },
];

fn every_activity() -> Vec<Activity> {
    let mut all = vec![
        Activity::Absent,
        Activity::Ready,
        Activity::Paused,
        Activity::Stopped,
    ];
    for endpoint in endpoint_ids() {
        all.push(Activity::Sending { endpoint });
        all.push(Activity::Receiving { endpoint });
    }
    for process in process_ids() {
        all.push(Activity::AwaitingReply { server: process });
        all.push(Activity::WaitingForStop { process });
    }
    all
}

fn is_plausible(process: &SmallProcess) -> bool {
    let holds = |wanted| process.capabilities.contains(&wanted);
    let only_ready_has_delivery = process.delivery.is_none() || process.activity == Activity::Ready;
    only_ready_has_delivery
        && match process.activity {
            Activity::Absent | Activity::Stopped => {
                process.capabilities == [Capability::Empty; SLOTS]
                    && process.owes_reply_to.is_none()
            }
            Activity::Ready | Activity::Paused | Activity::AwaitingReply { .. } => true,
            Activity::Sending { endpoint } => holds(send_to(endpoint)),
            Activity::Receiving { endpoint } => {
                process.owes_reply_to.is_none() && holds(Capability::Receive { endpoint })
            }
            Activity::WaitingForStop { process } => holds(Capability::Supervise { process }),
        }
}

fn every_plausible_process() -> Vec<SmallProcess> {
    let debts: Vec<_> = process_ids().map(Some).chain([None]).collect();
    let mut all = Vec::new();
    for activity in every_activity() {
        for capabilities in every_pair_of_capabilities() {
            for owes_reply_to in &debts {
                for delivery in [None, Some(WAITING_DELIVERY)] {
                    let process = Process {
                        activity,
                        capabilities,
                        owes_reply_to: *owes_reply_to,
                        delivery,
                        ..Process::absent()
                    };
                    if is_plausible(&process) {
                        add_with_every_parcel(process, &mut all);
                    }
                }
            }
        }
    }
    all
}

fn add_with_every_parcel(process: SmallProcess, all: &mut Vec<SmallProcess>) {
    let Activity::Sending { endpoint } = process.activity else {
        all.push(process);
        return;
    };
    for right in RIGHTS_IN_TRANSIT {
        let mut sender = process;
        sender.outgoing.right = right;
        sender.outgoing_badge = badge_of(endpoint);
        all.push(sender);
    }
}

fn debts_match(debtor: usize, debts: &SmallProcess, client: usize, waits: &SmallProcess) -> bool {
    let owes = debts.owes_reply_to == Some(ProcessId::from_index(client));
    let waiting = waits.activity
        == Activity::AwaitingReply {
            server: ProcessId::from_index(debtor),
        };
    owes == waiting
}

fn waits_only_for_live(supervisor: &SmallProcess, index: usize, other: &SmallProcess) -> bool {
    let process = ProcessId::from_index(index);
    supervisor.activity != Activity::WaitingForStop { process } || other.is_live()
}

fn pair_matches(left: usize, a: &SmallProcess, right: usize, b: &SmallProcess) -> bool {
    debts_match(left, a, right, b)
        && debts_match(right, b, left, a)
        && waits_only_for_live(a, right, b)
        && waits_only_for_live(b, left, a)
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
                record.outgoing.message = waiting_message(process);
            }
        }
        for index in order {
            let process = ProcessId::from_index(index);
            match processes[index].activity {
                Activity::Sending { endpoint } => {
                    let queue = &mut system.endpoints[endpoint.index()].senders;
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

fn gained_rights(before: &SmallSystem, after: &SmallSystem) -> Vec<(ProcessId, Capability)> {
    process_ids()
        .flat_map(|process| {
            let old = before.processes[process.index()].capabilities;
            let new = after.processes[process.index()].capabilities;
            (0..SLOTS)
                .filter(move |slot| new[*slot] != old[*slot] && new[*slot] != Capability::Empty)
                .map(move |slot| {
                    assert_eq!(old[slot], Capability::Empty, "a right was overwritten");
                    (process, new[slot])
                })
        })
        .collect()
}

struct Step<'a> {
    before: &'a SmallSystem,
    after: SmallSystem,
}

impl<'a> Step<'a> {
    fn new(before: &'a SmallSystem) -> Self {
        Self {
            before,
            after: before.clone(),
        }
    }

    fn keeps_system_valid(&self) {
        let (before, after) = (self.before, &self.after);
        assert_eq!(after.violation(), None, "{before:#?}\nbecame\n{after:#?}");
    }

    fn gains_only(&self, allowed: &[(ProcessId, Capability)]) {
        for gained in gained_rights(self.before, &self.after) {
            assert!(
                allowed.contains(&gained),
                "{gained:?} is not one of {allowed:?}"
            );
        }
    }

    fn has_delivered(&self, receiver: ProcessId, badge: Badge, parcel: Parcel) {
        let old = &self.before.processes[receiver.index()];
        let new = &self.after.processes[receiver.index()];
        let free = old
            .capabilities
            .iter()
            .position(|slot| *slot == Capability::Empty);
        let right = match (parcel.right, free) {
            (Capability::Empty, _) => ReceivedRight::Nothing,
            (_, None) => ReceivedRight::NoFreeSlot,
            (right, Some(slot)) => {
                assert_eq!(new.capabilities[slot], right);
                ReceivedRight::InSlot(u8::try_from(slot).unwrap())
            }
        };
        let expected = Delivery {
            status: Status::Completed,
            badge,
            message: parcel.message,
            right,
        };
        assert_eq!(new.delivery, Some(expected));
    }
}

fn check_call(before: &SmallSystem, caller: ProcessId, slot: u64, parcel: Parcel) {
    let mut step = Step::new(before);
    step.after.call(caller, slot, parcel);
    step.keeps_system_valid();
    let servers = changed_others(before, &step.after, caller);
    let allowed: Vec<_> = servers.iter().map(|id| (*id, parcel.right)).collect();
    step.gains_only(&allowed);
    for server in servers {
        let Capability::Send { endpoint, badge } = before.capability(caller, slot) else {
            panic!("a call without the right changed another process");
        };
        assert_eq!(
            before.processes[server.index()].activity,
            Activity::Receiving { endpoint }
        );
        step.has_delivered(server, badge, parcel);
    }
}

fn check_receive(before: &SmallSystem, server: ProcessId, slot: u64) {
    let mut step = Step::new(before);
    step.after.receive(server, slot);
    step.keeps_system_valid();
    let Capability::Receive { endpoint } = before.capability(server, slot) else {
        step.gains_only(&[]);
        return;
    };
    let client = step.after.processes[server.index()]
        .owes_reply_to
        .filter(|client| {
            before.processes[client.index()].activity == (Activity::Sending { endpoint })
        });
    let Some(client) = client else {
        step.gains_only(&[]);
        return;
    };
    let parcel = before.processes[client.index()].outgoing;
    step.gains_only(&[(server, parcel.right)]);
    step.has_delivered(server, badge_of(endpoint), parcel);
}

fn check_reply(before: &SmallSystem, server: ProcessId, parcel: Parcel) {
    let mut step = Step::new(before);
    step.after.reply(server, parcel);
    step.keeps_system_valid();
    let client = before.processes[server.index()].owes_reply_to;
    let others: Vec<_> = client.into_iter().filter(|id| *id != server).collect();
    assert_eq!(changed_others(before, &step.after, server), others);
    let allowed: Vec<_> = client.iter().map(|id| (*id, parcel.right)).collect();
    step.gains_only(&allowed);
    if let Some(client) = client {
        step.has_delivered(client, Badge(0), parcel);
    }
}

fn check_reply_and_receive(before: &SmallSystem, server: ProcessId, slot: u64, parcel: Parcel) {
    let mut at_once = before.clone();
    at_once.reply_and_receive(server, slot, parcel);
    let mut in_two_steps = before.clone();
    in_two_steps.reply(server, parcel);
    in_two_steps.receive(server, slot);
    assert_eq!(at_once, in_two_steps);
    assert_eq!(at_once.violation(), None);
}

fn check_own_rights(before: &SmallSystem, owner: ProcessId, slot: u64) {
    let held = before.capability(owner, slot);

    let mut step = Step::new(before);
    let dropped = step.after.drop_right(owner, slot);
    step.keeps_system_valid();
    step.gains_only(&[]);
    assert_eq!(dropped == Status::Completed, held != Capability::Empty);
    assert_eq!(step.after.capability(owner, slot), Capability::Empty);

    let mut step = Step::new(before);
    let created = step.after.create_send_right(owner, slot, NEW_BADGE);
    step.keeps_system_valid();
    assert_eq!(changed_others(before, &step.after, owner), Vec::new());
    if let Capability::Receive { endpoint } = held {
        let right = Capability::Send {
            endpoint,
            badge: NEW_BADGE,
        };
        step.gains_only(&[(owner, right)]);
    } else {
        assert_eq!(created, Err(Status::Denied));
        step.gains_only(&[]);
    }
}

fn check_supervision(before: &SmallSystem, supervisor: ProcessId, slot: u64) {
    let mut step = Step::new(before);
    step.after.wait_for_stop(supervisor, slot);
    step.keeps_system_valid();
    step.gains_only(&[]);
    assert_eq!(changed_others(before, &step.after, supervisor), Vec::new());

    let held = before.capability(supervisor, slot);
    let Ok(stopped) = before.may_restart(supervisor, slot) else {
        return;
    };
    assert_eq!(held, Capability::Supervise { process: stopped });
    let granted = [
        Capability::Receive {
            endpoint: EndpointId(0),
        },
        send_to(EndpointId(1)),
    ];
    let mut step = Step::new(before);
    step.after.restart(stopped, &granted);
    step.keeps_system_valid();
    assert_eq!(changed_others(before, &step.after, stopped), Vec::new());
    let restarted = &step.after.processes[stopped.index()];
    assert_eq!(restarted.activity, Activity::Ready);
    assert_eq!(restarted.capabilities, granted);
}

fn check_stop(before: &SmallSystem, process: ProcessId) {
    let mut step = Step::new(before);
    step.after.stop(process);
    step.keeps_system_valid();
    step.gains_only(&[]);
    let stopped = &step.after.processes[process.index()];
    assert_eq!(stopped.activity, Activity::Stopped);
    assert_eq!(stopped.capabilities, [Capability::Empty; SLOTS]);
    for other in process_ids().filter(|other| *other != process) {
        let activity = step.after.processes[other.index()].activity;
        assert_ne!(activity, Activity::WaitingForStop { process });
        assert_ne!(activity, Activity::AwaitingReply { server: process });
    }
}

fn check_stop_receiving(before: &SmallSystem, server: ProcessId) {
    let mut step = Step::new(before);
    step.after.stop_receiving(server, Status::DeadlinePassed);
    step.keeps_system_valid();
    step.gains_only(&[]);
    assert_eq!(changed_others(before, &step.after, server), Vec::new());
    let activity = before.processes[server.index()].activity;
    if matches!(activity, Activity::Receiving { .. }) {
        let passed = Delivery::status_only(Status::DeadlinePassed);
        assert_eq!(step.after.processes[server.index()].delivery, Some(passed));
    } else {
        assert_eq!(step.after, *before);
    }
}

fn check_stop_calling(before: &SmallSystem, caller: ProcessId) {
    let mut step = Step::new(before);
    step.after.stop_calling(caller, Status::DeadlinePassed);
    step.keeps_system_valid();
    step.gains_only(&[]);
    let record = &step.after.processes[caller.index()];
    let server = match before.processes[caller.index()].activity {
        Activity::Sending { .. } => None,
        Activity::AwaitingReply { server } => Some(server),
        _ => {
            assert_eq!(step.after, *before);
            return;
        }
    };
    let passed = Delivery::status_only(Status::DeadlinePassed);
    assert_eq!(record.activity, Activity::Ready);
    assert_eq!(record.delivery, Some(passed));
    assert_eq!(
        record.capabilities,
        before.processes[caller.index()].capabilities
    );
    let others: Vec<_> = server
        .into_iter()
        .filter(|other| *other != caller)
        .collect();
    assert_eq!(changed_others(before, &step.after, caller), others);
    if let Some(server) = server {
        let mut freed = before.processes[server.index()];
        freed.owes_reply_to = None;
        if server != caller {
            assert_eq!(step.after.processes[server.index()], freed);
        }
    }
}

fn check_pause(before: &SmallSystem, process: ProcessId) {
    let mut step = Step::new(before);
    step.after.pause(process);
    step.keeps_system_valid();
    step.gains_only(&[]);
    assert_eq!(changed_others(before, &step.after, process), Vec::new());
    let paused = &step.after.processes[process.index()];
    assert_eq!(paused.activity, Activity::Paused);
    let debt = before.processes[process.index()].owes_reply_to;
    assert_eq!(paused.owes_reply_to, debt);
}

fn check_resume(before: &SmallSystem, process: ProcessId) {
    let mut step = Step::new(before);
    step.after.resume(process, Status::Notified);
    step.keeps_system_valid();
    step.gains_only(&[]);
    assert_eq!(changed_others(before, &step.after, process), Vec::new());
    if before.processes[process.index()].activity == Activity::Paused {
        let resumed = &step.after.processes[process.index()];
        assert_eq!(resumed.activity, Activity::Ready);
        let notified = Delivery::status_only(Status::Notified);
        assert_eq!(resumed.delivery, Some(notified));
    } else {
        assert_eq!(step.after, *before);
    }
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

fn check_every_step(before: &SmallSystem) {
    if before
        .processes
        .iter()
        .any(|process| process.activity == Activity::Absent)
    {
        for granted in every_capability() {
            check_create(before, granted);
        }
    }
    for process in process_ids() {
        let record = &before.processes[process.index()];
        if record.is_live() {
            check_stop(before, process);
            check_stop_receiving(before, process);
            check_stop_calling(before, process);
            check_resume(before, process);
        }
        if record.activity != Activity::Ready || record.delivery.is_some() {
            continue;
        }
        check_pause(before, process);
        let parcels: Vec<_> = (0..=SLOTS as u64 + 1)
            .filter_map(|attached| before.pack(process, MESSAGE, attached))
            .collect();
        for parcel in &parcels {
            check_reply(before, process, *parcel);
        }
        for slot in 0..=SLOTS as u64 {
            for parcel in &parcels {
                check_call(before, process, slot, *parcel);
                check_reply_and_receive(before, process, slot, *parcel);
            }
            check_receive(before, process, slot);
            check_own_rights(before, process, slot);
            check_supervision(before, process, slot);
        }
    }
}

fn check_every_system_starting_with(first: &SmallProcess, choices: &[SmallProcess]) -> u64 {
    let mut states = 0;
    if !pair_matches(0, first, 0, first) {
        return states;
    }
    for second in choices {
        if !pair_matches(1, second, 1, second) || !pair_matches(0, first, 1, second) {
            continue;
        }
        for third in choices {
            if pair_matches(2, third, 2, third)
                && pair_matches(0, first, 2, third)
                && pair_matches(1, second, 2, third)
            {
                for system in systems_with(&[*first, *second, *third]) {
                    states += 1;
                    check_every_step(&system);
                }
            }
        }
    }
    states
}

#[test]
fn every_step_from_every_valid_state_leads_to_a_valid_state() {
    let choices = every_plausible_process();
    let next = AtomicUsize::new(0);
    let states = AtomicU64::new(0);
    let workers = thread::available_parallelism().unwrap().get();
    thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                while let Some(first) = choices.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let found = check_every_system_starting_with(first, &choices);
                    states.fetch_add(found, Ordering::Relaxed);
                }
            });
        }
    });
    let states = states.into_inner();
    println!("{states} valid states");
    assert!(states > 1_000_000);
}
