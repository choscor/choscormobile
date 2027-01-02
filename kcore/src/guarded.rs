use crate::capability::{Badge, Capability, ProcessId};
#[cfg(verus_keep_ghost)]
use crate::messaging;
#[cfg(verus_keep_ghost)]
use crate::model::{all_known, is_known, rights_of};
use crate::system::{Activity, Delivery, Parcel, ReceivedRight, SetupError, Status, System};
use core::ops::Deref;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(verus_keep_ghost, verus_verify)]
pub struct WrongMoment;

#[derive(Clone, Debug)]
#[cfg_attr(verus_keep_ghost, verus_verify)]
pub struct Guarded<const PROCESSES: usize, const ENDPOINTS: usize, const SLOTS: usize> {
    system: System<PROCESSES, ENDPOINTS, SLOTS>,
}

impl<const PROCESSES: usize, const ENDPOINTS: usize, const SLOTS: usize> Deref
    for Guarded<PROCESSES, ENDPOINTS, SLOTS>
{
    type Target = System<PROCESSES, ENDPOINTS, SLOTS>;

    fn deref(&self) -> &Self::Target {
        &self.system
    }
}

impl<const PROCESSES: usize, const ENDPOINTS: usize, const SLOTS: usize> Default
    for Guarded<PROCESSES, ENDPOINTS, SLOTS>
{
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(verus_keep_ghost)]
verus! {

impl<const PROCESSES: usize, const ENDPOINTS: usize, const SLOTS: usize> Guarded<
    PROCESSES,
    ENDPOINTS,
    SLOTS,
> {
    pub closed spec fn is_valid(&self) -> bool {
        self.system.is_valid()
    }

    pub closed spec fn state(&self) -> messaging::System {
        self.system@
    }

    pub open spec fn may_act(&self, process: ProcessId) -> bool {
        process.0 < PROCESSES && self.state().may_act(process.0 as nat)
    }

    pub proof fn a_valid_state_follows_the_design(&self)
        requires
            self.is_valid(),
        ensures
            self.state().is_valid(),
    {
    }
}

}

#[cfg_attr(verus_keep_ghost, verus_verify)]
impl<const PROCESSES: usize, const ENDPOINTS: usize, const SLOTS: usize>
    Guarded<PROCESSES, ENDPOINTS, SLOTS>
{
    #[must_use]
    #[cfg_attr(verus_keep_ghost, verus_spec(guarded =>
        requires
            PROCESSES <= 256,
            ENDPOINTS <= 256,
            SLOTS <= 256,
        ensures
            guarded.is_valid(),
    ))]
    pub const fn new() -> Self {
        Self {
            system: System::new(),
        }
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(is_running =>
        ensures
            is_running == self.may_act(process),
    ))]
    const fn is_running(&self, process: ProcessId) -> bool {
        (process.0 as usize) < PROCESSES
            && matches!(
                self.system.processes[process.0 as usize].activity,
                Activity::Ready
            )
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(done =>
        requires
            old(self).is_valid(),
        ensures
            final(self).is_valid(),
            done is Ok <==> old(self).may_act(caller) && is_known(parcel.right@, PROCESSES as nat, ENDPOINTS as nat),
            done is Ok ==> final(self).state() =~~= match old(self).state().right_in(caller.0 as nat, slot as nat) {
                Some(messaging::Right::Send { endpoint, badge })
                    => old(self).state().call(caller.0 as nat, endpoint, badge, parcel.right@),
                _ => old(self).state(),
            },
            done is Err ==> final(self).state() == old(self).state(),
    ))]
    pub fn call(
        &mut self,
        caller: ProcessId,
        slot: u64,
        parcel: Parcel,
    ) -> Result<(), WrongMoment> {
        if !self.is_running(caller)
            || !System::<PROCESSES, ENDPOINTS, SLOTS>::names_known_objects(&parcel.right)
        {
            return Err(WrongMoment);
        }
        self.system.call(caller, slot, parcel);
        Ok(())
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(done =>
        requires
            old(self).is_valid(),
        ensures
            final(self).is_valid(),
            done is Ok <==> old(self).may_act(server),
            done is Ok ==> final(self).state() =~~= match old(self).state().right_in(server.0 as nat, slot as nat) {
                Some(messaging::Right::Receive { endpoint })
                    => old(self).state().receive(server.0 as nat, endpoint),
                _ => old(self).state(),
            },
            done is Err ==> final(self).state() == old(self).state(),
    ))]
    pub fn receive(&mut self, server: ProcessId, slot: u64) -> Result<(), WrongMoment> {
        if !self.is_running(server) {
            return Err(WrongMoment);
        }
        self.system.receive(server, slot);
        Ok(())
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(done =>
        requires
            old(self).is_valid(),
        ensures
            final(self).is_valid(),
            done is Ok <==> old(self).may_act(server) && is_known(parcel.right@, PROCESSES as nat, ENDPOINTS as nat),
            done is Ok ==> final(self).state() =~~= old(self).state().reply(server.0 as nat, parcel.right@),
            done is Err ==> final(self).state() == old(self).state(),
    ))]
    pub const fn reply(
        &mut self,
        server: ProcessId,
        parcel: Parcel,
    ) -> Result<Status, WrongMoment> {
        if !self.is_running(server)
            || !System::<PROCESSES, ENDPOINTS, SLOTS>::names_known_objects(&parcel.right)
        {
            return Err(WrongMoment);
        }
        Ok(self.system.reply(server, parcel))
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(done =>
        requires
            old(self).is_valid(),
        ensures
            final(self).is_valid(),
            done is Ok <==> old(self).may_act(server) && is_known(parcel.right@, PROCESSES as nat, ENDPOINTS as nat),
            done is Ok ==> final(self).state() =~~= ({
                let replied = old(self).state().reply(server.0 as nat, parcel.right@);
                match replied.right_in(server.0 as nat, slot as nat) {
                    Some(messaging::Right::Receive { endpoint })
                        => replied.receive(server.0 as nat, endpoint),
                    _ => replied,
                }
            }),
            done is Err ==> final(self).state() == old(self).state(),
    ))]
    pub fn reply_and_receive(
        &mut self,
        server: ProcessId,
        slot: u64,
        parcel: Parcel,
    ) -> Result<(), WrongMoment> {
        if !self.is_running(server)
            || !System::<PROCESSES, ENDPOINTS, SLOTS>::names_known_objects(&parcel.right)
        {
            return Err(WrongMoment);
        }
        self.system.reply_and_receive(server, slot, parcel);
        Ok(())
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(done =>
        requires
            old(self).is_valid(),
        ensures
            final(self).is_valid(),
            done is Ok <==> old(self).may_act(process),
            done is Ok ==> final(self).state() =~~= old(self).state().pause(process.0 as nat),
            done is Err ==> final(self).state() == old(self).state(),
    ))]
    pub const fn pause(&mut self, process: ProcessId) -> Result<(), WrongMoment> {
        if !self.is_running(process) {
            return Err(WrongMoment);
        }
        self.system.pause(process);
        Ok(())
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(done =>
        requires
            old(self).is_valid(),
        ensures
            final(self).is_valid(),
            done is Ok <==> old(self).may_act(supervisor),
            done is Ok ==> final(self).state() =~~= match old(self).state().right_in(supervisor.0 as nat, slot as nat) {
                Some(messaging::Right::Supervise { process })
                    => old(self).state().wait_for_stop(supervisor.0 as nat, process),
                _ => old(self).state(),
            },
            done is Err ==> final(self).state() == old(self).state(),
    ))]
    pub fn wait_for_stop(&mut self, supervisor: ProcessId, slot: u64) -> Result<(), WrongMoment> {
        if !self.is_running(supervisor) {
            return Err(WrongMoment);
        }
        self.system.wait_for_stop(supervisor, slot);
        Ok(())
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(done =>
        requires
            old(self).is_valid(),
        ensures
            final(self).is_valid(),
            done is Ok <==> old(self).may_act(owner),
            done is Ok ==> final(self).state() =~~= match old(self).state().right_in(owner.0 as nat, slot as nat) {
                Some(messaging::Right::Receive { endpoint })
                    => old(self).state().create_send_right(owner.0 as nat, endpoint, badge.0 as nat),
                _ => old(self).state(),
            },
            done is Err ==> final(self).state() == old(self).state(),
    ))]
    pub fn create_send_right(
        &mut self,
        owner: ProcessId,
        slot: u64,
        badge: Badge,
    ) -> Result<Result<ReceivedRight, Status>, WrongMoment> {
        if !self.is_running(owner) {
            return Err(WrongMoment);
        }
        Ok(self.system.create_send_right(owner, slot, badge))
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(done =>
        requires
            old(self).is_valid(),
        ensures
            final(self).is_valid(),
            done is Ok <==> old(self).may_act(owner),
            done is Ok ==> final(self).state() =~~= match old(self).state().right_in(owner.0 as nat, slot as nat) {
                Some(_) => old(self).state().drop_right(owner.0 as nat, slot as int),
                None => old(self).state(),
            },
            done is Err ==> final(self).state() == old(self).state(),
    ))]
    pub fn drop_right(&mut self, owner: ProcessId, slot: u64) -> Result<Status, WrongMoment> {
        if !self.is_running(owner) {
            return Err(WrongMoment);
        }
        Ok(self.system.drop_right(owner, slot))
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(done =>
        requires
            old(self).is_valid(),
        ensures
            final(self).is_valid(),
            done is Ok <==> stopped.0 < PROCESSES && old(self).state().processes[stopped.0 as nat].is_live(),
            done is Ok ==> final(self).state() =~~= old(self).state().stop(stopped.0 as nat),
            done is Err ==> final(self).state() == old(self).state(),
    ))]
    pub const fn stop(&mut self, stopped: ProcessId) -> Result<(), WrongMoment> {
        if (stopped.0 as usize) >= PROCESSES || !self.system.processes[stopped.0 as usize].is_live()
        {
            return Err(WrongMoment);
        }
        self.system.stop(stopped);
        Ok(())
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(done =>
        requires
            old(self).is_valid(),
        ensures
            final(self).is_valid(),
            done is Ok <==> server.0 < PROCESSES,
            done is Ok ==> final(self).state() =~~= old(self).state().stop_receiving(server.0 as nat),
            done is Err ==> final(self).state() == old(self).state(),
    ))]
    pub const fn stop_receiving(
        &mut self,
        server: ProcessId,
        reason: Status,
    ) -> Result<(), WrongMoment> {
        if (server.0 as usize) >= PROCESSES {
            return Err(WrongMoment);
        }
        self.system.stop_receiving(server, reason);
        Ok(())
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(done =>
        requires
            old(self).is_valid(),
        ensures
            final(self).is_valid(),
            done is Ok <==> caller.0 < PROCESSES,
            done is Ok ==> final(self).state() =~~= old(self).state().stop_calling(caller.0 as nat),
            done is Err ==> final(self).state() == old(self).state(),
    ))]
    pub const fn stop_calling(
        &mut self,
        caller: ProcessId,
        reason: Status,
    ) -> Result<(), WrongMoment> {
        if (caller.0 as usize) >= PROCESSES {
            return Err(WrongMoment);
        }
        self.system.stop_calling(caller, reason);
        Ok(())
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(done =>
        requires
            old(self).is_valid(),
        ensures
            final(self).is_valid(),
            done is Ok <==> process.0 < PROCESSES,
            done is Ok ==> final(self).state() =~~= old(self).state().resume(process.0 as nat),
            done is Err ==> final(self).state() == old(self).state(),
    ))]
    pub const fn resume(&mut self, process: ProcessId, reason: Status) -> Result<(), WrongMoment> {
        if (process.0 as usize) >= PROCESSES {
            return Err(WrongMoment);
        }
        self.system.resume(process, reason);
        Ok(())
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(done =>
        requires
            old(self).is_valid(),
        ensures
            final(self).is_valid(),
            done is Ok <==> stopped.0 < PROCESSES && old(self).state().processes[stopped.0 as nat].activity is Stopped
                && granted@.len() <= SLOTS && all_known(granted@, PROCESSES as nat, ENDPOINTS as nat),
            done is Ok ==> final(self).state() =~~= old(self).state().start(stopped.0 as nat, rights_of(granted@, SLOTS as nat)),
            done is Err ==> final(self).state() == old(self).state(),
    ))]
    pub fn restart(
        &mut self,
        stopped: ProcessId,
        granted: &[Capability],
    ) -> Result<(), WrongMoment> {
        if (stopped.0 as usize) >= PROCESSES
            || !matches!(
                self.system.processes[stopped.0 as usize].activity,
                Activity::Stopped
            )
            || granted.len() > SLOTS
            || !System::<PROCESSES, ENDPOINTS, SLOTS>::names_only_known_objects(granted)
        {
            return Err(WrongMoment);
        }
        self.system.restart(stopped, granted);
        Ok(())
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(created =>
        requires
            old(self).is_valid(),
        ensures
            final(self).is_valid(),
            created is Err ==> final(self).state() == old(self).state(),
            created matches Ok(process) ==> {
                &&& process.0 < PROCESSES
                &&& old(self).state().processes[process.0 as nat].activity is Absent
                &&& final(self).state() =~~= old(self).state().start(
                    process.0 as nat, rights_of(granted@, SLOTS as nat))
            },
    ))]
    pub const fn create_process(
        &mut self,
        granted: &[Capability],
    ) -> Result<ProcessId, SetupError> {
        self.system.create_process(granted)
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            old(self).is_valid(),
        ensures
            final(self).is_valid(),
            final(self).state() =~~= old(self).state(),
    ))]
    pub const fn take_delivery(&mut self, process: ProcessId) -> Option<Delivery> {
        if (process.0 as usize) >= PROCESSES {
            return None;
        }
        self.system.take_delivery(process)
    }
}
