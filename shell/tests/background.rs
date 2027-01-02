mod common;

use choscormobile_shell::{
    AppId, Background, CONTACTS, Edges, Request, Shell, Slot, Surface, TIME_TO_FINISH, Turn,
    WAIT_FOR_ANSWER,
};
use common::tap_and_pick;
use std::collections::{HashSet, VecDeque};

const EDGES: Edges = Edges::new(100, 200, 10, 10);
const SLOTS: [Slot; 3] = [Slot(0), Slot(1), Slot(2)];

type World = (Shell<3>, Background<3>, [bool; 3]);

fn pass((shell, background, frozen): &mut World, milliseconds: u32) {
    shell.advance(milliseconds, |_| {});
    for slot in SLOTS {
        shell.answered(Surface::App(slot));
        if shell.app_in(slot).is_none() {
            frozen[usize::from(slot.0)] = false;
        }
    }
    background.advance(shell, milliseconds, |turn| {
        let (slot, is_frozen) = match turn {
            Turn::Freeze(slot) => (slot, true),
            Turn::Thaw(slot) => (slot, false),
        };
        frozen[usize::from(slot.0)] = is_frozen;
    });
}

fn check((shell, background, frozen): &World) {
    for slot in SLOTS {
        let is_frozen = frozen[usize::from(slot.0)];
        assert_eq!(background.is_frozen(slot), is_frozen);
        let is_behind = shell.app_in(slot).is_some() && shell.in_front() != Surface::App(slot);
        assert!(!is_frozen || is_behind, "only an app behind others freezes");
    }
    assert!(background.next_change().is_none_or(|left| left > 0));
    let mut later = (shell.clone(), background.clone(), *frozen);
    pass(&mut later, 0);
    pass(&mut later, TIME_TO_FINISH);
    for slot in SLOTS {
        let is_behind = later.0.app_in(slot).is_some() && later.0.in_front() != Surface::App(slot);
        assert_eq!(
            later.2[usize::from(slot.0)],
            is_behind,
            "all of them freeze"
        );
    }
    assert_eq!(later.1.next_change(), None, "frozen apps wake nobody");
}

fn after_each_input(world: &World) -> Vec<World> {
    let mut found = Vec::new();
    let mut add = |work: &dyn Fn(&mut World), milliseconds: u32| {
        let mut next = world.clone();
        work(&mut next);
        pass(&mut next, milliseconds);
        found.push(next);
    };
    for app in 1..=4 {
        for request in [Request::Open(AppId(app)), Request::Close(AppId(app))] {
            add(
                &|(shell, ..)| {
                    shell.request(Surface::Home, request, |_| {});
                },
                0,
            );
        }
    }
    add(&|(shell, ..)| shell.lock(|_| {}), 0);
    add(&|(shell, ..)| shell.unlock(|_| {}), 0);
    add(&|_| {}, TIME_TO_FINISH / 2);
    for slot in SLOTS {
        add(&|(shell, ..)| shell.stopped(Surface::App(slot), |_| {}), 0);
        add(
            &|(_, background, frozen)| {
                let is_frozen = &mut frozen[usize::from(slot.0)];
                assert_eq!(background.has_news(slot), *is_frozen);
                *is_frozen = false;
            },
            0,
        );
        if world.0.in_front() == Surface::App(slot) && world.0.picks_for(slot).is_none() {
            add(
                &|(shell, ..)| tap_and_pick(shell, Surface::App(slot), CONTACTS),
                0,
            );
        }
    }
    found
}

#[test]
fn in_every_state_exactly_the_apps_behind_others_freeze_in_time() {
    let start = (Shell::new(EDGES), Background::EMPTY, [false; 3]);
    let mut seen = HashSet::from([start.clone()]);
    let mut waiting = VecDeque::from([start]);
    while let Some(world) = waiting.pop_front() {
        check(&world);
        for next in after_each_input(&world) {
            if seen.insert(next.clone()) {
                waiting.push_back(next);
            }
        }
    }
    println!("{} states", seen.len());
    assert!(seen.len() > 1000);
}

#[test]
fn an_app_that_must_answer_is_stopped_before_it_would_freeze() {
    const { assert!(WAIT_FOR_ANSWER < TIME_TO_FINISH) };
}
