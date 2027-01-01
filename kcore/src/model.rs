use crate::capability::{Capability, ProcessId};
use crate::messaging::{self, Right};
use crate::queue::WaitQueue;
use crate::system::{Activity, Message, Process, System, Urgency};
use vstd::prelude::*;

verus! {

pub open spec fn filled(entries: Seq<Option<ProcessId>>) -> nat
    decreases entries.len(),
{
    if entries.len() == 0 || entries[0] is None {
        0
    } else {
        1 + filled(entries.skip(1))
    }
}

pub open spec fn has_no_gaps(entries: Seq<Option<ProcessId>>) -> bool {
    forall|slot: int|
        0 <= slot < entries.len() ==> (#[trigger] entries[slot] is Some <==> slot < filled(entries))
}

pub open spec fn is_prefix_of_length(entries: Seq<Option<ProcessId>>, length: int) -> bool {
    &&& 0 <= length <= entries.len()
    &&& forall|slot: int|
        0 <= slot < entries.len() ==> (#[trigger] entries[slot] is Some <==> slot < length)
}

pub proof fn a_prefix_has_its_length(entries: Seq<Option<ProcessId>>, length: int)
    requires
        is_prefix_of_length(entries, length),
    ensures
        filled(entries) == length,
        has_no_gaps(entries),
    decreases entries.len(),
{
    if entries.len() > 0 && length > 0 {
        let rest = entries.skip(1);
        assert forall|slot: int| 0 <= slot < rest.len() implies (#[trigger] rest[slot] is Some
            <==> slot < length - 1) by {
            assert(rest[slot] == entries[slot + 1]);
        }
        assert(entries[0] is Some);
        a_prefix_has_its_length(rest, length - 1);
    } else if entries.len() > 0 {
        assert(!(entries[0] is Some));
    }
}

pub proof fn filled_fits(entries: Seq<Option<ProcessId>>)
    ensures
        filled(entries) <= entries.len(),
    decreases entries.len(),
{
    if entries.len() > 0 && entries[0] is Some {
        filled_fits(entries.skip(1));
    }
}

impl<const CAPACITY: usize> View for WaitQueue<CAPACITY> {
    type V = Seq<nat>;

    open spec fn view(&self) -> Seq<nat> {
        Seq::new(filled(self.waiting@), |slot: int| self.waiting@[slot].unwrap().0 as nat)
    }
}

impl<const CAPACITY: usize> WaitQueue<CAPACITY> {
    pub open spec fn is_packed(&self) -> bool {
        has_no_gaps(self.waiting@)
    }
}


impl View for Capability {
    type V = Option<Right>;

    open spec fn view(&self) -> Option<Right> {
        match *self {
            Capability::Empty => None,
            Capability::Send { endpoint, badge } => Some(
                Right::Send { endpoint: endpoint.0 as nat, badge: badge.0 as nat },
            ),
            Capability::Receive { endpoint } => Some(Right::Receive { endpoint: endpoint.0 as nat }),
            Capability::Supervise { process } => Some(
                Right::Supervise { process: process.0 as nat },
            ),
            Capability::PowerOff => Some(Right::PowerOff),
        }
    }
}

impl View for Activity {
    type V = messaging::Activity;

    open spec fn view(&self) -> messaging::Activity {
        match *self {
            Activity::Absent => messaging::Activity::Absent,
            Activity::Ready => messaging::Activity::Ready,
            Activity::Sending { endpoint } => messaging::sending(endpoint.0 as nat),
            Activity::Receiving { endpoint } => messaging::receiving(endpoint.0 as nat),
            Activity::AwaitingReply { server } => messaging::Activity::AwaitingReply {
                server: server.0 as nat,
            },
            Activity::WaitingForStop { process } => messaging::Activity::WaitingForStop {
                process: process.0 as nat,
            },
            Activity::Paused => messaging::Activity::Paused,
            Activity::Stopped => messaging::Activity::Stopped,
        }
    }
}

pub open spec fn name(process: Option<ProcessId>) -> Option<nat> {
    match process {
        Some(process) => Some(process.0 as nat),
        None => None,
    }
}

impl<const SLOTS: usize> View for Process<SLOTS> {
    type V = messaging::Process;

    open spec fn view(&self) -> messaging::Process {
        messaging::Process {
            activity: self.activity@,
            rights: Seq::new(SLOTS as nat, |slot: int| self.capabilities@[slot]@),
            outgoing_right: self.outgoing.right@,
            outgoing_badge: self.outgoing_badge.0 as nat,
            owes_reply_to: name(self.owes_reply_to),
        }
    }
}

pub open spec fn nobody() -> messaging::Process {
    messaging::Process {
        activity: messaging::Activity::Absent,
        rights: Seq::empty(),
        outgoing_right: None,
        outgoing_badge: 0,
        owes_reply_to: None,
    }
}

pub open spec fn is_known(right: Option<Right>, processes: nat, endpoints: nat) -> bool {
    match right {
        Some(Right::Send { endpoint, .. }) => endpoint < endpoints,
        Some(Right::Receive { endpoint }) => endpoint < endpoints,
        Some(Right::Supervise { process }) => process < processes,
        _ => true,
    }
}

impl<const PROCESSES: usize, const ENDPOINTS: usize, const SLOTS: usize> View for System<
    PROCESSES,
    ENDPOINTS,
    SLOTS,
> {
    type V = messaging::System;

    open spec fn view(&self) -> messaging::System {
        messaging::System {
            processes: IMap::new(
                |p: nat| true,
                |p: nat|
                    if p < PROCESSES {
                        self.processes@[p as int]@
                    } else {
                        nobody()
                    },
            ),
            senders: IMap::new(
                |e: nat| true,
                |e: nat|
                    if e < ENDPOINTS {
                        self.endpoints@[e as int].senders@
                    } else {
                        Seq::empty()
                    },
            ),
            receivers: IMap::new(
                |e: nat| true,
                |e: nat|
                    if e < ENDPOINTS {
                        name(self.endpoints@[e as int].receiver)
                    } else {
                        None
                    },
            ),
        }
    }
}

impl<const PROCESSES: usize, const ENDPOINTS: usize, const SLOTS: usize> System<
    PROCESSES,
    ENDPOINTS,
    SLOTS,
> {
    pub open spec fn is_well_formed(&self) -> bool {
        &&& PROCESSES <= 256 && ENDPOINTS <= 256 && SLOTS <= 256
        &&& forall|e: int|
            0 <= e < ENDPOINTS ==> (#[trigger] self.endpoints@[e]).senders.is_packed()
        &&& is_tidy(self@, PROCESSES as nat, ENDPOINTS as nat)
    }

    pub open spec fn is_valid(&self) -> bool {
        self.is_well_formed() && self@.is_valid()
    }
}


pub open spec fn changes_only<Item>(before: Seq<Item>, after: Seq<Item>, place: int) -> bool {
    &&& before.len() == after.len()
    &&& forall|other: int|
        0 <= other < before.len() && other != place ==> #[trigger] after[other] == before[other]
}


pub open spec fn knows_only(process: messaging::Process, processes: nat, endpoints: nat) -> bool {
    &&& forall|slot: int|
        0 <= slot < process.rights.len() ==> is_known(
            #[trigger] process.rights[slot],
            processes,
            endpoints,
        )
    &&& is_known(process.outgoing_right, processes, endpoints)
}

pub open spec fn is_tidy(system: messaging::System, processes: nat, endpoints: nat) -> bool {
    forall|p: nat|
        {
            let process = #[trigger] system.processes[p];
            &&& knows_only(process, processes, endpoints)
            &&& !(process.activity is Sending) ==> process.outgoing_right is None
                && process.outgoing_badge == 0
        }
}

pub proof fn given_is_known(
    process: messaging::Process,
    right: Option<Right>,
    processes: nat,
    endpoints: nat,
)
    requires
        knows_only(process, processes, endpoints),
        is_known(right, processes, endpoints),
    ensures
        knows_only(process.given(right), processes, endpoints),
        process.given(right).activity == process.activity,
        process.given(right).outgoing_right == process.outgoing_right,
        process.given(right).outgoing_badge == process.outgoing_badge,
{
}

pub proof fn distinct_names_fit(names: Seq<nat>, limit: nat)
    requires
        names.no_duplicates(),
        forall|place: int| 0 <= place < names.len() ==> #[trigger] names[place] < limit,
    ensures
        names.len() <= limit,
    decreases limit,
{
    if limit == 0 {
        if names.len() > 0 {
            assert(names[0] < 0);
        }
    } else if names.contains((limit - 1) as nat) {
        let last = names.index_of((limit - 1) as nat);
        let rest = names.remove(last);
        assert forall|place: int| 0 <= place < rest.len() implies #[trigger] rest[place] < limit
            - 1 by {
            let original = if place < last { place } else { place + 1 };
            assert(rest[place] == names[original]);
            assert(names[original] != names[last]);
        }
        assert(rest.no_duplicates());
        distinct_names_fit(rest, (limit - 1) as nat);
    } else {
        assert forall|place: int| 0 <= place < names.len() implies #[trigger] names[place] < limit
            - 1 by {
            assert(names.contains(names[place]));
        }
        distinct_names_fit(names, (limit - 1) as nat);
    }
}

pub proof fn a_sender_finds_room(
    system: messaging::System,
    caller: nat,
    endpoint: nat,
    processes: nat,
)
    requires
        system.is_valid(),
        system.processes[caller].activity is Ready,
        caller < processes,
        forall|p: nat| p >= processes ==> (#[trigger] system.processes[p]).activity is Absent,
    ensures
        system.senders[endpoint].len() < processes,
{
    let waiting = system.senders[endpoint];
    let everyone = waiting.push(caller);
    assert forall|place: int| 0 <= place < waiting.len() implies #[trigger] waiting[place]
        < processes && waiting[place] != caller by {
        assert(waiting.contains(waiting[place]));
        assert(system.processes[waiting[place]].activity == messaging::sending(endpoint));
    }
    assert(everyone.no_duplicates());
    distinct_names_fit(everyone, processes);
}

pub open spec fn with_endpoint_released(
    system: messaging::System,
    endpoint: nat,
) -> messaging::System {
    if system.has_live_receiver(endpoint) {
        system
    } else {
        messaging::System {
            processes: IMap::new(
                |p: nat| true,
                |p: nat|
                    if system.processes[p].activity == messaging::sending(endpoint) {
                        system.processes[p].woken()
                    } else {
                        system.processes[p]
                    },
            ),
            senders: system.senders.insert(endpoint, Seq::empty()),
            ..system
        }
    }
}

pub open spec fn is_partly_released(
    before: messaging::System,
    after: messaging::System,
    endpoint: nat,
) -> bool {
    let all = before.senders[endpoint];
    let waiting = after.senders[endpoint];
    let released = all.len() - waiting.len();
    &&& after.covers_all()
    &&& 0 <= released
    &&& waiting =~= all.skip(released)
    &&& after.receivers =~= before.receivers
    &&& forall|e: nat| e != endpoint ==> #[trigger] after.senders[e] == before.senders[e]
    &&& forall|p: nat|
        !before.senders[endpoint].contains(p) ==> #[trigger] after.processes[p]
            == before.processes[p]
    &&& forall|place: int|
        released <= place < all.len() ==> after.processes[#[trigger] all[place]]
            == before.processes[all[place]]
    &&& forall|place: int|
        0 <= place < released ==> after.processes[#[trigger] all[place]]
            == before.processes[all[place]].woken()
}

pub proof fn only_the_dropped_receiver_orphans(system: messaging::System, owner: nat, slot: int)
    requires
        system.is_valid(),
        system.processes[owner].activity is Ready,
        0 <= slot < system.processes[owner].rights.len(),
    ensures
        ({
            let process = system.processes[owner];
            let dropped = system.with(
                owner,
                messaging::Process { rights: process.rights.update(slot, None), ..process },
            );
            &&& dropped.queues_match()
            &&& system.drop_right(owner, slot) == match process.rights[slot] {
                Some(Right::Receive { endpoint }) => with_endpoint_released(dropped, endpoint),
                _ => dropped,
            }
        }),
{
    let process = system.processes[owner];
    let rights = process.rights.update(slot, None);
    let dropped = system.with(owner, messaging::Process { rights, ..process });
    assert forall|e: nat|
        process.rights[slot] != Some(Right::Receive { endpoint: e }) && system.has_live_receiver(
            e,
        ) implies #[trigger] dropped.has_live_receiver(e) by {
        let right = Right::Receive { endpoint: e };
        let p = choose|p: nat| #[trigger]
            system.processes[p].is_live() && system.processes[p].holds(right);
        if p == owner {
            let place = process.rights.index_of(Some(right));
            assert(rights[place] == Some(right));
        }
        assert(dropped.processes[p].is_live() && dropped.processes[p].holds(right));
    }
    let after = system.drop_right(owner, slot);
    assert forall|e: nat|
        process.rights[slot] != Some(Right::Receive { endpoint: e })
            && !dropped.has_live_receiver(e) implies #[trigger] system.senders[e] =~= Seq::<
        nat,
    >::empty() by {}
    assert forall|p: nat| #[trigger] dropped.is_orphaned(p) implies exists|e: nat|
        process.rights[slot] == Some(Right::Receive { endpoint: e })
            && dropped.processes[p].activity == messaging::sending(e) by {
        let e = dropped.processes[p].activity->Sending_endpoint;
        assert(system.processes[p].activity == messaging::sending(e));
        assert(system.senders[e].contains(p));
    }
    match process.rights[slot] {
        Some(Right::Receive { endpoint }) => {
            assert(after =~~= with_endpoint_released(dropped, endpoint));
        },
        _ => {
            assert forall|p: nat| after.processes[p] == dropped.processes[p] by {
                assert(!dropped.is_orphaned(p));
            }
            assert(after =~~= dropped);
        },
    }
}

pub open spec fn with_first_released(
    system: messaging::System,
    endpoint: nat,
) -> messaging::System {
    let sender = system.senders[endpoint][0];
    messaging::System {
        processes: system.processes.insert(sender, system.processes[sender].woken()),
        senders: system.senders.insert(endpoint, system.senders[endpoint].skip(1)),
        ..system
    }
}

pub proof fn releasing_one_more_is_partly_released(
    before: messaging::System,
    now: messaging::System,
    endpoint: nat,
)
    requires
        before.queues_match(),
        is_partly_released(before, now, endpoint),
    ensures
        now.senders[endpoint].len() > 0 ==> {
            &&& is_partly_released(before, with_first_released(now, endpoint), endpoint)
            &&& before.processes[now.senders[endpoint][0]].activity == messaging::sending(endpoint)
        },
{
    if now.senders[endpoint].len() > 0 {
        let all = before.senders[endpoint];
        let released = all.len() - now.senders[endpoint].len();
        let sender = now.senders[endpoint][0];
        let after = with_first_released(now, endpoint);
        assert(sender == all[released]);
        assert(all.contains(sender));
        assert(after.senders[endpoint] =~= all.skip(released + 1));
        assert(all.no_duplicates());
        assert forall|place: int| 0 <= place < all.len() && place != released implies
            #[trigger] all[place] != sender by {}
        assert(after.receivers =~= before.receivers);
    }
}

pub open spec fn detached(process: messaging::Process, p: nat, stopped: nat) -> messaging::Process {
    messaging::System {
        processes: IMap::new(|other: nat| true, |other: nat| process),
        senders: IMap::empty(),
        receivers: IMap::empty(),
    }.without(stopped).processes[p]
}

pub open spec fn is_released(system: messaging::System, endpoint: nat, count: nat) -> bool {
    endpoint < count && !system.has_live_receiver(endpoint)
}

pub open spec fn released_up_to(system: messaging::System, count: nat) -> messaging::System {
    messaging::System {
        processes: IMap::new(
            |p: nat| true,
            |p: nat|
                match system.processes[p].activity {
                    messaging::Activity::Sending { endpoint } if is_released(
                        system,
                        endpoint,
                        count,
                    ) => system.processes[p].woken(),
                    _ => system.processes[p],
                },
        ),
        senders: IMap::new(
            |e: nat| true,
            |e: nat|
                if is_released(system, e, count) {
                    Seq::empty()
                } else {
                    system.senders[e]
                },
        ),
        ..system
    }
}

proof fn releasing_keeps_receivers(system: messaging::System, count: nat, endpoint: nat)
    ensures
        released_up_to(system, count).has_live_receiver(endpoint) == system.has_live_receiver(
            endpoint,
        ),
{
    let after = released_up_to(system, count);
    let right = Right::Receive { endpoint };
    assert forall|p: nat|
        (#[trigger] after.processes[p]).is_live() == system.processes[p].is_live()
            && after.processes[p].rights == system.processes[p].rights by {}
    if system.has_live_receiver(endpoint) {
        let p = choose|p: nat| #[trigger]
            system.processes[p].is_live() && system.processes[p].holds(right);
        assert(after.processes[p].is_live() && after.processes[p].holds(right));
    }
    if after.has_live_receiver(endpoint) {
        let p = choose|p: nat| #[trigger]
            after.processes[p].is_live() && after.processes[p].holds(right);
        assert(system.processes[p].is_live() && system.processes[p].holds(right));
    }
}

pub proof fn releasing_the_next_endpoint(system: messaging::System, endpoint: nat)
    requires
        system.queues_match(),
    ensures
        released_up_to(system, endpoint).queues_match(),
        with_endpoint_released(released_up_to(system, endpoint), endpoint) == released_up_to(
            system,
            endpoint + 1,
        ),
{
    releasing_keeps_receivers(system, endpoint, endpoint);
    let now = released_up_to(system, endpoint);
    assert(with_endpoint_released(now, endpoint) =~~= released_up_to(system, endpoint + 1));
}

pub proof fn releasing_every_endpoint(system: messaging::System, endpoints: nat)
    requires
        system.queues_match(),
        forall|e: nat| e >= endpoints ==> (#[trigger] system.senders[e]).len() == 0,
    ensures
        released_up_to(system, endpoints) == system.with_orphans_released(),
{
    assert forall|p: nat| system.is_orphaned(p) implies is_released(
        system,
        (#[trigger] system.processes[p]).activity->Sending_endpoint,
        endpoints,
    ) by {
        assert(system.senders[system.processes[p].activity->Sending_endpoint].contains(p));
    }
    assert forall|e: nat| e >= endpoints implies #[trigger] system.senders[e] =~= Seq::<
        nat,
    >::empty() by {}
    assert(released_up_to(system, endpoints) =~~= system.with_orphans_released());
}

pub open spec fn rights_of(granted: Seq<Capability>, slots: nat) -> Seq<Option<Right>> {
    Seq::new(slots, |slot: int| if slot < granted.len() { granted[slot]@ } else { None })
}

pub open spec fn all_known(granted: Seq<Capability>, processes: nat, endpoints: nat) -> bool {
    forall|slot: int| 0 <= slot < granted.len() ==> is_known(
        (#[trigger] granted[slot])@, processes, endpoints)
}

pub open spec fn is_between(p: int, previous: int, passed: int, processes: int) -> bool {
    0 <= p < processes && (previous < p <= previous + passed || p + processes <= previous + passed)
}

pub open spec fn comes_first<const SLOTS: usize>(
    processes: Seq<Process<SLOTS>>,
    urgencies: Seq<Urgency>,
    taken: Seq<bool>,
    chosen: int,
    previous: int,
) -> bool {
    forall|p: int|
        0 <= p < processes.len() && is_sooner(p, chosen, previous)
            && (#[trigger] processes[p]).activity is Ready && !taken[p] ==> urgencies[p].0 < urgencies[chosen].0
}

pub open spec fn is_sooner(p: int, chosen: int, previous: int) -> bool {
    if chosen > previous {
        previous < p < chosen
    } else {
        p > previous || p < chosen
    }
}

impl<const PROCESSES: usize, const ENDPOINTS: usize, const SLOTS: usize> System<
    PROCESSES,
    ENDPOINTS,
    SLOTS,
> {
    pub open spec fn is_most_urgent(
        &self,
        chosen: int,
        urgencies: Seq<Urgency>,
        taken: Seq<bool>,
    ) -> bool {
        &&& 0 <= chosen < PROCESSES
        &&& self.processes@[chosen].activity is Ready
        &&& !taken[chosen]
        &&& forall|p: int|
            0 <= p < PROCESSES && (#[trigger] self.processes@[p]).activity is Ready && !taken[p]
                ==> urgencies[p].0 <= urgencies[chosen].0
    }
}

pub open spec fn got<const SLOTS: usize>(
    process: Process<SLOTS>,
    badge: nat,
    message: Message,
) -> bool {
    process.delivery matches Some(delivery) && {
        &&& delivery.status is Completed
        &&& delivery.badge.0 == badge
        &&& delivery.message == message
    }
}

impl<const PROCESSES: usize, const ENDPOINTS: usize, const SLOTS: usize> System<
    PROCESSES,
    ENDPOINTS,
    SLOTS,
> {
    pub open spec fn receiver_named_by(&self, caller: nat, slot: nat) -> Option<nat> {
        match self@.right_in(caller, slot) {
            Some(Right::Send { endpoint, .. }) => self@.receivers[endpoint],
            _ => None,
        }
    }

    pub open spec fn badge_named_by(&self, caller: nat, slot: nat) -> nat {
        match self@.right_in(caller, slot) {
            Some(Right::Send { badge, .. }) => badge,
            _ => 0,
        }
    }

    pub open spec fn sender_waiting_for(&self, server: nat, slot: nat) -> Option<nat> {
        match self@.right_in(server, slot) {
            Some(Right::Receive { endpoint }) if self@.receivers[endpoint] is None
                && self@.senders[endpoint].len() > 0 => Some(self@.senders[endpoint][0]),
            _ => None,
        }
    }

    pub open spec fn leaves_others_alone(&self, before: &Self, involved: Seq<Option<nat>>) -> bool {
        forall|p: int|
            0 <= p < PROCESSES && !involved.contains(Some(p as nat))
                ==> #[trigger] self.processes@[p] == before.processes@[p]
    }
}

}
