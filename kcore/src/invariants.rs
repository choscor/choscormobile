use crate::capability::{Badge, Capability, EndpointId, ProcessId};
use crate::system::{Activity, Parcel, Process, System};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Violation {
    CapabilityNamesUnknownObject,
    SenderQueueDisagreesWithActivity,
    ReceiverDisagreesWithActivity,
    SenderAndReceiverBothWaiting,
    WaitingWithoutTheRight,
    SenderWaitsForNobody,
    ReplyOwedToTheWrongProcess,
    StoppedProcessKeepsAuthority,
    WaitQueueHasGaps,
    WakeUpLost,
    SupervisorWaitsForStoppedProcess,
    OutgoingParcelWithoutSender,
}

impl<const PROCESSES: usize, const ENDPOINTS: usize, const SLOTS: usize>
    System<PROCESSES, ENDPOINTS, SLOTS>
{
    pub fn violation(&self) -> Option<Violation> {
        (0..PROCESSES)
            .find_map(|index| self.process_violation(ProcessId::from_index(index)))
            .or_else(|| {
                (0..ENDPOINTS)
                    .find_map(|index| self.endpoint_violation(EndpointId::from_index(index)))
            })
    }

    fn process_violation(&self, id: ProcessId) -> Option<Violation> {
        let process = &self.processes[id.index()];
        if !process
            .capabilities
            .iter()
            .chain([&process.outgoing.right])
            .all(|capability| self.names_known_objects(capability))
        {
            return Some(Violation::CapabilityNamesUnknownObject);
        }
        if !process.is_live()
            && (process.owes_reply_to.is_some()
                || process.delivery.is_some()
                || process.capabilities.iter().any(|c| *c != Capability::Empty))
        {
            return Some(Violation::StoppedProcessKeepsAuthority);
        }
        if process.activity != Activity::Ready && process.delivery.is_some() {
            return Some(Violation::WakeUpLost);
        }
        if !matches!(process.activity, Activity::Sending { .. })
            && (process.outgoing != Parcel::EMPTY || process.outgoing_badge != Badge(0))
        {
            return Some(Violation::OutgoingParcelWithoutSender);
        }
        if let Some(client) = process.owes_reply_to
            && (matches!(process.activity, Activity::Receiving { .. })
                || self.activity_of(client) != Some(Activity::AwaitingReply { server: id }))
        {
            return Some(Violation::ReplyOwedToTheWrongProcess);
        }
        match process.activity {
            Activity::AwaitingReply { server } => {
                let owed = self
                    .processes
                    .get(server.index())
                    .is_some_and(|server| server.owes_reply_to == Some(id));
                (!owed).then_some(Violation::ReplyOwedToTheWrongProcess)
            }
            Activity::Sending { endpoint } => {
                let authorised = process.capabilities.contains(&Capability::Send {
                    endpoint,
                    badge: process.outgoing_badge,
                });
                (!authorised).then_some(Violation::WaitingWithoutTheRight)
            }
            Activity::Receiving { endpoint } => {
                (!process.can_receive_from(endpoint)).then_some(Violation::WaitingWithoutTheRight)
            }
            Activity::WaitingForStop { process: watched } => {
                let right = Capability::Supervise { process: watched };
                if !process.capabilities.contains(&right) {
                    return Some(Violation::WaitingWithoutTheRight);
                }
                let live = self
                    .processes
                    .get(watched.index())
                    .is_some_and(Process::is_live);
                (!live).then_some(Violation::SupervisorWaitsForStoppedProcess)
            }
            Activity::Absent | Activity::Ready | Activity::Stopped => None,
        }
    }

    fn endpoint_violation(&self, id: EndpointId) -> Option<Violation> {
        let endpoint = &self.endpoints[id.index()];
        if !endpoint.senders.has_no_gaps() {
            return Some(Violation::WaitQueueHasGaps);
        }
        if endpoint.receiver.is_some() && !endpoint.senders.is_empty() {
            return Some(Violation::SenderAndReceiverBothWaiting);
        }
        if !endpoint.senders.is_empty() && !self.has_live_receiver(id) {
            return Some(Violation::SenderWaitsForNobody);
        }
        if !endpoint
            .senders
            .iter()
            .all(|sender| sender.index() < PROCESSES)
        {
            return Some(Violation::SenderQueueDisagreesWithActivity);
        }
        for (index, process) in self.processes.iter().enumerate() {
            let id_of_process = ProcessId::from_index(index);
            let activity = process.activity;
            let sending = activity == Activity::Sending { endpoint: id };
            if endpoint.senders.count_of(id_of_process) != usize::from(sending) {
                return Some(Violation::SenderQueueDisagreesWithActivity);
            }
            let receiving = activity == Activity::Receiving { endpoint: id };
            if (endpoint.receiver == Some(id_of_process)) != receiving {
                return Some(Violation::ReceiverDisagreesWithActivity);
            }
        }
        endpoint
            .receiver
            .is_some_and(|receiver| receiver.index() >= PROCESSES)
            .then_some(Violation::ReceiverDisagreesWithActivity)
    }

    fn activity_of(&self, process: ProcessId) -> Option<Activity> {
        self.processes
            .get(process.index())
            .map(|process| process.activity)
    }
}
