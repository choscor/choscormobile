use crate::capability::{Badge, Capability, EndpointId, ProcessId};
#[cfg(verus_keep_ghost)]
use crate::messaging;
#[cfg(verus_keep_ghost)]
use crate::model::{
    a_sender_finds_room, all_known, changes_only, comes_first, detached, given_is_known, got,
    is_between, is_known, is_partly_released, is_tidy, knows_only, name,
    only_the_dropped_receiver_orphans, released_up_to, releasing_every_endpoint,
    releasing_one_more_is_partly_released, releasing_the_next_endpoint, rights_of,
    with_endpoint_released, with_first_released,
};
use crate::queue::WaitQueue;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

#[cfg_attr(verus_keep_ghost, verus_verify)]
pub const MESSAGE_WORDS: usize = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(verus_keep_ghost, verus_verify)]
pub struct Message(pub [u64; MESSAGE_WORDS]);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
#[cfg_attr(verus_keep_ghost, verus_verify)]
pub struct Urgency(pub u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[repr(u64)]
pub enum Status {
    Completed = 0,
    Denied = 1,
    PeerStopped = 2,
    Abandoned = 3,
    EndpointBusy = 4,
    NothingToReplyTo = 5,
    UnknownCall = 6,
    BadAddress = 7,
    AlreadyMapped = 8,
    QuotaReached = 9,
    OutOfMemory = 10,
    NotStopped = 11,
    NoFreeSlot = 12,
    TooManyPages = 13,
    DeadlinePassed = 14,
    Notified = 15,
    NoRandomness = 16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(verus_keep_ghost, verus_verify)]
pub struct Parcel {
    pub message: Message,
    pub right: Capability,
}

#[cfg_attr(verus_keep_ghost, verus_verify)]
impl Parcel {
    #[cfg_attr(verus_keep_ghost, verus_spec(ensures Self::EMPTY.right is Empty))]
    pub const EMPTY: Self = Self {
        message: Message([0; MESSAGE_WORDS]),
        right: Capability::Empty,
    };
}

impl From<Message> for Parcel {
    fn from(message: Message) -> Self {
        Self {
            message,
            right: Capability::Empty,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(verus_keep_ghost, verus_verify)]
pub enum ReceivedRight {
    #[default]
    Nothing,
    InSlot(u8),
    NoFreeSlot,
}

impl ReceivedRight {
    const NO_FREE_SLOT: u64 = u64::MAX;

    pub fn to_number(self) -> u64 {
        match self {
            Self::Nothing => 0,
            Self::InSlot(slot) => u64::from(slot) + 1,
            Self::NoFreeSlot => Self::NO_FREE_SLOT,
        }
    }

    pub fn from_number(number: u64) -> Self {
        match number.checked_sub(1).map(u8::try_from) {
            None => Self::Nothing,
            Some(Ok(slot)) => Self::InSlot(slot),
            Some(Err(_)) => Self::NoFreeSlot,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(verus_keep_ghost, verus_verify)]
pub struct Delivery {
    pub status: Status,
    pub badge: Badge,
    pub message: Message,
    pub right: ReceivedRight,
}

impl Status {
    pub const ALL: [Self; 17] = [
        Self::Completed,
        Self::Denied,
        Self::PeerStopped,
        Self::Abandoned,
        Self::EndpointBusy,
        Self::NothingToReplyTo,
        Self::UnknownCall,
        Self::BadAddress,
        Self::AlreadyMapped,
        Self::QuotaReached,
        Self::OutOfMemory,
        Self::NotStopped,
        Self::NoFreeSlot,
        Self::TooManyPages,
        Self::DeadlinePassed,
        Self::Notified,
        Self::NoRandomness,
    ];

    pub fn from_number(number: u64) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|status| *status as u64 == number)
    }
}

#[cfg_attr(verus_keep_ghost, verus_verify)]
impl Delivery {
    pub const fn status_only(status: Status) -> Self {
        Self {
            status,
            badge: Badge(0),
            message: Message([0; MESSAGE_WORDS]),
            right: ReceivedRight::Nothing,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(verus_keep_ghost, verus_verify)]
pub enum Activity {
    #[default]
    Absent,
    Ready,
    Sending {
        endpoint: EndpointId,
    },
    Receiving {
        endpoint: EndpointId,
    },
    AwaitingReply {
        server: ProcessId,
    },
    WaitingForStop {
        process: ProcessId,
    },
    Paused,
    Stopped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(verus_keep_ghost, verus_verify)]
pub struct Process<const SLOTS: usize> {
    pub activity: Activity,
    pub capabilities: [Capability; SLOTS],
    pub outgoing: Parcel,
    pub outgoing_badge: Badge,
    pub owes_reply_to: Option<ProcessId>,
    pub delivery: Option<Delivery>,
}

#[cfg_attr(verus_keep_ghost, verus_verify)]
impl<const SLOTS: usize> Process<SLOTS> {
    #[must_use]
    #[cfg_attr(verus_keep_ghost, verus_spec(process =>
        ensures
            process.activity is Absent,
            process@.has_nothing(),
            process@.outgoing_badge == 0,
    ))]
    pub const fn absent() -> Self {
        Self {
            activity: Activity::Absent,
            capabilities: [Capability::Empty; SLOTS],
            outgoing: Parcel::EMPTY,
            outgoing_badge: Badge(0),
            owes_reply_to: None,
            delivery: None,
        }
    }
}

#[cfg_attr(verus_keep_ghost, verus_verify)]
impl<const SLOTS: usize> Process<SLOTS> {
    #[cfg_attr(verus_keep_ghost, verus_spec(live =>
        ensures
            live == self@.is_live(),
    ))]
    pub const fn is_live(&self) -> bool {
        !matches!(self.activity, Activity::Absent | Activity::Stopped)
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(found =>
        ensures
            found == self@.holds(messaging::Right::Receive { endpoint: endpoint.0 as nat }),
    ))]
    pub const fn can_receive_from(&self, endpoint: EndpointId) -> bool {
        let mut slot = 0;
        #[cfg_attr(verus_keep_ghost, verus_spec(
            invariant
                slot <= SLOTS,
                forall|earlier: int| 0 <= earlier < slot ==> #[trigger] self@.rights[earlier]
                    != Some(messaging::Right::Receive { endpoint: endpoint.0 as nat }),
            decreases SLOTS - slot,
        ))]
        while slot < SLOTS {
            if matches!(self.capabilities[slot], Capability::Receive { endpoint: held } if held.0 == endpoint.0)
            {
                #[cfg(verus_keep_ghost)]
                proof! { assert(self@.rights[slot as int] == self.capabilities@[slot as int]@); }
                return true;
            }
            slot += 1;
        }
        false
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(verus_keep_ghost, verus_verify)]
pub struct Endpoint<const PROCESSES: usize> {
    pub senders: WaitQueue<PROCESSES>,
    pub receiver: Option<ProcessId>,
}

#[cfg_attr(verus_keep_ghost, verus_verify)]
impl<const PROCESSES: usize> Endpoint<PROCESSES> {
    #[must_use]
    #[cfg_attr(verus_keep_ghost, verus_spec(endpoint =>
        ensures
            endpoint.senders.is_packed(),
            endpoint.senders@.len() == 0,
            endpoint.receiver is None,
    ))]
    pub const fn idle() -> Self {
        Self {
            senders: WaitQueue::empty(),
            receiver: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(verus_keep_ghost, verus_verify)]
pub enum SetupError {
    NoFreeProcess,
    TooManyCapabilities,
    UnknownObject,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(verus_keep_ghost, verus_verify)]
pub struct System<const PROCESSES: usize, const ENDPOINTS: usize, const SLOTS: usize> {
    pub processes: [Process<SLOTS>; PROCESSES],
    pub endpoints: [Endpoint<PROCESSES>; ENDPOINTS],
}

impl<const PROCESSES: usize, const ENDPOINTS: usize, const SLOTS: usize> Default
    for System<PROCESSES, ENDPOINTS, SLOTS>
{
    fn default() -> Self {
        Self::new()
    }
}

#[cfg_attr(verus_keep_ghost, verus_verify)]
impl<const PROCESSES: usize, const ENDPOINTS: usize, const SLOTS: usize>
    System<PROCESSES, ENDPOINTS, SLOTS>
{
    #[cfg_attr(verus_keep_ghost, verus_spec(system =>
        requires
            PROCESSES <= 256,
            ENDPOINTS <= 256,
            SLOTS <= 256,
        ensures
            system.is_valid(),
    ))]
    pub const fn new() -> Self {
        let system = Self {
            processes: [Process::absent(); PROCESSES],
            endpoints: [Endpoint::idle(); ENDPOINTS],
        };
        #[cfg(verus_keep_ghost)]
        proof! {
            assert forall|e: nat| (#[trigger] system@.senders[e]).len() == 0 by {}
            assert(system@.queues_match());
            assert(system@.debts_match());
        }
        system
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(created =>
        requires
            old(self).is_valid(),
        ensures
            final(self).is_valid(),
            created is Err ==> *final(self) == *old(self),
            created matches Ok(process) ==> {
                &&& process.0 < PROCESSES
                &&& old(self)@.processes[process.0 as nat].activity is Absent
                &&& final(self)@ =~~= old(self)@.start(
                    process.0 as nat, rights_of(granted@, SLOTS as nat))
            },
    ))]
    pub const fn create_process(
        &mut self,
        granted: &[Capability],
    ) -> Result<ProcessId, SetupError> {
        if granted.len() > SLOTS {
            return Err(SetupError::TooManyCapabilities);
        }
        if !Self::names_only_known_objects(granted) {
            return Err(SetupError::UnknownObject);
        }
        let mut index = 0;
        #[cfg_attr(verus_keep_ghost, verus_spec(
            invariant
                *self == *old(self),
                self.is_valid(),
                granted@.len() <= SLOTS,
                all_known(granted@, PROCESSES as nat, ENDPOINTS as nat),
            decreases PROCESSES - index,
        ))]
        while index < PROCESSES {
            if matches!(self.processes[index].activity, Activity::Absent) {
                let process = ProcessId::from_index(index);
                self.start(process, granted);
                return Ok(process);
            }
            index += 1;
        }
        Err(SetupError::NoFreeProcess)
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            old(self).is_valid(),
            stopped.0 < PROCESSES,
            old(self)@.processes[stopped.0 as nat].activity is Stopped,
            granted@.len() <= SLOTS,
            all_known(granted@, PROCESSES as nat, ENDPOINTS as nat),
        ensures
            final(self).is_valid(),
            final(self)@ =~~= old(self)@.start(
                stopped.0 as nat, rights_of(granted@, SLOTS as nat)),
    ))]
    pub fn restart(&mut self, stopped: ProcessId, granted: &[Capability]) {
        assert!(matches!(
            self.processes[stopped.0 as usize].activity,
            Activity::Stopped
        ));
        assert!(granted.len() <= SLOTS);
        assert!(Self::names_only_known_objects(granted));
        self.start(stopped, granted);
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            old(self).is_valid(),
            process.0 < PROCESSES,
            !old(self)@.processes[process.0 as nat].is_live(),
            granted@.len() <= SLOTS,
            all_known(granted@, PROCESSES as nat, ENDPOINTS as nat),
        ensures
            final(self).is_valid(),
            final(self)@ =~~= old(self)@.start(
                process.0 as nat, rights_of(granted@, SLOTS as nat)),
    ))]
    const fn start(&mut self, process: ProcessId, granted: &[Capability]) {
        #[cfg(verus_keep_ghost)]
        proof! {
            messaging::start_keeps_the_system_valid(
                self@, process.0 as nat, rights_of(granted@, SLOTS as nat));
        }
        let mut capabilities = [Capability::Empty; SLOTS];
        let mut slot = 0;
        #[cfg_attr(verus_keep_ghost, verus_spec(
            invariant
                slot <= granted@.len() <= SLOTS,
                forall|filled: int| 0 <= filled < slot
                    ==> #[trigger] capabilities@[filled] == granted@[filled],
                forall|empty: int| slot <= empty < SLOTS
                    ==> #[trigger] capabilities@[empty] == Capability::Empty,
            decreases granted@.len() - slot,
        ))]
        while slot < granted.len() {
            capabilities[slot] = granted[slot];
            slot += 1;
        }
        self.processes[process.0 as usize] = Process {
            activity: Activity::Ready,
            capabilities,
            outgoing: Parcel::EMPTY,
            outgoing_badge: Badge(0),
            owes_reply_to: None,
            delivery: None,
        };
        #[cfg(verus_keep_ghost)]
        proof! {
            let after = old(self)@.start(process.0 as nat, rights_of(granted@, SLOTS as nat));
            assert(self.processes@[process.0 as int]@ =~~= after.processes[process.0 as nat]);
            assert(self@ =~~= after);
            assert(knows_only(
                self@.processes[process.0 as nat], PROCESSES as nat, ENDPOINTS as nat));
            assert(is_tidy(self@, PROCESSES as nat, ENDPOINTS as nat));
        }
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(are_known =>
        ensures
            are_known == all_known(granted@, PROCESSES as nat, ENDPOINTS as nat),
    ))]
    pub const fn names_only_known_objects(granted: &[Capability]) -> bool {
        let mut slot = 0;
        #[cfg_attr(verus_keep_ghost, verus_spec(
            invariant
                slot <= granted@.len(),
                forall|earlier: int| 0 <= earlier < slot ==> is_known(
                    (#[trigger] granted@[earlier])@, PROCESSES as nat, ENDPOINTS as nat),
            decreases granted@.len() - slot,
        ))]
        while slot < granted.len() {
            if !Self::names_known_objects(&granted[slot]) {
                return false;
            }
            slot += 1;
        }
        true
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(known =>
        ensures
            known == is_known(capability@, PROCESSES as nat, ENDPOINTS as nat),
    ))]
    pub const fn names_known_objects(capability: &Capability) -> bool {
        match capability {
            Capability::Send { endpoint, .. } | Capability::Receive { endpoint } => {
                (endpoint.0 as usize) < ENDPOINTS
            }
            Capability::Supervise { process } => (process.0 as usize) < PROCESSES,
            Capability::Empty | Capability::PowerOff => true,
        }
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            old(self).is_valid(),
            old(self)@.may_act(server.0 as nat),
            server.0 < PROCESSES,
            is_known(parcel.right@, PROCESSES as nat, ENDPOINTS as nat),
        ensures
            final(self).is_valid(),
            ({
                let replied = old(self)@.reply(server.0 as nat, parcel.right@);
                final(self)@ =~~= match replied.right_in(server.0 as nat, slot as nat) {
                    Some(messaging::Right::Receive { endpoint })
                        => replied.receive(server.0 as nat, endpoint),
                    _ => replied,
                }
            }),
    ))]
    pub fn reply_and_receive(&mut self, server: ProcessId, slot: u64, parcel: Parcel) {
        self.reply(server, parcel);
        self.receive(server, slot);
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(packed =>
        requires
            self.is_well_formed(),
            sender.0 < PROCESSES,
        ensures
            attached == 0 ==> packed is Some && packed->0.right is Empty,
            attached > 0 ==> match packed {
                Some(parcel) => parcel.right@ is Some && parcel.right@
                    == self@.right_in(sender.0 as nat, (attached - 1) as nat),
                None => self@.right_in(sender.0 as nat, (attached - 1) as nat) is None,
            },
            packed is Some
                ==> is_known(packed->0.right@, PROCESSES as nat, ENDPOINTS as nat),
    ))]
    pub fn pack(&self, sender: ProcessId, message: Message, attached: u64) -> Option<Parcel> {
        #[cfg(verus_keep_ghost)]
        proof! {
            assert(knows_only(
                self@.processes[sender.0 as nat], PROCESSES as nat, ENDPOINTS as nat));
        }
        if attached == 0 {
            return Some(Parcel {
                message,
                right: Capability::Empty,
            });
        }
        match self.capability(sender, attached - 1) {
            Capability::Empty => None,
            right => Some(Parcel { message, right }),
        }
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(answer =>
        requires
            self.is_well_formed(),
            supervisor.0 < PROCESSES,
        ensures
            answer matches Ok(process) ==> {
                &&& process.0 < PROCESSES
                &&& self@.processes[process.0 as nat].activity is Stopped
                &&& self@.right_in(supervisor.0 as nat, slot as nat)
                    == Some(messaging::Right::Supervise { process: process.0 as nat })
            },
    ))]
    pub fn may_restart(&self, supervisor: ProcessId, slot: u64) -> Result<ProcessId, Status> {
        #[cfg(verus_keep_ghost)]
        proof! {
            assert(knows_only(
                self@.processes[supervisor.0 as nat], PROCESSES as nat, ENDPOINTS as nat));
        }
        let Capability::Supervise { process } = self.capability(supervisor, slot) else {
            return Err(Status::Denied);
        };
        if matches!(
            self.processes[process.0 as usize].activity,
            Activity::Stopped
        ) {
            Ok(process)
        } else {
            Err(Status::NotStopped)
        }
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(answer =>
        requires
            self.is_well_formed(),
            supervisor.0 < PROCESSES,
        ensures
            match answer {
                Ok(process) => {
                    &&& process.0 < PROCESSES
                    &&& self@.right_in(supervisor.0 as nat, slot as nat)
                        == Some(messaging::Right::Supervise { process: process.0 as nat })
                },
                Err(_) => !(self@.right_in(supervisor.0 as nat, slot as nat)
                    matches Some(messaging::Right::Supervise { .. })),
            },
    ))]
    pub fn supervised(&self, supervisor: ProcessId, slot: u64) -> Result<ProcessId, Status> {
        #[cfg(verus_keep_ghost)]
        proof! {
            assert(knows_only(
                self@.processes[supervisor.0 as nat], PROCESSES as nat, ENDPOINTS as nat));
        }
        match self.capability(supervisor, slot) {
            Capability::Supervise { process } => Ok(process),
            _ => Err(Status::Denied),
        }
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(next =>
        requires
            self.is_well_formed(),
            previous.0 < PROCESSES,
        ensures
            next matches Some(process) ==> {
                &&& self.is_most_urgent(process.0 as int, urgencies@, taken@)
                &&& comes_first(self.processes@, urgencies@, taken@, process.0 as int, previous.0 as int)
            },
            next is None ==> forall|p: int| 0 <= p < PROCESSES
                ==> !((#[trigger] self.processes@[p]).activity is Ready) || taken@[p],
    ))]
    pub const fn next_to_run_after(
        &self,
        previous: ProcessId,
        urgencies: &[Urgency; PROCESSES],
        taken: &[bool; PROCESSES],
    ) -> Option<ProcessId> {
        let mut candidate = previous.0 as usize;
        let mut passed = 0;
        let mut best: Option<ProcessId> = None;
        #[cfg_attr(verus_keep_ghost, verus_spec(
            invariant
                self.is_well_formed(),
                previous.0 < PROCESSES,
                passed <= PROCESSES,
                candidate == if previous.0 + passed < PROCESSES {
                    previous.0 + passed
                } else {
                    previous.0 + passed - PROCESSES
                },
                best matches Some(process) ==> {
                    &&& process.0 < PROCESSES
                    &&& self.processes@[process.0 as int].activity is Ready
                    &&& !taken@[process.0 as int]
                    &&& is_between(process.0 as int, previous.0 as int, passed as int, PROCESSES as int)
                    &&& comes_first(self.processes@, urgencies@, taken@, process.0 as int, previous.0 as int)
                },
                forall|p: int| is_between(p, previous.0 as int, passed as int, PROCESSES as int)
                    && (#[trigger] self.processes@[p]).activity is Ready && !taken@[p]
                    ==> best is Some && urgencies@[p].0 <= urgencies@[best.unwrap().0 as int].0,
            decreases PROCESSES - passed,
        ))]
        while passed < PROCESSES {
            candidate += 1;
            if candidate == PROCESSES {
                candidate = 0;
            }
            let is_ready =
                !taken[candidate] && matches!(self.processes[candidate].activity, Activity::Ready);
            let is_more_urgent = match best {
                Some(best) => urgencies[candidate].0 > urgencies[best.0 as usize].0,
                None => true,
            };
            if is_ready && is_more_urgent {
                best = Some(ProcessId::from_index(candidate));
            }
            passed += 1;
        }
        best
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(may_run =>
        requires
            self.is_well_formed(),
            process.0 < PROCESSES,
        ensures
            may_run <==> self.is_most_urgent(process.0 as int, urgencies@, taken@),
    ))]
    pub const fn may_run(
        &self,
        process: ProcessId,
        urgencies: &[Urgency; PROCESSES],
        taken: &[bool; PROCESSES],
    ) -> bool {
        if taken[process.0 as usize]
            || !matches!(self.processes[process.0 as usize].activity, Activity::Ready)
        {
            return false;
        }
        let urgency = urgencies[process.0 as usize].0;
        let mut other = 0;
        #[cfg_attr(verus_keep_ghost, verus_spec(
            invariant
                other <= PROCESSES,
                urgency == urgencies@[process.0 as int].0,
                forall|p: int| 0 <= p < other && (#[trigger] self.processes@[p]).activity is Ready && !taken@[p]
                    ==> urgencies@[p].0 <= urgency,
            decreases PROCESSES - other,
        ))]
        while other < PROCESSES {
            if urgencies[other].0 > urgency
                && !taken[other]
                && matches!(self.processes[other].activity, Activity::Ready)
            {
                return false;
            }
            other += 1;
        }
        true
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            process.0 < PROCESSES,
        ensures
            final(self)@ =~~= old(self)@,
            old(self).is_valid() ==> final(self).is_valid(),
    ))]
    pub const fn take_delivery(&mut self, process: ProcessId) -> Option<Delivery> {
        self.processes[process.0 as usize].delivery.take()
    }
}

#[cfg_attr(verus_keep_ghost, verus_verify)]
impl<const PROCESSES: usize, const ENDPOINTS: usize, const SLOTS: usize>
    System<PROCESSES, ENDPOINTS, SLOTS>
{
    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            process.0 < PROCESSES,
        ensures
            final(self).endpoints == old(self).endpoints,
            changes_only(old(self).processes@, final(self).processes@, process.0 as int),
            final(self).processes@[process.0 as int]@
                =~~= old(self).processes@[process.0 as int]@.woken(),
            final(self).processes@[process.0 as int].delivery == Some(delivery),
    ))]
    const fn wake(&mut self, process: ProcessId, delivery: Delivery) {
        let process = &mut self.processes[process.0 as usize];
        process.outgoing = Parcel::EMPTY;
        process.outgoing_badge = Badge(0);
        process.activity = Activity::Ready;
        process.delivery = Some(delivery);
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(held =>
        requires
            holder.0 < PROCESSES,
        ensures
            slot < SLOTS ==> held == self.processes@[holder.0 as int].capabilities@[slot as int],
            slot >= SLOTS ==> held is Empty,
    ))]
    pub fn capability(&self, holder: ProcessId, slot: u64) -> Capability {
        match usize::try_from(slot) {
            Ok(slot) if slot < SLOTS => self.processes[holder.0 as usize].capabilities[slot],
            _ => Capability::Empty,
        }
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(found =>
        ensures
            found == self@.has_live_receiver(endpoint.0 as nat),
    ))]
    pub const fn has_live_receiver(&self, endpoint: EndpointId) -> bool {
        let mut process = 0;
        #[cfg_attr(verus_keep_ghost, verus_spec(
            invariant
                process <= PROCESSES,
                forall|p: nat| p < process ==> !(#[trigger] self@.processes[p].is_live()
                    && self@.processes[p].holds(messaging::Right::Receive { endpoint: endpoint.0 as nat })),
            decreases PROCESSES - process,
        ))]
        while process < PROCESSES {
            if self.processes[process].is_live()
                && self.processes[process].can_receive_from(endpoint)
            {
                #[cfg(verus_keep_ghost)]
                proof! {
                    let p = process as nat;
                    assert(self@.processes[p].is_live() && self@.processes[p].holds(
                        messaging::Right::Receive { endpoint: endpoint.0 as nat }));
                }
                return true;
            }
            process += 1;
        }
        false
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            process.0 < PROCESSES,
        ensures
            final(self).endpoints == old(self).endpoints,
            changes_only(old(self).processes@, final(self).processes@, process.0 as int),
            final(self).processes@[process.0 as int]@ =~~= (messaging::Process {
                outgoing_right: None,
                outgoing_badge: 0,
                ..old(self).processes@[process.0 as int]@
            }),
    ))]
    const fn clear_outgoing(&mut self, process: ProcessId) {
        let process = &mut self.processes[process.0 as usize];
        process.outgoing = Parcel::EMPTY;
        process.outgoing_badge = Badge(0);
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            receiver.0 < PROCESSES,
            SLOTS <= 256,
        ensures
            final(self).endpoints == old(self).endpoints,
            changes_only(old(self).processes@, final(self).processes@, receiver.0 as int),
            final(self).processes@[receiver.0 as int]@
                =~~= old(self).processes@[receiver.0 as int]@.given(right@),
    ))]
    #[expect(clippy::cast_possible_truncation)]
    const fn store_right(&mut self, receiver: ProcessId, right: Capability) -> ReceivedRight {
        if matches!(right, Capability::Empty) {
            return ReceivedRight::Nothing;
        }
        let place = receiver.0 as usize;
        let mut slot = 0;
        #[cfg_attr(verus_keep_ghost, verus_spec(
            invariant
                place == receiver.0 < PROCESSES,
                slot <= SLOTS <= 256,
                *self == *old(self),
                forall|earlier: int| 0 <= earlier < slot
                    ==> #[trigger] self.processes@[place as int]@.rights[earlier] is Some,
            decreases SLOTS - slot,
        ))]
        while slot < SLOTS {
            if matches!(self.processes[place].capabilities[slot], Capability::Empty) {
                #[cfg(verus_keep_ghost)]
                proof! {
                    let before = self.processes@[place as int]@;
                    assert(messaging::first_free(before.rights, slot as int));
                    assert forall|other: int| messaging::first_free(before.rights, other) implies other == slot by {
                        assert(before.rights[slot as int] is None);
                        assert(before.rights[other] is None);
                    }
                }
                self.processes[place].capabilities[slot] = right;
                #[cfg(verus_keep_ghost)]
                proof! {
                    assert(self.processes@[place as int]@.rights
                        =~= old(self).processes@[place as int]@.rights.update(slot as int, right@));
                }
                return ReceivedRight::InSlot(slot as u8);
            }
            slot += 1;
        }
        ReceivedRight::NoFreeSlot
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            receiver.0 < PROCESSES,
            SLOTS <= 256,
        ensures
            final(self).endpoints == old(self).endpoints,
            changes_only(old(self).processes@, final(self).processes@, receiver.0 as int),
            final(self).processes@[receiver.0 as int]@
                =~~= old(self).processes@[receiver.0 as int]@.woken().given(parcel.right@),
            got(final(self).processes@[receiver.0 as int], badge.0 as nat, parcel.message),
    ))]
    const fn deliver(&mut self, receiver: ProcessId, badge: Badge, parcel: Parcel) {
        let right = self.store_right(receiver, parcel.right);
        self.wake(
            receiver,
            Delivery {
                status: Status::Completed,
                badge,
                message: parcel.message,
                right,
            },
        );
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            caller.0 < PROCESSES,
            server.0 < PROCESSES,
            caller.0 != server.0,
            SLOTS <= 256,
        ensures
            final(self).endpoints == old(self).endpoints,
            final(self)@ =~~= old(self)@.hand_over(caller.0 as nat, server.0 as nat),
            got(
                final(self).processes@[server.0 as int],
                old(self).processes@[caller.0 as int].outgoing_badge.0 as nat,
                old(self).processes@[caller.0 as int].outgoing.message,
            ),
            final(self).leaves_others_alone(
                old(self), seq![Some(caller.0 as nat), Some(server.0 as nat)]),
    ))]
    const fn hand_over(&mut self, caller: ProcessId, server: ProcessId) {
        let sender = &mut self.processes[caller.0 as usize];
        sender.activity = Activity::AwaitingReply { server };
        let badge = sender.outgoing_badge;
        let parcel = sender.outgoing;
        self.clear_outgoing(caller);
        self.processes[server.0 as usize].owes_reply_to = Some(caller);
        self.deliver(server, badge, parcel);
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            old(self).is_valid(),
            old(self)@.may_act(caller.0 as nat),
            caller.0 < PROCESSES,
            is_known(parcel.right@, PROCESSES as nat, ENDPOINTS as nat),
        ensures
            final(self).is_valid(),
            final(self)@ =~~= match old(self)@.right_in(caller.0 as nat, slot as nat) {
                Some(messaging::Right::Send { endpoint, badge })
                    => old(self)@.call(caller.0 as nat, endpoint, badge, parcel.right@),
                _ => old(self)@,
            },
            old(self).receiver_named_by(caller.0 as nat, slot as nat) matches Some(server) ==> got(
                final(self).processes@[server as int],
                old(self).badge_named_by(caller.0 as nat, slot as nat),
                parcel.message,
            ),
            final(self).processes@[caller.0 as int].activity is Sending
                ==> final(self).processes@[caller.0 as int].outgoing == parcel,
            final(self).leaves_others_alone(old(self), seq![
                Some(caller.0 as nat),
                old(self).receiver_named_by(caller.0 as nat, slot as nat),
            ]),
    ))]
    pub fn call(&mut self, caller: ProcessId, slot: u64, parcel: Parcel) {
        #[cfg(verus_keep_ghost)]
        proof! { assert(self@.processes[caller.0 as nat].activity is Ready); }
        let Capability::Send { endpoint, badge } = self.capability(caller, slot) else {
            self.wake(caller, Delivery::status_only(Status::Denied));
            #[cfg(verus_keep_ghost)]
            proof! { assert(self@ =~~= old(self)@); }
            return;
        };
        #[cfg(verus_keep_ghost)]
        proof! {
            let held = self@.right_in(caller.0 as nat, slot as nat);
            assert(held == Some(messaging::Right::Send {
                endpoint: endpoint.0 as nat,
                badge: badge.0 as nat,
            }));
            assert(self@.processes[caller.0 as nat].rights[slot as int] == held);
            assert(is_known(held, PROCESSES as nat, ENDPOINTS as nat));
            messaging::call_keeps_the_system_valid(
                self@, caller.0 as nat, endpoint.0 as nat, badge.0 as nat, parcel.right@);
        }
        let receiver = self.endpoints[endpoint.0 as usize].receiver;
        #[cfg(verus_keep_ghost)]
        proof! {
            if let Some(server) = receiver {
                assert(self@.receivers[endpoint.0 as nat] == Some(server.0 as nat));
                assert(self@.processes[server.0 as nat].activity
                    == messaging::receiving(endpoint.0 as nat));
                assert(self@.may_wait(server.0 as nat));
                assert(self@.processes[server.0 as nat].is_live());
            }
        }
        if receiver.is_none() && !self.has_live_receiver(endpoint) {
            self.wake(caller, Delivery::status_only(Status::PeerStopped));
            #[cfg(verus_keep_ghost)]
            proof! {
                assert(self@ =~~= old(self)@);
                if let Some(server) = old(self)@.receivers[endpoint.0 as nat] {
                    assert(old(self)@.processes[server].activity
                        == messaging::receiving(endpoint.0 as nat));
                    assert(old(self)@.may_wait(server));
                }
            }
            return;
        }
        let sender = &mut self.processes[caller.0 as usize];
        sender.outgoing = parcel;
        sender.outgoing_badge = badge;
        if let Some(server) = receiver {
            #[cfg(verus_keep_ghost)]
            proof! {
                assert(old(self)@.receivers[endpoint.0 as nat] == Some(server.0 as nat));
                assert(old(self)@.processes[server.0 as nat].activity is Receiving);
            }
            self.endpoints[endpoint.0 as usize].receiver = None;
            self.hand_over(caller, server);
            #[cfg(verus_keep_ghost)]
            proof! {
                let after = old(self)@.call(
                    caller.0 as nat, endpoint.0 as nat, badge.0 as nat, parcel.right@);
                assert(self@ =~~= after);
                assert(self@.processes[caller.0 as nat].activity is AwaitingReply);
                assert(self.processes@[caller.0 as int]@.activity is AwaitingReply);
                given_is_known(old(self)@.processes[server.0 as nat].woken(), parcel.right@,
                    PROCESSES as nat, ENDPOINTS as nat);
                assert(is_tidy(self@, PROCESSES as nat, ENDPOINTS as nat));
            }
        } else {
            #[cfg(verus_keep_ghost)]
            proof! {
                a_sender_finds_room(old(self)@, caller.0 as nat, endpoint.0 as nat, PROCESSES as nat);
            }
            if self.endpoints[endpoint.0 as usize]
                .senders
                .push_last(caller)
            {
                self.processes[caller.0 as usize].activity = Activity::Sending { endpoint };
                #[cfg(verus_keep_ghost)]
                proof! {
                    let after = old(self)@.call(
                        caller.0 as nat, endpoint.0 as nat, badge.0 as nat, parcel.right@);
                    assert(self@ =~~= after);
                    assert(is_tidy(self@, PROCESSES as nat, ENDPOINTS as nat));
                }
            } else {
                self.wake(caller, Delivery::status_only(Status::EndpointBusy));
            }
        }
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            old(self).is_valid(),
            old(self)@.may_act(server.0 as nat),
            server.0 < PROCESSES,
            is_known(parcel.right@, PROCESSES as nat, ENDPOINTS as nat),
        ensures
            final(self).is_valid(),
            final(self)@ =~~= old(self)@.reply(server.0 as nat, parcel.right@),
            old(self)@.processes[server.0 as nat].owes_reply_to matches Some(client)
                ==> got(final(self).processes@[client as int], 0, parcel.message),
            final(self).leaves_others_alone(old(self), seq![
                Some(server.0 as nat),
                old(self)@.processes[server.0 as nat].owes_reply_to,
            ]),
    ))]
    pub const fn reply(&mut self, server: ProcessId, parcel: Parcel) -> Status {
        #[cfg(verus_keep_ghost)]
        proof! {
            messaging::reply_keeps_the_system_valid(self@, server.0 as nat, parcel.right@);
        }
        let Some(client) = self.processes[server.0 as usize].owes_reply_to else {
            return Status::NothingToReplyTo;
        };
        #[cfg(verus_keep_ghost)]
        proof! {
            assert(self@.processes[server.0 as nat].owes_reply_to == Some(client.0 as nat));
            assert(self@.processes[client.0 as nat].activity is AwaitingReply);
            given_is_known(self@.processes[client.0 as nat].woken(), parcel.right@,
                PROCESSES as nat, ENDPOINTS as nat);
        }
        self.processes[server.0 as usize].owes_reply_to = None;
        self.deliver(client, Badge(0), parcel);
        #[cfg(verus_keep_ghost)]
        proof! {
            assert(self@ =~~= old(self)@.reply(server.0 as nat, parcel.right@));
            assert(is_tidy(self@, PROCESSES as nat, ENDPOINTS as nat));
        }
        Status::Completed
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            old(self).is_valid(),
            old(self)@.may_act(server.0 as nat),
            server.0 < PROCESSES,
        ensures
            final(self).is_well_formed(),
            final(self).endpoints == old(self).endpoints,
            final(self)@ =~~= old(self)@.reply(server.0 as nat, None),
            final(self).leaves_others_alone(old(self), seq![
                Some(server.0 as nat),
                old(self)@.processes[server.0 as nat].owes_reply_to,
            ]),
    ))]
    const fn release_client_of(&mut self, server: ProcessId, reason: Status) {
        if let Some(client) = self.processes[server.0 as usize].owes_reply_to {
            #[cfg(verus_keep_ghost)]
            proof! {
                assert(self@.processes[server.0 as nat].owes_reply_to == Some(client.0 as nat));
                assert(self@.processes[client.0 as nat].activity is AwaitingReply);
            }
            self.processes[server.0 as usize].owes_reply_to = None;
            self.wake(client, Delivery::status_only(reason));
            #[cfg(verus_keep_ghost)]
            proof! {
                let woken = old(self)@.processes[client.0 as nat].woken();
                assert(woken.given(None) =~~= woken);
                assert(client.0 != server.0);
                assert(self@ =~~= old(self)@.reply(server.0 as nat, None));
                assert(is_tidy(self@, PROCESSES as nat, ENDPOINTS as nat));
            }
        }
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            old(self).is_valid(),
            old(self)@.may_act(server.0 as nat),
            server.0 < PROCESSES,
        ensures
            final(self).is_valid(),
            final(self)@ =~~= match old(self)@.right_in(server.0 as nat, slot as nat) {
                Some(messaging::Right::Receive { endpoint })
                    => old(self)@.receive(server.0 as nat, endpoint),
                _ => old(self)@,
            },
            old(self).sender_waiting_for(server.0 as nat, slot as nat) matches Some(caller) ==> got(
                final(self).processes@[server.0 as int],
                old(self).processes@[caller as int].outgoing_badge.0 as nat,
                old(self).processes@[caller as int].outgoing.message,
            ),
            final(self).leaves_others_alone(old(self), seq![
                Some(server.0 as nat),
                old(self)@.processes[server.0 as nat].owes_reply_to,
                old(self).sender_waiting_for(server.0 as nat, slot as nat),
            ]),
    ))]
    pub fn receive(&mut self, server: ProcessId, slot: u64) {
        #[cfg(verus_keep_ghost)]
        proof! { assert(self@.processes[server.0 as nat].activity is Ready); }
        let Capability::Receive { endpoint } = self.capability(server, slot) else {
            self.wake(server, Delivery::status_only(Status::Denied));
            #[cfg(verus_keep_ghost)]
            proof! { assert(self@ =~~= old(self)@); }
            return;
        };
        #[cfg(verus_keep_ghost)]
        proof! {
            let held = self@.right_in(server.0 as nat, slot as nat);
            assert(held == Some(messaging::Right::Receive { endpoint: endpoint.0 as nat }));
            assert(self@.processes[server.0 as nat].rights[slot as int] == held);
            assert(is_known(held, PROCESSES as nat, ENDPOINTS as nat));
            messaging::receive_keeps_the_system_valid(
                self@, server.0 as nat, endpoint.0 as nat);
            messaging::reply_keeps_the_system_valid(self@, server.0 as nat, None);
        }
        if self.endpoints[endpoint.0 as usize].receiver.is_some() {
            self.wake(server, Delivery::status_only(Status::EndpointBusy));
            #[cfg(verus_keep_ghost)]
            proof! { assert(self@ =~~= old(self)@); }
            return;
        }
        self.release_client_of(server, Status::Abandoned);
        if let Some(caller) = self.endpoints[endpoint.0 as usize].senders.pop_first() {
            #[cfg(verus_keep_ghost)]
            proof! {
                let released = old(self)@.reply(server.0 as nat, None);
                let queue = released.senders[endpoint.0 as nat];
                assert(queue.contains(queue[0]));
                assert(released.processes[caller.0 as nat].activity
                    == messaging::sending(endpoint.0 as nat));
                given_is_known(
                    released.processes[server.0 as nat].woken(),
                    released.processes[caller.0 as nat].outgoing_right,
                    PROCESSES as nat, ENDPOINTS as nat);
            }
            self.hand_over(caller, server);
            #[cfg(verus_keep_ghost)]
            proof! {
                assert(self@ =~~= old(self)@.receive(server.0 as nat, endpoint.0 as nat));
                assert(is_tidy(self@, PROCESSES as nat, ENDPOINTS as nat));
            }
        } else {
            self.endpoints[endpoint.0 as usize].receiver = Some(server);
            self.processes[server.0 as usize].activity = Activity::Receiving { endpoint };
            #[cfg(verus_keep_ghost)]
            proof! {
                assert(self@ =~~= old(self)@.receive(server.0 as nat, endpoint.0 as nat));
                assert(is_tidy(self@, PROCESSES as nat, ENDPOINTS as nat));
            }
        }
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            old(self).is_valid(),
            server.0 < PROCESSES,
        ensures
            final(self).is_valid(),
            final(self)@ =~~= old(self)@.stop_receiving(server.0 as nat),
    ))]
    pub const fn stop_receiving(&mut self, server: ProcessId, reason: Status) {
        #[cfg(verus_keep_ghost)]
        proof! { messaging::stop_receiving_keeps_the_system_valid(self@, server.0 as nat); }
        let Activity::Receiving { endpoint } = self.processes[server.0 as usize].activity else {
            return;
        };
        #[cfg(verus_keep_ghost)]
        proof! {
            assert(self@.processes[server.0 as nat].activity
                == messaging::receiving(endpoint.0 as nat));
            assert(self@.receivers[endpoint.0 as nat] == Some(server.0 as nat));
        }
        self.endpoints[endpoint.0 as usize].receiver = None;
        self.wake(server, Delivery::status_only(reason));
        #[cfg(verus_keep_ghost)]
        proof! {
            assert(self@ =~~= old(self)@.stop_receiving(server.0 as nat));
            assert(is_tidy(self@, PROCESSES as nat, ENDPOINTS as nat));
        }
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            old(self).is_valid(),
            caller.0 < PROCESSES,
        ensures
            final(self).is_valid(),
            final(self)@ =~~= old(self)@.stop_calling(caller.0 as nat),
    ))]
    pub const fn stop_calling(&mut self, caller: ProcessId, reason: Status) {
        #[cfg(verus_keep_ghost)]
        proof! { messaging::stop_calling_keeps_the_system_valid(self@, caller.0 as nat); }
        match self.processes[caller.0 as usize].activity {
            Activity::AwaitingReply { server } => {
                #[cfg(verus_keep_ghost)]
                proof! {
                    assert(self@.processes[caller.0 as nat].activity
                        == (messaging::Activity::AwaitingReply { server: server.0 as nat }));
                    assert(self@.processes[server.0 as nat].owes_reply_to == Some(caller.0 as nat));
                }
                self.processes[server.0 as usize].owes_reply_to = None;
            }
            Activity::Sending { endpoint } => {
                #[cfg(verus_keep_ghost)]
                proof! {
                    assert(self@.processes[caller.0 as nat].activity
                        == messaging::sending(endpoint.0 as nat));
                    assert(self@.senders[endpoint.0 as nat].contains(caller.0 as nat));
                    assert(self@.senders[endpoint.0 as nat].no_duplicates());
                }
                self.endpoints[endpoint.0 as usize].senders.remove(caller);
            }
            _ => return,
        }
        self.wake(caller, Delivery::status_only(reason));
        #[cfg(verus_keep_ghost)]
        proof! {
            assert(self@ =~~= old(self)@.stop_calling(caller.0 as nat));
            assert(is_tidy(self@, PROCESSES as nat, ENDPOINTS as nat));
        }
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            old(self).is_valid(),
            old(self)@.may_act(process.0 as nat),
            process.0 < PROCESSES,
        ensures
            final(self).is_valid(),
            final(self)@ =~~= old(self)@.pause(process.0 as nat),
            final(self).leaves_others_alone(old(self), seq![Some(process.0 as nat)]),
    ))]
    pub const fn pause(&mut self, process: ProcessId) {
        #[cfg(verus_keep_ghost)]
        proof! { messaging::pause_keeps_the_system_valid(self@, process.0 as nat); }
        self.processes[process.0 as usize].activity = Activity::Paused;
        #[cfg(verus_keep_ghost)]
        proof! {
            assert(self@ =~~= old(self)@.pause(process.0 as nat));
            assert(seq![Some(process.0 as nat)][0] == Some(process.0 as nat));
            assert(is_tidy(self@, PROCESSES as nat, ENDPOINTS as nat));
        }
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            old(self).is_valid(),
            process.0 < PROCESSES,
        ensures
            final(self).is_valid(),
            final(self)@ =~~= old(self)@.resume(process.0 as nat),
            final(self).leaves_others_alone(old(self), seq![Some(process.0 as nat)]),
    ))]
    pub const fn resume(&mut self, process: ProcessId, reason: Status) {
        #[cfg(verus_keep_ghost)]
        proof! { messaging::resume_keeps_the_system_valid(self@, process.0 as nat); }
        if !matches!(
            self.processes[process.0 as usize].activity,
            Activity::Paused
        ) {
            return;
        }
        self.wake(process, Delivery::status_only(reason));
        #[cfg(verus_keep_ghost)]
        proof! {
            assert(self@ =~~= old(self)@.resume(process.0 as nat));
            assert(seq![Some(process.0 as nat)][0] == Some(process.0 as nat));
            assert(is_tidy(self@, PROCESSES as nat, ENDPOINTS as nat));
        }
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            old(self).is_valid(),
            old(self)@.may_act(supervisor.0 as nat),
            supervisor.0 < PROCESSES,
        ensures
            final(self).is_valid(),
            final(self)@ =~~= match old(self)@.right_in(supervisor.0 as nat, slot as nat) {
                Some(messaging::Right::Supervise { process })
                    => old(self)@.wait_for_stop(supervisor.0 as nat, process),
                _ => old(self)@,
            },
    ))]
    pub fn wait_for_stop(&mut self, supervisor: ProcessId, slot: u64) {
        #[cfg(verus_keep_ghost)]
        proof! { assert(self@.processes[supervisor.0 as nat].activity is Ready); }
        let Capability::Supervise { process } = self.capability(supervisor, slot) else {
            self.wake(supervisor, Delivery::status_only(Status::Denied));
            #[cfg(verus_keep_ghost)]
            proof! { assert(self@ =~~= old(self)@); }
            return;
        };
        #[cfg(verus_keep_ghost)]
        proof! {
            let held = self@.right_in(supervisor.0 as nat, slot as nat);
            assert(held == Some(messaging::Right::Supervise { process: process.0 as nat }));
            assert(self@.processes[supervisor.0 as nat].rights[slot as int] == held);
            assert(is_known(held, PROCESSES as nat, ENDPOINTS as nat));
            messaging::wait_for_stop_keeps_the_system_valid(
                self@, supervisor.0 as nat, process.0 as nat);
        }
        if self.processes[process.0 as usize].is_live() {
            self.processes[supervisor.0 as usize].activity = Activity::WaitingForStop { process };
        } else {
            self.wake(supervisor, Delivery::status_only(Status::Completed));
        }
        #[cfg(verus_keep_ghost)]
        proof! {
            assert(self@ =~~= old(self)@.wait_for_stop(supervisor.0 as nat, process.0 as nat));
            assert(is_tidy(self@, PROCESSES as nat, ENDPOINTS as nat));
        }
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            old(self).is_valid(),
            old(self)@.may_act(owner.0 as nat),
            owner.0 < PROCESSES,
        ensures
            final(self).is_valid(),
            final(self)@ =~~= match old(self)@.right_in(owner.0 as nat, slot as nat) {
                Some(messaging::Right::Receive { endpoint })
                    => old(self)@.create_send_right(owner.0 as nat, endpoint, badge.0 as nat),
                _ => old(self)@,
            },
    ))]
    pub fn create_send_right(
        &mut self,
        owner: ProcessId,
        slot: u64,
        badge: Badge,
    ) -> Result<ReceivedRight, Status> {
        let Capability::Receive { endpoint } = self.capability(owner, slot) else {
            return Err(Status::Denied);
        };
        let created = Capability::Send { endpoint, badge };
        #[cfg(verus_keep_ghost)]
        proof! {
            let held = self@.right_in(owner.0 as nat, slot as nat);
            assert(held == Some(messaging::Right::Receive { endpoint: endpoint.0 as nat }));
            assert(self@.processes[owner.0 as nat].rights[slot as int] == held);
            assert(is_known(held, PROCESSES as nat, ENDPOINTS as nat));
            messaging::create_send_right_keeps_the_system_valid(
                self@, owner.0 as nat, endpoint.0 as nat, badge.0 as nat);
            given_is_known(self@.processes[owner.0 as nat], created@,
                PROCESSES as nat, ENDPOINTS as nat);
        }
        let stored = self.store_right(owner, created);
        #[cfg(verus_keep_ghost)]
        proof! {
            assert(self@ =~~= old(self)@.create_send_right(
                owner.0 as nat, endpoint.0 as nat, badge.0 as nat));
            assert(is_tidy(self@, PROCESSES as nat, ENDPOINTS as nat));
        }
        match stored {
            ReceivedRight::NoFreeSlot => Err(Status::NoFreeSlot),
            stored => Ok(stored),
        }
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            old(self).is_valid(),
            old(self)@.may_act(owner.0 as nat),
            owner.0 < PROCESSES,
        ensures
            final(self).is_valid(),
            final(self)@ =~~= match old(self)@.right_in(owner.0 as nat, slot as nat) {
                Some(_) => old(self)@.drop_right(owner.0 as nat, slot as int),
                None => old(self)@,
            },
    ))]
    pub fn drop_right(&mut self, owner: ProcessId, slot: u64) -> Status {
        let dropped = self.capability(owner, slot);
        let Ok(slot) = usize::try_from(slot) else {
            return Status::Denied;
        };
        if matches!(dropped, Capability::Empty) {
            return Status::Denied;
        }
        #[cfg(verus_keep_ghost)]
        proof! {
            assert(self@.processes[owner.0 as nat].rights[slot as int] == dropped@);
            assert(is_known(dropped@, PROCESSES as nat, ENDPOINTS as nat));
            messaging::drop_right_keeps_the_system_valid(self@, owner.0 as nat, slot as int);
            only_the_dropped_receiver_orphans(self@, owner.0 as nat, slot as int);
        }
        self.processes[owner.0 as usize].capabilities[slot] = Capability::Empty;
        #[cfg(verus_keep_ghost)]
        proof! {
            let process = old(self)@.processes[owner.0 as nat];
            assert(self@ =~~= old(self)@.with(owner.0 as nat, messaging::Process {
                rights: process.rights.update(slot as int, None),
                ..process
            }));
            assert(is_tidy(self@, PROCESSES as nat, ENDPOINTS as nat));
        }
        if let Capability::Receive { endpoint } = dropped {
            self.release_senders_without_receiver(endpoint);
        }
        #[cfg(verus_keep_ghost)]
        proof! {
            assert(self@ =~~= old(self)@.drop_right(owner.0 as nat, slot as int));
        }
        Status::Completed
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            old(self).is_well_formed(),
            old(self)@.queues_match(),
            endpoint.0 < ENDPOINTS,
        ensures
            final(self).is_well_formed(),
            final(self)@ =~~= with_endpoint_released(old(self)@, endpoint.0 as nat),
    ))]
    const fn release_senders_without_receiver(&mut self, endpoint: EndpointId) {
        if self.has_live_receiver(endpoint) {
            return;
        }
        let mut is_released = true;
        #[cfg_attr(verus_keep_ghost, verus_spec(
            invariant
                self.is_well_formed(),
                endpoint.0 < ENDPOINTS,
                old(self)@.queues_match(),
                forall|p: nat| p >= PROCESSES
                    ==> (#[trigger] old(self)@.processes[p]).activity is Absent,
                is_partly_released(old(self)@, self@, endpoint.0 as nat),
                !is_released ==> self@.senders[endpoint.0 as nat].len() == 0,
            decreases self@.senders[endpoint.0 as nat].len(), is_released as int,
        ))]
        while is_released {
            #[cfg(verus_keep_ghost)]
            proof! {
                releasing_one_more_is_partly_released(old(self)@, self@, endpoint.0 as nat);
            }
            is_released = self.release_first_sender(endpoint);
        }
        #[cfg(verus_keep_ghost)]
        proof! {
            let all = old(self)@.senders[endpoint.0 as nat];
            assert forall|p: nat| old(self)@.processes[p].activity
                == messaging::sending(endpoint.0 as nat) implies #[trigger] self@.processes[p]
                == old(self)@.processes[p].woken() by {
                assert(all.contains(p));
                assert(all[all.index_of(p)] == p);
            }
            assert(self@ =~~= with_endpoint_released(old(self)@, endpoint.0 as nat));
        }
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(is_released =>
        requires
            old(self).is_well_formed(),
            endpoint.0 < ENDPOINTS,
            old(self)@.senders[endpoint.0 as nat].len() > 0
                ==> old(self)@.senders[endpoint.0 as nat][0] < PROCESSES,
        ensures
            final(self).is_well_formed(),
            is_released == (old(self)@.senders[endpoint.0 as nat].len() > 0),
            !is_released ==> final(self)@ =~~= old(self)@,
            is_released ==> final(self)@ =~~= with_first_released(old(self)@, endpoint.0 as nat),
    ))]
    const fn release_first_sender(&mut self, endpoint: EndpointId) -> bool {
        let Some(sender) = self.endpoints[endpoint.0 as usize].senders.pop_first() else {
            #[cfg(verus_keep_ghost)]
            proof! { assert(self@ =~~= old(self)@); }
            return false;
        };
        self.wake(sender, Delivery::status_only(Status::PeerStopped));
        #[cfg(verus_keep_ghost)]
        proof! {
            assert(self@ =~~= with_first_released(old(self)@, endpoint.0 as nat));
            assert(is_tidy(self@, PROCESSES as nat, ENDPOINTS as nat));
        }
        true
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            old(self).is_valid(),
            old(self)@.processes[stopped.0 as nat].is_live(),
            stopped.0 < PROCESSES,
        ensures
            final(self).is_valid(),
            final(self)@ =~~= old(self)@.stop(stopped.0 as nat),
    ))]
    pub const fn stop(&mut self, stopped: ProcessId) {
        #[cfg(verus_keep_ghost)]
        proof! {
            messaging::stop_keeps_the_system_valid(self@, stopped.0 as nat);
            messaging::without_keeps_queues_matching(self@, stopped.0 as nat);
            assert(self@.without(stopped.0 as nat)
                =~~= released_up_to(self@.without(stopped.0 as nat), 0));
        }
        self.detach_every_process_from(stopped);
        self.remove_from_every_endpoint(stopped);
        let mut endpoint = 0;
        #[cfg_attr(verus_keep_ghost, verus_spec(
            invariant
                endpoint <= ENDPOINTS <= 256,
                self.is_well_formed(),
                old(self)@.without(stopped.0 as nat).queues_match(),
                self@ == released_up_to(old(self)@.without(stopped.0 as nat), endpoint as nat),
            decreases ENDPOINTS - endpoint,
        ))]
        while endpoint < ENDPOINTS {
            #[cfg(verus_keep_ghost)]
            proof! {
                releasing_the_next_endpoint(
                    old(self)@.without(stopped.0 as nat), endpoint as nat);
            }
            self.release_senders_without_receiver(EndpointId::from_index(endpoint));
            endpoint += 1;
        }
        #[cfg(verus_keep_ghost)]
        proof! {
            releasing_every_endpoint(old(self)@.without(stopped.0 as nat), ENDPOINTS as nat);
        }
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            old(self).is_well_formed(),
            stopped.0 < PROCESSES,
        ensures
            final(self).is_well_formed(),
            final(self).endpoints == old(self).endpoints,
            final(self)@.processes =~~= old(self)@.without(stopped.0 as nat).processes,
    ))]
    const fn detach_every_process_from(&mut self, stopped: ProcessId) {
        let mut process = 0;
        #[cfg_attr(verus_keep_ghost, verus_spec(
            invariant
                process <= PROCESSES <= 256,
                old(self).is_well_formed(),
                self.endpoints == old(self).endpoints,
                forall|p: int| 0 <= p < process ==> (#[trigger] self.processes@[p])@
                    == old(self)@.without(stopped.0 as nat).processes[p as nat],
                forall|p: int| process <= p < PROCESSES
                    ==> #[trigger] self.processes@[p] == old(self).processes@[p],
            decreases PROCESSES - process,
        ))]
        while process < PROCESSES {
            self.detach_from(ProcessId::from_index(process), stopped);
            #[cfg(verus_keep_ghost)]
            proof! {
                assert(old(self)@.processes[process as nat] == old(self).processes@[process as int]@);
                assert(self.processes@[process as int]@
                    =~~= old(self)@.without(stopped.0 as nat).processes[process as nat]);
            }
            process += 1;
        }
        #[cfg(verus_keep_ghost)]
        proof! {
            let after = old(self)@.without(stopped.0 as nat);
            assert(self@.processes =~~= after.processes);
            assert(is_tidy(old(self)@, PROCESSES as nat, ENDPOINTS as nat));
            assert forall|p: nat| knows_only(
                #[trigger] self@.processes[p], PROCESSES as nat, ENDPOINTS as nat) by {
                assert(knows_only(old(self)@.processes[p], PROCESSES as nat, ENDPOINTS as nat));
            }
            assert(is_tidy(self@, PROCESSES as nat, ENDPOINTS as nat));
        }
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            process.0 < PROCESSES,
        ensures
            final(self).endpoints == old(self).endpoints,
            changes_only(old(self).processes@, final(self).processes@, process.0 as int),
            final(self).processes@[process.0 as int]@ =~~= detached(
                old(self).processes@[process.0 as int]@, process.0 as nat, stopped.0 as nat),
    ))]
    const fn detach_from(&mut self, process: ProcessId, stopped: ProcessId) {
        let place = process.0 as usize;
        if process.0 == stopped.0 {
            self.processes[place] = Process {
                activity: Activity::Stopped,
                capabilities: [Capability::Empty; SLOTS],
                outgoing: Parcel::EMPTY,
                outgoing_badge: Badge(0),
                owes_reply_to: None,
                delivery: None,
            };
            return;
        }
        if matches!(self.processes[place].owes_reply_to, Some(client) if client.0 == stopped.0) {
            self.processes[place].owes_reply_to = None;
        }
        match self.processes[place].activity {
            Activity::AwaitingReply { server } if server.0 == stopped.0 => {
                self.wake(process, Delivery::status_only(Status::PeerStopped));
            }
            Activity::WaitingForStop { process: watched } if watched.0 == stopped.0 => {
                self.wake(process, Delivery::status_only(Status::Completed));
            }
            _ => {}
        }
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            old(self).is_well_formed(),
            forall|e: nat| (#[trigger] old(self)@.senders[e]).no_duplicates(),
        ensures
            final(self).is_well_formed(),
            final(self).processes == old(self).processes,
            final(self)@.senders =~~= old(self)@.without(stopped.0 as nat).senders,
            final(self)@.receivers =~~= old(self)@.without(stopped.0 as nat).receivers,
    ))]
    const fn remove_from_every_endpoint(&mut self, stopped: ProcessId) {
        let mut endpoint = 0;
        #[cfg_attr(verus_keep_ghost, verus_spec(
            invariant
                endpoint <= ENDPOINTS,
                old(self).is_well_formed(),
                self.processes == old(self).processes,
                forall|e: nat| (#[trigger] old(self)@.senders[e]).no_duplicates(),
                forall|e: int| 0 <= e < ENDPOINTS
                    ==> (#[trigger] self.endpoints@[e]).senders.is_packed(),
                forall|e: int| 0 <= e < endpoint ==> (#[trigger] self.endpoints@[e]).senders@
                    == old(self)@.without(stopped.0 as nat).senders[e as nat]
                    && name(self.endpoints@[e].receiver)
                        == old(self)@.without(stopped.0 as nat).receivers[e as nat],
                forall|e: int| endpoint <= e < ENDPOINTS
                    ==> #[trigger] self.endpoints@[e] == old(self).endpoints@[e],
            decreases ENDPOINTS - endpoint,
        ))]
        while endpoint < ENDPOINTS {
            #[cfg(verus_keep_ghost)]
            proof! {
                assert(old(self)@.senders[endpoint as nat]
                    == self.endpoints@[endpoint as int].senders@);
            }
            self.endpoints[endpoint].senders.remove(stopped);
            if matches!(self.endpoints[endpoint].receiver, Some(waiting) if waiting.0 == stopped.0)
            {
                self.endpoints[endpoint].receiver = None;
            }
            endpoint += 1;
        }
        #[cfg(verus_keep_ghost)]
        proof! {
            assert(self@.processes =~~= old(self)@.processes);
            assert(is_tidy(self@, PROCESSES as nat, ENDPOINTS as nat));
        }
    }
}
