use std::cell::RefCell;
use std::collections::HashSet;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash as _, Hasher as _};
use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;

use choscormobile_lock::Word;

type View = Vec<usize>;

#[derive(Clone, Hash)]
struct Written {
    value: u32,
    shows: View,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Access {
    Load {
        place: usize,
        acquires: bool,
    },
    Store {
        place: usize,
        value: u32,
        releases: bool,
    },
    AddOne {
        place: usize,
    },
    Swap {
        place: usize,
        value: u32,
    },
}

#[derive(Clone, Hash)]
struct Core {
    sees: View,
    wants: Option<Access>,
    last_load: Option<usize>,
    needs_newer: Option<usize>,
    has_seen: Vec<u32>,
    is_done: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Step {
    core: usize,
    reads: usize,
}

struct State {
    written: Vec<Vec<Written>>,
    cores: Vec<Core>,
    chosen: Vec<(usize, usize)>,
    depth: usize,
    turn: Option<Step>,
    known: HashSet<u64>,
    is_over: bool,
    problem: Option<String>,
}

struct Memory {
    state: Mutex<State>,
    changed: Condvar,
}

struct Ended;

thread_local! {
    static HERE: RefCell<Option<(Arc<Memory>, usize)>> = const { RefCell::new(None) };
}

fn join(view: &mut View, other: &View) {
    for (place, seen) in other.iter().enumerate() {
        view[place] = view[place].max(*seen);
    }
}

impl State {
    fn steps(&self) -> Vec<Step> {
        let mut steps = Vec::new();
        for (core, record) in self.cores.iter().enumerate() {
            let Some(wanted) = record.wants else {
                continue;
            };
            let Access::Load { place, .. } = wanted else {
                steps.push(Step { core, reads: 0 });
                continue;
            };
            let must_be_newer = usize::from(record.needs_newer == Some(place));
            let first = record.sees[place] + must_be_newer;
            steps.extend((first..self.written[place].len()).map(|reads| Step { core, reads }));
        }
        steps
    }

    fn fingerprint(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.written.hash(&mut hasher);
        self.cores.hash(&mut hasher);
        hasher.finish()
    }

    fn choose(&mut self) {
        let is_ready = |core: &Core| core.is_done || core.wants.is_some();
        if self.is_over || self.turn.is_some() || !self.cores.iter().all(is_ready) {
            return;
        }
        let steps = self.steps();
        if steps.is_empty() {
            if !self.cores.iter().all(|core| core.is_done) {
                self.problem
                    .get_or_insert("every core waits forever".to_owned());
            }
            self.is_over = true;
            return;
        }
        if self.depth == self.chosen.len() {
            if !self.known.insert(self.fingerprint()) {
                self.is_over = true;
                return;
            }
            self.chosen.push((0, steps.len()));
        }
        self.turn = Some(steps[self.chosen[self.depth].0]);
        self.depth += 1;
    }

    fn take(&mut self, step: Step) -> Result<u32, String> {
        let core = &mut self.cores[step.core];
        let wanted = core.wants.take().expect("the chosen core waits");
        let value = match wanted {
            Access::Load { place, acquires } => {
                let found = &self.written[place][step.reads];
                core.sees[place] = step.reads;
                core.needs_newer = None;
                core.last_load = Some(place);
                if acquires {
                    join(&mut core.sees, &found.shows);
                }
                found.value
            }
            Access::Store {
                place,
                value,
                releases,
            } => {
                if core.sees[place] + 1 != self.written[place].len() {
                    return Err("a core writes without having seen the last write".to_owned());
                }
                core.sees[place] += 1;
                let mut shows = vec![0; core.sees.len()];
                if releases {
                    shows.clone_from(&core.sees);
                }
                self.written[place].push(Written { value, shows });
                0
            }
            Access::AddOne { place } => {
                let Written { value, shows } = self.written[place].last().expect("a value").clone();
                core.sees[place] = self.written[place].len();
                self.written[place].push(Written {
                    value: value.wrapping_add(1),
                    shows,
                });
                value
            }
            Access::Swap { place, value } => {
                if core.sees[place] + 1 != self.written[place].len() {
                    return Err("two cores use the same thing at once".to_owned());
                }
                core.sees[place] += 1;
                let shows = vec![0; core.sees.len()];
                let before = self.written[place][core.sees[place] - 1].value;
                self.written[place].push(Written { value, shows });
                before
            }
        };
        core.has_seen.push(value);
        Ok(value)
    }
}

impl Memory {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().expect("no core fails inside the model")
    }

    fn access(&self, core: usize, wanted: Access) -> u32 {
        let mut state = self.lock();
        state.cores[core].wants = Some(wanted);
        state.choose();
        self.changed.notify_all();
        let mine = |state: &State| state.turn.filter(|step| step.core == core);
        while mine(&state).is_none() && !state.is_over {
            state = self.changed.wait(state).expect("the model works");
        }
        let taken = mine(&state).map(|step| state.take(step));
        state.turn = None;
        match taken {
            Some(Ok(value)) => value,
            Some(Err(problem)) => {
                state.problem = Some(problem);
                self.end(state)
            }
            None => self.end(state),
        }
    }

    fn end(&self, mut state: MutexGuard<'_, State>) -> ! {
        state.is_over = true;
        drop(state);
        self.changed.notify_all();
        panic::resume_unwind(Box::new(Ended));
    }
}

fn access(wanted: Access) -> u32 {
    let (memory, core) = HERE.with_borrow(|here| here.clone().expect("only cores use the model"));
    memory.access(core, wanted)
}

pub struct Cell(pub usize);

impl Word for Cell {
    fn load(&self, ordering: Ordering) -> u32 {
        access(Access::Load {
            place: self.0,
            acquires: ordering == Ordering::Acquire,
        })
    }

    fn store(&self, value: u32, ordering: Ordering) {
        access(Access::Store {
            place: self.0,
            value,
            releases: ordering == Ordering::Release,
        });
    }

    fn add_one(&self, ordering: Ordering) -> u32 {
        assert_eq!(ordering, Ordering::Relaxed);
        access(Access::AddOne { place: self.0 })
    }

    fn pause() {
        let (memory, core) = HERE.with_borrow(|here| here.clone().expect("a core"));
        let record = &mut memory.lock().cores[core];
        record.needs_newer = record.last_load;
    }
}

pub struct Shared(pub usize);

impl Shared {
    pub fn touch(&self) {
        self.swap(0);
    }

    pub fn swap(&self, value: u32) -> u32 {
        access(Access::Swap {
            place: self.0,
            value,
        })
    }
}

pub fn in_every_order(starts: &[u32], cores: &[&(dyn Fn() + Sync)]) -> Result<usize, String> {
    let (mut chosen, mut known, mut states) = (Vec::new(), HashSet::new(), 0);
    loop {
        let nothing_seen = vec![0; starts.len()];
        let fresh = |value: &u32| {
            vec![Written {
                value: *value,
                shows: nothing_seen.clone(),
            }]
        };
        let core = Core {
            sees: nothing_seen.clone(),
            wants: None,
            last_load: None,
            needs_newer: None,
            has_seen: Vec::new(),
            is_done: false,
        };
        let memory = Arc::new(Memory {
            state: Mutex::new(State {
                written: starts.iter().map(fresh).collect(),
                cores: vec![core; cores.len()],
                chosen,
                depth: 0,
                turn: None,
                known,
                is_over: false,
                problem: None,
            }),
            changed: Condvar::new(),
        });
        thread::scope(|scope| {
            for (number, work) in cores.iter().enumerate() {
                let memory = Arc::clone(&memory);
                scope.spawn(move || {
                    HERE.set(Some((Arc::clone(&memory), number)));
                    let result = panic::catch_unwind(AssertUnwindSafe(work));
                    HERE.set(None);
                    let mut state = memory.lock();
                    state.cores[number].is_done = true;
                    if result.is_err_and(|cause| !cause.is::<Ended>()) {
                        state.problem.get_or_insert("a core failed".to_owned());
                        state.is_over = true;
                    }
                    state.choose();
                    drop(state);
                    memory.changed.notify_all();
                });
            }
        });
        let mut state = memory.lock();
        if let Some(problem) = state.problem.take() {
            return Err(problem);
        }
        states = states.max(state.known.len());
        chosen = core::mem::take(&mut state.chosen);
        known = core::mem::take(&mut state.known);
        while chosen
            .pop_if(|(place, count)| *place + 1 == *count)
            .is_some()
        {}
        let Some((place, _)) = chosen.last_mut() else {
            return Ok(states);
        };
        *place += 1;
    }
}
