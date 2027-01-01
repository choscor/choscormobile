use choscormobile_kcore::capability::ProcessId;
use choscormobile_kcore::cores::Cores;
use choscormobile_kcore::system::Urgency;
use std::collections::{HashSet, VecDeque};

const CORES: usize = 3;
const PROCESSES: usize = 4;
type Few = Cores<CORES, PROCESSES>;

fn every_reachable_state() -> HashSet<Few> {
    let start = Few::none_started();
    let mut seen = HashSet::from([start.clone()]);
    let mut waiting = VecDeque::from([start]);
    while let Some(before) = waiting.pop_front() {
        for core in 0..CORES {
            let mut started = before.clone();
            started.start(core);
            let mut taken = before.clone();
            assert_eq!(taken.take(core), before.running(core));
            let mut next = vec![started, taken];
            for process in (0..PROCESSES).map(ProcessId::from_index) {
                let is_free = !before.taken()[process.index()] && before.running(core).is_none();
                if before.has_started(core) && is_free {
                    let mut put = before.clone();
                    put.put(core, process);
                    assert_eq!(put.core_of(process), Some(core));
                    next.push(put);
                }
            }
            for after in next {
                assert!(after.is_consistent());
                if seen.insert(after.clone()) {
                    waiting.push_back(after);
                }
            }
        }
    }
    seen
}

#[test]
fn a_process_never_runs_on_two_cores() {
    let states = every_reachable_state();
    println!("{} states", states.len());
    assert!(states.len() > 100);
}

#[test]
fn a_waiting_process_gets_the_least_urgent_core_and_only_from_a_less_urgent_one() {
    let urgencies = [Urgency(0), Urgency(0), Urgency(1), Urgency(2)];
    for cores in every_reachable_state() {
        for waiting in (0..PROCESSES).map(ProcessId::from_index) {
            if cores.taken()[waiting.index()] {
                continue;
            }
            let urgency_on = |core| {
                cores
                    .running(core)
                    .map(|process| urgencies[process.index()].0)
            };
            let wanted = Some(urgencies[waiting.index()].0);
            let started = || (0..CORES).filter(|core| cores.has_started(*core));
            match cores.core_for(waiting, &urgencies) {
                Some(chosen) => {
                    assert!(cores.has_started(chosen) && urgency_on(chosen) < wanted);
                    assert!(started().all(|other| urgency_on(chosen) <= urgency_on(other)));
                }
                None => assert!(started().all(|core| urgency_on(core) >= wanted)),
            }
        }
    }
}
