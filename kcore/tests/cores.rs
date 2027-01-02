use choscormobile_kcore::capability::ProcessId;
use choscormobile_kcore::cores::{Cores, Pace, slow_cores};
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
            started.start(core, core == 0);
            let mut taken = before.clone();
            assert_eq!(taken.take(core), before.running(core));
            let mut next = vec![started, taken];
            for process in (0..PROCESSES).map(ProcessId::from_index) {
                let mut frozen = before.clone();
                frozen.freeze(process);
                let mut thawed = frozen.clone();
                thawed.thaw(process);
                assert!(frozen.taken()[process.index()]);
                assert_eq!(thawed.core_of(process), before.core_of(process));
                next.extend([frozen, thawed]);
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
            for pace in [Pace::Quiet, Pace::Swift] {
                let suits = |core| cores.is_slow(core) == (pace == Pace::Quiet);
                match cores.core_for(waiting, pace, &urgencies) {
                    Some(chosen) => {
                        assert!(cores.has_started(chosen) && urgency_on(chosen) < wanted);
                        assert!(started().all(|other| urgency_on(chosen) <= urgency_on(other)));
                        let equal = |other: &usize| urgency_on(*other) == urgency_on(chosen);
                        assert!(suits(chosen) || !started().filter(equal).any(suits));
                    }
                    None => assert!(started().all(|core| urgency_on(core) >= wanted)),
                }
            }
        }
    }
}

#[test]
fn a_process_moves_only_to_an_idle_core_that_suits_it_and_then_stays() {
    let mut moves = 0;
    for cores in every_reachable_state() {
        for own in (0..CORES).filter(|core| cores.has_started(*core)) {
            for (pace, may_slow_down) in [
                (Pace::Quiet, false),
                (Pace::Quiet, true),
                (Pace::Swift, false),
                (Pace::Swift, true),
            ] {
                let suits = |core| cores.is_slow(core) == (pace == Pace::Quiet);
                let is_idle = |core| cores.has_started(core) && cores.running(core).is_none();
                let chosen = cores.core_to_run(own, pace, may_slow_down);
                if chosen == own {
                    let could_move = pace == Pace::Swift || may_slow_down;
                    let is_better = |core| is_idle(core) && suits(core) && !suits(own);
                    assert!(!could_move || !(0..CORES).any(is_better));
                } else {
                    moves += 1;
                    assert!(is_idle(chosen) && suits(chosen) && !suits(own));
                    assert_eq!(cores.core_to_run(chosen, pace, true), chosen);
                }
            }
        }
    }
    assert!(moves > 100);
}

#[test]
fn cores_far_below_the_fastest_are_slow() {
    let some = |capacities: [u32; 3]| slow_cores(&capacities.map(Some));
    assert_eq!(some([382, 1024, 1024]), [true, false, false]);
    assert_eq!(some([250, 900, 1024]), [true, false, false]);
    assert_eq!(some([614, 615, 1024]), [true, false, false]);
    assert_eq!(some([u32::MAX, 0, u32::MAX]), [false, true, false]);
    assert_eq!(some([0; 3]), [false; 3]);
    assert_eq!(slow_cores(&[None; 3]), [false; 3]);
    assert_eq!(
        slow_cores(&[Some(100), None, Some(1024)]),
        [true, false, false]
    );
}
