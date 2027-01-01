use std::collections::{HashSet, VecDeque};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Place {
    InProcess,
    LeavingTables,
    Parked,
    InKernel { has_waited: bool },
    WaitsForOther,
    Returning,
    Resting,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Core {
    place: Place,
    ticket: u8,
    uses_tables: bool,
    is_parked: bool,
    runs: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct World {
    cores: [Core; 2],
    next: u8,
    serving: u8,
}

const TICKETS: u8 = 4;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Order {
    TablesFirst,
    ParkedFirst,
}

fn steps(world: World, me: usize, order: Order) -> Vec<World> {
    let other = 1 - me;
    let holds_lock = world.serving == world.cores[me].ticket;
    let mut after = Vec::new();
    let mut add = |change: &dyn Fn(&mut World)| {
        let mut changed = world;
        change(&mut changed);
        after.push(changed);
    };
    match world.cores[me].place {
        Place::InProcess => add(&|world| {
            let ticket = world.next;
            world.next = (world.next + 1) % TICKETS;
            world.cores[me].ticket = ticket;
            world.cores[me].place = if world.serving == ticket {
                Place::InKernel { has_waited: false }
            } else {
                Place::LeavingTables
            };
            if order == Order::ParkedFirst {
                world.cores[me].is_parked = world.serving != ticket;
            }
        }),
        Place::LeavingTables => add(&|world| {
            world.cores[me].uses_tables = false;
            world.cores[me].place = Place::Parked;
        }),
        Place::Parked if !world.cores[me].is_parked && !holds_lock => {
            add(&|world| world.cores[me].is_parked = true);
        }
        Place::Parked if holds_lock => add(&|world| {
            world.cores[me].is_parked = false;
            world.cores[me].place = Place::InKernel { has_waited: true };
        }),
        Place::Parked => {}
        Place::InKernel { .. } => {
            add(&|world| {
                world.cores[me].uses_tables = world.cores[me].runs;
                world.cores[me].place = if world.cores[me].runs {
                    Place::Returning
                } else {
                    Place::Resting
                };
                world.serving = (world.serving + 1) % TICKETS;
            });
            if world.cores[other].runs {
                add(&|world| {
                    world.cores[me].place = Place::WaitsForOther;
                });
            } else {
                add(&|world| world.cores[me].runs = true);
            }
        }
        Place::WaitsForOther => {
            if world.cores[other].is_parked {
                add(&|world| {
                    assert!(
                        !world.cores[other].uses_tables,
                        "the tables are given back while the other core uses them"
                    );
                    world.cores[other].runs = false;
                    world.cores[me].place = Place::InKernel { has_waited: false };
                });
            }
        }
        Place::Returning => add(&|world| world.cores[me].place = Place::InProcess),
        Place::Resting => add(&|world| {
            let ticket = world.next;
            world.next = (world.next + 1) % TICKETS;
            world.cores[me].ticket = ticket;
            world.cores[me].place = if world.serving == ticket {
                Place::InKernel { has_waited: false }
            } else {
                Place::LeavingTables
            };
        }),
    }
    after
}

fn explore(order: Order) -> usize {
    let core = Core {
        place: Place::InProcess,
        ticket: TICKETS - 1,
        uses_tables: true,
        is_parked: false,
        runs: true,
    };
    let start = World {
        cores: [core; 2],
        next: 0,
        serving: 0,
    };
    let mut seen = HashSet::from([start]);
    let mut waiting = VecDeque::from([start]);
    while let Some(world) = waiting.pop_front() {
        let after: Vec<_> = (0..2).flat_map(|me| steps(world, me, order)).collect();
        assert!(!after.is_empty(), "both cores wait forever: {world:?}");
        for next in after {
            if seen.insert(next) {
                waiting.push_back(next);
            }
        }
    }
    seen.len()
}

#[test]
fn a_core_stops_a_process_of_another_without_waiting_forever_or_pulling_its_tables_away() {
    let worlds = explore(Order::TablesFirst);
    println!("{worlds} worlds");
    assert!(worlds > 50);
}

#[test]
#[should_panic(expected = "the tables are given back")]
fn a_core_that_says_it_is_parked_too_early_is_noticed() {
    explore(Order::ParkedFirst);
}
