use crate::capability::{Badge, Capability, EndpointId, ProcessId};
use crate::queue::WaitQueue;

pub const MESSAGE_WORDS: usize = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Message(pub [u64; MESSAGE_WORDS]);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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
pub struct Parcel {
    pub message: Message,
    pub right: Capability,
}

impl Parcel {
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
    Stopped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Process<const SLOTS: usize> {
    pub activity: Activity,
    pub capabilities: [Capability; SLOTS],
    pub outgoing: Parcel,
    pub outgoing_badge: Badge,
    pub owes_reply_to: Option<ProcessId>,
    pub delivery: Option<Delivery>,
}

impl<const SLOTS: usize> Process<SLOTS> {
    pub const ABSENT: Self = Self {
        activity: Activity::Absent,
        capabilities: [Capability::Empty; SLOTS],
        outgoing: Parcel::EMPTY,
        outgoing_badge: Badge(0),
        owes_reply_to: None,
        delivery: None,
    };

    pub const fn is_live(&self) -> bool {
        !matches!(self.activity, Activity::Absent | Activity::Stopped)
    }

    pub fn can_receive_from(&self, endpoint: EndpointId) -> bool {
        self.capabilities
            .contains(&Capability::Receive { endpoint })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Endpoint<const PROCESSES: usize> {
    pub senders: WaitQueue<PROCESSES>,
    pub receiver: Option<ProcessId>,
}

impl<const PROCESSES: usize> Endpoint<PROCESSES> {
    pub const IDLE: Self = Self {
        senders: WaitQueue::EMPTY,
        receiver: None,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupError {
    NoFreeProcess,
    TooManyCapabilities,
    UnknownObject,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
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

impl<const PROCESSES: usize, const ENDPOINTS: usize, const SLOTS: usize>
    System<PROCESSES, ENDPOINTS, SLOTS>
{
    pub const fn new() -> Self {
        Self {
            processes: [Process::ABSENT; PROCESSES],
            endpoints: [Endpoint::IDLE; ENDPOINTS],
        }
    }

    pub fn create_process(&mut self, granted: &[Capability]) -> Result<ProcessId, SetupError> {
        if granted.len() > SLOTS {
            return Err(SetupError::TooManyCapabilities);
        }
        if !granted
            .iter()
            .all(|capability| self.names_known_objects(capability))
        {
            return Err(SetupError::UnknownObject);
        }
        let index = self
            .processes
            .iter()
            .position(|process| process.activity == Activity::Absent)
            .ok_or(SetupError::NoFreeProcess)?;
        self.start(index, granted);
        Ok(ProcessId::from_index(index))
    }

    fn start(&mut self, index: usize, granted: &[Capability]) {
        let mut process = Process::ABSENT;
        process.activity = Activity::Ready;
        process.capabilities[..granted.len()].copy_from_slice(granted);
        self.processes[index] = process;
    }

    pub const fn names_known_objects(&self, capability: &Capability) -> bool {
        match capability {
            Capability::Send { endpoint, .. } | Capability::Receive { endpoint } => {
                endpoint.index() < ENDPOINTS
            }
            Capability::Supervise { process } => process.index() < PROCESSES,
            Capability::Empty | Capability::PowerOff => true,
        }
    }

    pub fn capability(&self, holder: ProcessId, slot: u64) -> Capability {
        usize::try_from(slot)
            .ok()
            .and_then(|slot| self.processes[holder.index()].capabilities.get(slot))
            .copied()
            .unwrap_or_default()
    }

    pub fn has_live_receiver(&self, endpoint: EndpointId) -> bool {
        self.processes
            .iter()
            .any(|process| process.is_live() && process.can_receive_from(endpoint))
    }

    pub fn next_ready_after(&self, previous: ProcessId) -> Option<ProcessId> {
        (1..=PROCESSES)
            .map(|distance| (previous.index() + distance) % PROCESSES)
            .find(|index| self.processes[*index].activity == Activity::Ready)
            .map(ProcessId::from_index)
    }

    pub const fn take_delivery(&mut self, process: ProcessId) -> Option<Delivery> {
        self.processes[process.index()].delivery.take()
    }

    pub fn call(&mut self, caller: ProcessId, slot: u64, parcel: impl Into<Parcel>) {
        let Capability::Send { endpoint, badge } = self.capability(caller, slot) else {
            return self.wake(caller, Delivery::status_only(Status::Denied));
        };
        if !self.has_live_receiver(endpoint) {
            return self.wake(caller, Delivery::status_only(Status::PeerStopped));
        }
        let sender = &mut self.processes[caller.index()];
        sender.outgoing = parcel.into();
        sender.outgoing_badge = badge;
        if let Some(server) = self.endpoints[endpoint.index()].receiver.take() {
            self.hand_over(caller, server);
        } else if self.endpoints[endpoint.index()].senders.push_last(caller) {
            self.processes[caller.index()].activity = Activity::Sending { endpoint };
        } else {
            self.wake(caller, Delivery::status_only(Status::EndpointBusy));
        }
    }

    pub fn receive(&mut self, server: ProcessId, slot: u64) {
        let Capability::Receive { endpoint } = self.capability(server, slot) else {
            return self.wake(server, Delivery::status_only(Status::Denied));
        };
        if self.endpoints[endpoint.index()].receiver.is_some() {
            return self.wake(server, Delivery::status_only(Status::EndpointBusy));
        }
        self.release_client_of(server, Status::Abandoned);
        if let Some(caller) = self.endpoints[endpoint.index()].senders.pop_first() {
            self.hand_over(caller, server);
        } else {
            self.endpoints[endpoint.index()].receiver = Some(server);
            self.processes[server.index()].activity = Activity::Receiving { endpoint };
        }
    }

    pub fn stop_receiving(&mut self, server: ProcessId, reason: Status) {
        let Activity::Receiving { endpoint } = self.processes[server.index()].activity else {
            return;
        };
        self.endpoints[endpoint.index()].receiver = None;
        self.wake(server, Delivery::status_only(reason));
    }

    pub fn reply(&mut self, server: ProcessId, parcel: impl Into<Parcel>) -> Status {
        match self.processes[server.index()].owes_reply_to.take() {
            Some(client) => {
                self.deliver(client, Badge(0), parcel.into());
                Status::Completed
            }
            None => Status::NothingToReplyTo,
        }
    }

    pub fn reply_and_receive(&mut self, server: ProcessId, slot: u64, parcel: impl Into<Parcel>) {
        self.reply(server, parcel);
        self.receive(server, slot);
    }

    pub fn pack(&self, sender: ProcessId, message: Message, attached: u64) -> Option<Parcel> {
        let right = match attached.checked_sub(1) {
            None => Capability::Empty,
            Some(slot) => match self.capability(sender, slot) {
                Capability::Empty => return None,
                right => right,
            },
        };
        Some(Parcel { message, right })
    }

    pub fn create_send_right(
        &mut self,
        owner: ProcessId,
        slot: u64,
        badge: Badge,
    ) -> Result<ReceivedRight, Status> {
        let Capability::Receive { endpoint } = self.capability(owner, slot) else {
            return Err(Status::Denied);
        };
        match self.store_right(owner, Capability::Send { endpoint, badge }) {
            ReceivedRight::NoFreeSlot => Err(Status::NoFreeSlot),
            stored => Ok(stored),
        }
    }

    pub fn drop_right(&mut self, owner: ProcessId, slot: u64) -> Status {
        let dropped = self.capability(owner, slot);
        let Some(slot) = usize::try_from(slot)
            .ok()
            .filter(|_| dropped != Capability::Empty)
        else {
            return Status::Denied;
        };
        self.processes[owner.index()].capabilities[slot] = Capability::Empty;
        if let Capability::Receive { endpoint } = dropped {
            self.release_senders_without_receiver(endpoint);
        }
        Status::Completed
    }

    pub fn wait_for_stop(&mut self, supervisor: ProcessId, slot: u64) {
        let Capability::Supervise { process } = self.capability(supervisor, slot) else {
            return self.wake(supervisor, Delivery::status_only(Status::Denied));
        };
        if self.processes[process.index()].is_live() {
            self.processes[supervisor.index()].activity = Activity::WaitingForStop { process };
        } else {
            self.wake(supervisor, Delivery::status_only(Status::Completed));
        }
    }

    pub fn may_restart(&self, supervisor: ProcessId, slot: u64) -> Result<ProcessId, Status> {
        let Capability::Supervise { process } = self.capability(supervisor, slot) else {
            return Err(Status::Denied);
        };
        if self.processes[process.index()].activity == Activity::Stopped {
            Ok(process)
        } else {
            Err(Status::NotStopped)
        }
    }

    pub fn restart(&mut self, stopped: ProcessId, granted: &[Capability]) {
        assert_eq!(self.processes[stopped.index()].activity, Activity::Stopped);
        assert!(
            granted
                .iter()
                .all(|capability| self.names_known_objects(capability))
        );
        self.start(stopped.index(), granted);
    }

    pub fn stop(&mut self, stopped: ProcessId) {
        self.release_client_of(stopped, Status::PeerStopped);
        if let Activity::AwaitingReply { server } = self.processes[stopped.index()].activity {
            self.processes[server.index()].owes_reply_to = None;
        }
        self.processes[stopped.index()] = Process {
            activity: Activity::Stopped,
            ..Process::ABSENT
        };
        for index in 0..ENDPOINTS {
            let endpoint = EndpointId::from_index(index);
            self.endpoints[index].senders.remove(stopped);
            if self.endpoints[index].receiver == Some(stopped) {
                self.endpoints[index].receiver = None;
            }
            self.release_senders_without_receiver(endpoint);
        }
        for index in 0..PROCESSES {
            if self.processes[index].activity == (Activity::WaitingForStop { process: stopped }) {
                self.wake(
                    ProcessId::from_index(index),
                    Delivery::status_only(Status::Completed),
                );
            }
        }
    }

    fn release_senders_without_receiver(&mut self, endpoint: EndpointId) {
        if self.has_live_receiver(endpoint) {
            return;
        }
        for _ in 0..PROCESSES {
            let Some(sender) = self.endpoints[endpoint.index()].senders.pop_first() else {
                return;
            };
            self.wake(sender, Delivery::status_only(Status::PeerStopped));
        }
    }

    fn release_client_of(&mut self, server: ProcessId, reason: Status) {
        if let Some(client) = self.processes[server.index()].owes_reply_to.take() {
            self.wake(client, Delivery::status_only(reason));
        }
    }

    fn hand_over(&mut self, caller: ProcessId, server: ProcessId) {
        let sender = &mut self.processes[caller.index()];
        sender.activity = Activity::AwaitingReply { server };
        let (badge, parcel) = (sender.outgoing_badge, sender.outgoing);
        self.clear_outgoing(caller);
        self.processes[server.index()].owes_reply_to = Some(caller);
        self.deliver(server, badge, parcel);
    }

    fn deliver(&mut self, receiver: ProcessId, badge: Badge, parcel: Parcel) {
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

    fn store_right(&mut self, receiver: ProcessId, right: Capability) -> ReceivedRight {
        if right == Capability::Empty {
            return ReceivedRight::Nothing;
        }
        let slots = &mut self.processes[receiver.index()].capabilities;
        for (number, slot) in (0..=u8::MAX).zip(slots) {
            if *slot == Capability::Empty {
                *slot = right;
                return ReceivedRight::InSlot(number);
            }
        }
        ReceivedRight::NoFreeSlot
    }

    fn wake(&mut self, process: ProcessId, delivery: Delivery) {
        self.clear_outgoing(process);
        let process = &mut self.processes[process.index()];
        process.activity = Activity::Ready;
        process.delivery = Some(delivery);
    }

    fn clear_outgoing(&mut self, process: ProcessId) {
        let process = &mut self.processes[process.index()];
        process.outgoing = Parcel::EMPTY;
        process.outgoing_badge = Badge::default();
    }
}
