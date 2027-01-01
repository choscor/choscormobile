use choscormobile_kcore::capability::{Badge, Capability, EndpointId, ProcessId};
use choscormobile_kcore::system::{Activity, Message, Status, System};
use std::collections::{HashSet, VecDeque};

const PROCESSES: usize = 3;
const ENDPOINTS: usize = 2;
const SLOTS: usize = 2;
type SmallSystem = System<PROCESSES, ENDPOINTS, SLOTS>;

const fn send(endpoint: u8) -> Capability {
    Capability::Send {
        endpoint: EndpointId(endpoint),
        badge: Badge(endpoint as u64 + 7),
    }
}

const fn receive(endpoint: u8) -> Capability {
    Capability::Receive {
        endpoint: EndpointId(endpoint),
    }
}

const CHOICES: [Capability; 5] = [Capability::Empty, send(0), send(1), receive(0), receive(1)];

fn every_grant() -> Vec<[Capability; SLOTS]> {
    CHOICES
        .iter()
        .enumerate()
        .flat_map(|(index, first)| CHOICES[index..].iter().map(|second| [*first, *second]))
        .collect()
}

fn starting_systems() -> Vec<SmallSystem> {
    let grants = every_grant();
    let mut systems = Vec::new();
    for (index, first) in grants.iter().enumerate() {
        for (offset, second) in grants[index..].iter().enumerate() {
            for third in &grants[index + offset..] {
                let mut system = SmallSystem::new();
                for grant in [first, second, third] {
                    system.create_process(grant).unwrap();
                }
                systems.push(system);
            }
        }
    }
    systems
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

fn successors(before: &SmallSystem) -> Vec<SmallSystem> {
    let mut found = Vec::new();
    for index in 0..PROCESSES {
        let process = ProcessId::from_index(index);
        if before.processes[index].is_live() {
            let mut after = before.clone();
            after.stop(process);
            found.push(after);
        }
        if before.processes[index].activity != Activity::Ready {
            continue;
        }
        let mut running = before.clone();
        running.take_delivery(process);
        let message = Message([1, 0, 0, 0]);
        for slot in 0..=SLOTS as u64 {
            let mut after = running.clone();
            after.call(process, slot, message.into());
            found.push(after);
            let mut after = running.clone();
            after.receive(process, slot);
            found.push(after);
            let mut after = running.clone();
            after.reply_and_receive(process, slot, message.into());
            found.push(after);
        }
        let mut after = running.clone();
        after.reply(process, message.into());
        found.push(after);
        found.push(running);
    }
    found
}

#[test]
fn every_state_reachable_by_three_processes_keeps_every_invariant() {
    let mut seen: HashSet<SmallSystem> = HashSet::new();
    let mut waiting: VecDeque<SmallSystem> = VecDeque::new();
    let mut statuses_seen = HashSet::new();
    for system in starting_systems() {
        assert_eq!(system.violation(), None);
        if seen.insert(system.clone()) {
            waiting.push_back(system);
        }
    }
    let mut transitions = 0_u64;
    while let Some(before) = waiting.pop_front() {
        for after in successors(&before) {
            transitions += 1;
            assert_eq!(after.violation(), None, "{before:#?}\nbecame\n{after:#?}");
            assert!(authority_did_not_grow(&before, &after));
            if seen.insert(after.clone()) {
                statuses_seen.extend(
                    after
                        .processes
                        .iter()
                        .filter_map(|process| process.delivery)
                        .map(|delivery| delivery.status as u64),
                );
                waiting.push_back(after);
            }
        }
    }
    println!("{} states, {transitions} transitions", seen.len());
    for status in [
        Status::Completed,
        Status::Denied,
        Status::PeerStopped,
        Status::Abandoned,
        Status::EndpointBusy,
    ] {
        assert!(statuses_seen.contains(&(status as u64)), "{status:?}");
    }
}
