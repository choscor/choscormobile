use super::{
    Capability, DISK_DESCRIPTORS, Entry, MANIFEST, NET_DESCRIPTORS, PAGE_SIZE, PROCESSES, Region,
    SHARED_REGIONS, SOUND_DESCRIPTORS, TOUCH_DESCRIPTORS, View, board,
};

const _: () = {
    the_guarantees_fit_the_memory();
    shared_regions_are_separate();
    let mut process = 0;
    while process < PROCESSES {
        views_are_sound(&MANIFEST[process]);
        receives_only_its_own_messages(process);
        names_only_known_processes(process);
        process += 1;
    }
};

const fn the_guarantees_fit_the_memory() {
    let mut promised = 0;
    let mut process = 0;
    while process < PROCESSES {
        let entry = &MANIFEST[process];
        assert!(
            entry.guaranteed <= entry.quota,
            "a process is guaranteed more than it may use"
        );
        promised += entry.guaranteed as usize;
        process += 1;
    }
    assert!(
        promised <= board::FRAME_POOL_FRAMES,
        "the guarantees exceed the memory"
    );
}

const fn shared_regions_are_separate() {
    let mut first = 0;
    while first < SHARED_REGIONS.len() {
        let mut second = first + 1;
        while second < SHARED_REGIONS.len() {
            assert!(
                !overlap(SHARED_REGIONS[first], SHARED_REGIONS[second]),
                "two shared regions overlap"
            );
            second += 1;
        }
        first += 1;
    }
}

const fn views_are_sound(entry: &Entry) {
    let mut first = 0;
    while first < entry.views.len() {
        let view = &entry.views[first];
        assert!(
            is_in_a_shared_region(view.region),
            "a view shows memory that is not cleared at boot"
        );
        assert!(
            !overlap(view.region, TOUCH_DESCRIPTORS)
                && !overlap(view.region, DISK_DESCRIPTORS)
                && !overlap(view.region, NET_DESCRIPTORS)
                && !overlap(view.region, SOUND_DESCRIPTORS),
            "a process could choose where a device writes"
        );
        let mut second = first + 1;
        while second < entry.views.len() {
            assert!(
                !addresses_overlap(view, &entry.views[second]),
                "two views of a process use the same addresses"
            );
            second += 1;
        }
        first += 1;
    }
}

const fn receives_only_its_own_messages(process: usize) {
    let granted = MANIFEST[process].granted;
    let mut slot = 0;
    while slot < granted.len() {
        if let Capability::Receive { endpoint } = granted[slot] {
            assert!(
                endpoint.index() == process,
                "a process could take another's messages"
            );
        }
        slot += 1;
    }
}

const fn names_only_known_processes(process: usize) {
    let granted = MANIFEST[process].granted;
    let mut slot = 0;
    while slot < granted.len() {
        let named = match granted[slot] {
            Capability::Send { endpoint, .. } | Capability::Receive { endpoint } => {
                endpoint.index()
            }
            Capability::Supervise { process } => process.index(),
            Capability::Empty | Capability::PowerOff => 0,
        };
        assert!(named < PROCESSES, "a right names an unknown process");
        slot += 1;
    }
}

const fn is_in_a_shared_region(part: Region) -> bool {
    let mut region = 0;
    while region < SHARED_REGIONS.len() {
        if SHARED_REGIONS[region].start <= part.start && part.end() <= SHARED_REGIONS[region].end()
        {
            return true;
        }
        region += 1;
    }
    false
}

const fn overlap(one: Region, other: Region) -> bool {
    one.start < other.end() && other.start < one.end()
}

const fn addresses_overlap(one: &View, other: &View) -> bool {
    one.address < other.address + other.region.page_count * PAGE_SIZE
        && other.address < one.address + one.region.page_count * PAGE_SIZE
}

#[cfg(feature = "app")]
mod apps {
    use super::{Capability, MANIFEST, PROCESSES, overlap};
    use crate::manifest::URGENCY_OF_APPS;
    use crate::manifest::app::{is_app, reads_messages_from_strangers};

    const _: () = {
        let mut one = 0;
        while one < PROCESSES {
            if reads_messages_from_strangers(one) {
                has_no_power(one);
                assert!(
                    MANIFEST[one].urgency.0 == URGENCY_OF_APPS.0,
                    "a service that strangers reach can take time from apps"
                );
            }
            if is_app(one) {
                has_only_rights_of_an_app(one);
                let mut other = one + 1;
                while other < PROCESSES {
                    if is_app(other) {
                        share_no_memory(one, other);
                        cannot_pass_for_each_other(one, other);
                    }
                    other += 1;
                }
            }
            one += 1;
        }
    };

    const fn has_no_power(process: usize) {
        let entry = &MANIFEST[process];
        assert!(
            entry.device.is_none()
                && entry.drives.is_none()
                && !entry.marks_system
                && !entry.replaces_other_system,
            "a process that strangers can reach has a device"
        );
        let mut slot = 0;
        while slot < entry.granted.len() {
            assert!(
                !matches!(
                    entry.granted[slot],
                    Capability::Supervise { .. } | Capability::PowerOff
                ),
                "a process that strangers can reach controls another"
            );
            slot += 1;
        }
    }

    const fn has_only_rights_of_an_app(app: usize) {
        has_no_power(app);
        let entry = &MANIFEST[app];
        let mut slot = 0;
        while slot < entry.granted.len() {
            if let Capability::Send { endpoint, .. } = entry.granted[slot] {
                assert!(!is_app(endpoint.index()), "an app can call an app");
            }
            slot += 1;
        }
    }

    const fn share_no_memory(one: usize, other: usize) {
        let (ours, theirs) = (MANIFEST[one].views, MANIFEST[other].views);
        let mut our = 0;
        while our < ours.len() {
            let mut their = 0;
            while their < theirs.len() {
                assert!(
                    !overlap(ours[our].region, theirs[their].region),
                    "two apps share memory"
                );
                their += 1;
            }
            our += 1;
        }
    }

    const fn cannot_pass_for_each_other(one: usize, other: usize) {
        let (ours, theirs) = (MANIFEST[one].granted, MANIFEST[other].granted);
        let mut our = 0;
        while our < ours.len() {
            let mut their = 0;
            while their < theirs.len() {
                if let Capability::Send { endpoint, badge } = ours[our]
                    && let Capability::Send {
                        endpoint: same,
                        badge: claimed,
                    } = theirs[their]
                    && endpoint.index() == same.index()
                {
                    assert!(badge.0 != claimed.0, "a service cannot tell two apps apart");
                }
                their += 1;
            }
            our += 1;
        }
    }
}
