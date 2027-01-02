use vstd::prelude::*;

verus! {

pub enum Right {
    Send { endpoint: nat, badge: nat },
    Receive { endpoint: nat },
    Supervise { process: nat },
    PowerOff,
}

pub enum Activity {
    Absent,
    Ready,
    Sending { endpoint: nat },
    Receiving { endpoint: nat },
    AwaitingReply { server: nat },
    WaitingForStop { process: nat },
    Paused,
    Stopped,
}

#[verifier::ext_equal]
pub struct Process {
    pub activity: Activity,
    pub rights: Seq<Option<Right>>,
    pub outgoing_right: Option<Right>,
    pub outgoing_badge: nat,
    pub owes_reply_to: Option<nat>,
}

#[verifier::ext_equal]
pub struct System {
    pub processes: IMap<nat, Process>,
    pub senders: IMap<nat, Seq<nat>>,
    pub receivers: IMap<nat, Option<nat>>,
}

impl Process {
    pub open spec fn is_live(self) -> bool {
        !(self.activity is Absent) && !(self.activity is Stopped)
    }

    #[verifier::inline]
    pub open spec fn holds(self, right: Right) -> bool {
        self.rights.contains(Some(right))
    }

    pub open spec fn has_nothing(self) -> bool {
        &&& self.owes_reply_to is None
        &&& self.outgoing_right is None
        &&& forall|slot: int| 0 <= slot < self.rights.len() ==> self.rights[slot] is None
    }

    pub open spec fn woken(self) -> Process {
        Process { activity: Activity::Ready, outgoing_right: None, outgoing_badge: 0, ..self }
    }

    pub open spec fn given(self, right: Option<Right>) -> Process {
        Process { rights: with_right(self.rights, right), ..self }
    }
}

pub open spec fn first_free(rights: Seq<Option<Right>>, slot: int) -> bool {
    &&& 0 <= slot < rights.len()
    &&& rights[slot] is None
    &&& forall|earlier: int| 0 <= earlier < slot ==> rights[earlier] is Some
}

pub open spec fn with_right(rights: Seq<Option<Right>>, right: Option<Right>) -> Seq<Option<Right>> {
    if right is Some && exists|slot: int| first_free(rights, slot) {
        rights.update(choose|slot: int| first_free(rights, slot), right)
    } else {
        rights
    }
}

impl System {
    pub open spec fn covers_all(self) -> bool {
        &&& forall|p: nat| #[trigger] self.processes.contains_key(p)
        &&& forall|e: nat| #[trigger] self.senders.contains_key(e)
        &&& forall|e: nat| #[trigger] self.receivers.contains_key(e)
    }

    pub open spec fn has_live_receiver(self, endpoint: nat) -> bool {
        exists|p: nat| #[trigger]
            self.processes[p].is_live() && self.processes[p].holds(Right::Receive { endpoint })
    }

    pub open spec fn dead_processes_have_nothing(self) -> bool {
        forall|p: nat| !(#[trigger] self.processes[p]).is_live() ==> self.processes[p].has_nothing()
    }

    pub open spec fn debts_match(self) -> bool {
        &&& forall|server: nat, client: nat|
            #![trigger self.processes[server], self.processes[client]]
            self.processes[server].owes_reply_to == Some(client)
                <==> self.processes[client].activity == (Activity::AwaitingReply { server })
        &&& forall|p: nat|
            (#[trigger] self.processes[p]).activity is Receiving
                ==> self.processes[p].owes_reply_to is None
    }

    pub open spec fn may_wait(self, p: nat) -> bool {
        let process = self.processes[p];
        match process.activity {
            Activity::Sending { endpoint } => process.holds(
                Right::Send { endpoint, badge: process.outgoing_badge },
            ),
            Activity::Receiving { endpoint } => process.holds(Right::Receive { endpoint }),
            Activity::WaitingForStop { process: watched } => {
                &&& process.holds(Right::Supervise { process: watched })
                &&& self.processes[watched].is_live()
            },
            _ => true,
        }
    }

    pub open spec fn waiting_needs_the_right(self) -> bool {
        forall|p: nat| #[trigger] self.may_wait(p)
    }

    pub open spec fn queues_match(self) -> bool {
        &&& forall|endpoint: nat, p: nat|
            #![trigger self.senders[endpoint], self.processes[p]]
            self.senders[endpoint].contains(p)
                <==> self.processes[p].activity == sending(endpoint)
        &&& forall|endpoint: nat| (#[trigger] self.senders[endpoint]).no_duplicates()
        &&& forall|endpoint: nat, p: nat|
            #![trigger self.receivers[endpoint], self.processes[p]]
            self.receivers[endpoint] == Some(p)
                <==> self.processes[p].activity == receiving(endpoint)
    }

    pub open spec fn nobody_waits_in_vain(self) -> bool {
        forall|endpoint: nat|
            (#[trigger] self.senders[endpoint]).len() > 0 ==> self.receivers[endpoint] is None
                && self.has_live_receiver(endpoint)
    }

    pub open spec fn is_valid(self) -> bool {
        &&& self.covers_all()
        &&& self.dead_processes_have_nothing()
        &&& self.debts_match()
        &&& self.waiting_needs_the_right()
        &&& self.queues_match()
        &&& self.nobody_waits_in_vain()
    }

    pub open spec fn may_act(self, p: nat) -> bool {
        self.processes[p].activity is Ready
    }

    pub open spec fn right_in(self, p: nat, slot: nat) -> Option<Right> {
        if slot < self.processes[p].rights.len() {
            self.processes[p].rights[slot as int]
        } else {
            None
        }
    }

    pub open spec fn with(self, p: nat, process: Process) -> System {
        System { processes: self.processes.insert(p, process), ..self }
    }

    pub open spec fn hand_over(self, caller: nat, server: nat) -> System {
        let sender = self.processes[caller];
        let waiting = Process {
            activity: Activity::AwaitingReply { server },
            outgoing_right: None,
            outgoing_badge: 0,
            ..sender
        };
        let receiver = self.processes[server];
        self.with(caller, waiting).with(
            server,
            Process {
                owes_reply_to: Some(caller),
                ..receiver.woken().given(sender.outgoing_right)
            },
        )
    }

    pub open spec fn call(self, caller: nat, endpoint: nat, badge: nat, right: Option<Right>) -> System {
        if !self.has_live_receiver(endpoint) {
            self
        } else {
            let sender = Process {
                activity: sending(endpoint),
                outgoing_right: right,
                outgoing_badge: badge,
                ..self.processes[caller]
            };
            let packed = self.with(caller, sender);
            match self.receivers[endpoint] {
                Some(server) => System {
                    receivers: self.receivers.insert(endpoint, None),
                    ..packed
                }.hand_over(caller, server),
                None => System {
                    senders: self.senders.insert(endpoint, self.senders[endpoint].push(caller)),
                    ..packed
                },
            }
        }
    }

    pub open spec fn reply(self, server: nat, right: Option<Right>) -> System {
        match self.processes[server].owes_reply_to {
            Some(client) => self.with(
                server,
                Process { owes_reply_to: None, ..self.processes[server] },
            ).with(client, self.processes[client].woken().given(right)),
            None => self,
        }
    }

    pub open spec fn receive(self, server: nat, endpoint: nat) -> System {
        if self.receivers[endpoint] is Some {
            self
        } else {
            let released = self.reply(server, None);
            let queue = released.senders[endpoint];
            if queue.len() > 0 {
                System {
                    senders: released.senders.insert(endpoint, queue.subrange(1, queue.len() as int)),
                    ..released
                }.hand_over(queue[0], server)
            } else {
                System {
                    receivers: released.receivers.insert(endpoint, Some(server)),
                    ..released.with(
                        server,
                        Process { activity: receiving(endpoint), ..released.processes[server] },
                    )
                }
            }
        }
    }

    pub open spec fn stop_receiving(self, server: nat) -> System {
        match self.processes[server].activity {
            Activity::Receiving { endpoint } => System {
                receivers: self.receivers.insert(endpoint, None),
                ..self.with(server, self.processes[server].woken())
            },
            _ => self,
        }
    }

    pub open spec fn stop_calling(self, caller: nat) -> System {
        match self.processes[caller].activity {
            Activity::AwaitingReply { server } => {
                let freed = self.with(
                    server,
                    Process { owes_reply_to: None, ..self.processes[server] },
                );
                freed.with(caller, freed.processes[caller].woken())
            },
            Activity::Sending { endpoint } => {
                let queue = self.senders[endpoint];
                System {
                    senders: self.senders.insert(endpoint, queue.remove(queue.index_of(caller))),
                    ..self.with(caller, self.processes[caller].woken())
                }
            },
            _ => self,
        }
    }

    pub open spec fn is_orphaned(self, p: nat) -> bool {
        match self.processes[p].activity {
            Activity::Sending { endpoint } => !self.has_live_receiver(endpoint),
            _ => false,
        }
    }

    pub open spec fn with_orphans_released(self) -> System {
        System {
            processes: IMap::new(
                |p: nat| true,
                |p: nat|
                    if self.is_orphaned(p) {
                        self.processes[p].woken()
                    } else {
                        self.processes[p]
                    },
            ),
            senders: IMap::new(
                |e: nat| true,
                |e: nat|
                    if self.has_live_receiver(e) {
                        self.senders[e]
                    } else {
                        Seq::empty()
                    },
            ),
            ..self
        }
    }

    pub open spec fn drop_right(self, owner: nat, slot: int) -> System {
        let process = self.processes[owner];
        self.with(
            owner,
            Process { rights: process.rights.update(slot, None), ..process },
        ).with_orphans_released()
    }

    pub open spec fn create_send_right(self, owner: nat, endpoint: nat, badge: nat) -> System {
        let right = Right::Send { endpoint, badge };
        self.with(owner, self.processes[owner].given(Some(right)))
    }

    pub open spec fn wait_for_stop(self, supervisor: nat, process: nat) -> System {
        if self.processes[process].is_live() {
            let waiting = Activity::WaitingForStop { process };
            self.with(supervisor, Process { activity: waiting, ..self.processes[supervisor] })
        } else {
            self
        }
    }

    pub open spec fn pause(self, p: nat) -> System {
        self.with(p, Process { activity: Activity::Paused, ..self.processes[p] })
    }

    pub open spec fn resume(self, p: nat) -> System {
        if self.processes[p].activity is Paused {
            self.with(p, self.processes[p].woken())
        } else {
            self
        }
    }

    pub open spec fn without(self, stopped: nat) -> System {
        System {
            processes: IMap::new(
                |p: nat| true,
                |p: nat|
                    {
                        let process = self.processes[p];
                        let freed = if process.owes_reply_to == Some(stopped) {
                            Process { owes_reply_to: None, ..process }
                        } else {
                            process
                        };
                        if p == stopped {
                            Process {
                                activity: Activity::Stopped,
                                rights: Seq::new(process.rights.len(), |slot: int| None),
                                outgoing_right: None,
                                outgoing_badge: 0,
                                owes_reply_to: None,
                            }
                        } else if process.activity == (Activity::AwaitingReply { server: stopped })
                            || process.activity == (Activity::WaitingForStop { process: stopped }) {
                            freed.woken()
                        } else {
                            freed
                        }
                    },
            ),
            senders: IMap::new(
                |e: nat| true,
                |e: nat|
                    if self.senders[e].contains(stopped) {
                        self.senders[e].remove(self.senders[e].index_of(stopped))
                    } else {
                        self.senders[e]
                    },
            ),
            receivers: IMap::new(
                |e: nat| true,
                |e: nat|
                    if self.receivers[e] == Some(stopped) {
                        None
                    } else {
                        self.receivers[e]
                    },
            ),
        }
    }

    pub open spec fn stop(self, stopped: nat) -> System {
        self.without(stopped).with_orphans_released()
    }

    pub open spec fn start(self, p: nat, granted: Seq<Option<Right>>) -> System {
        self.with(
            p,
            Process {
                activity: Activity::Ready,
                rights: granted,
                outgoing_right: None,
                outgoing_badge: 0,
                owes_reply_to: None,
            },
        )
    }
}

pub open spec fn sending(endpoint: nat) -> Activity {
    Activity::Sending { endpoint }
}

pub open spec fn receiving(endpoint: nat) -> Activity {
    Activity::Receiving { endpoint }
}

pub open spec fn empty_system(slots: nat) -> System {
    System {
        processes: IMap::new(
            |p: nat| true,
            |p: nat|
                Process {
                    activity: Activity::Absent,
                    rights: Seq::new(slots, |slot: int| None),
                    outgoing_right: None,
                    outgoing_badge: 0,
                    owes_reply_to: None,
                },
        ),
        senders: IMap::new(|e: nat| true, |e: nat| Seq::empty()),
        receivers: IMap::new(|e: nat| true, |e: nat| None),
    }
}

pub proof fn the_empty_system_is_valid(slots: nat)
    ensures
        empty_system(slots).is_valid(),
{
}

pub proof fn given_only_adds(process: Process, right: Option<Right>)
    ensures
        process.given(right).rights.len() == process.rights.len(),
        forall|held: Right| #[trigger]
            process.given(right).rights.contains(Some(held))
                ==> process.rights.contains(Some(held)) || right == Some(held),
        forall|held: Right| #[trigger]
            process.rights.contains(Some(held))
                ==> process.given(right).rights.contains(Some(held)),
{
    let given = process.given(right);
    if right is Some && exists|slot: int| first_free(process.rights, slot) {
        let slot = choose|slot: int| first_free(process.rights, slot);
        assert forall|held: Right| #[trigger] process.rights.contains(Some(held)) implies given.rights.contains(Some(held)) by {
            let old = process.rights.index_of(Some(held));
            assert(given.rights[old] == Some(held));
        }
    }
}

pub open spec fn nobody_loses(before: System, after: System) -> bool {
    forall|p: nat, right: Right|
        #![trigger after.processes[p], before.processes[p].rights.contains(Some(right))]
        before.processes[p].is_live() && before.processes[p].holds(right)
            ==> after.processes[p].holds(right)
}

pub open spec fn nobody_dies(before: System, after: System) -> bool {
    forall|p: nat| (#[trigger] before.processes[p]).is_live() ==> after.processes[p].is_live()
}

pub proof fn receivers_stay(before: System, after: System)
    requires
        nobody_loses(before, after),
        nobody_dies(before, after),
    ensures
        forall|endpoint: nat| #[trigger] before.has_live_receiver(endpoint) ==> after.has_live_receiver(endpoint),
{
    assert forall|endpoint: nat| #[trigger] before.has_live_receiver(endpoint) implies after.has_live_receiver(endpoint) by {
        let right = Right::Receive { endpoint };
        let p = choose|p: nat| #[trigger] before.processes[p].is_live() && before.processes[p].holds(right);
        assert(before.processes[p].rights.contains(Some(right)));
        assert(after.processes[p].is_live());
    }
}

pub open spec fn waits_as_before(before: System, after: System, p: nat) -> bool {
    let (old, new) = (before.processes[p], after.processes[p]);
    ||| new.activity is Ready
    ||| new.activity is AwaitingReply
    ||| new.activity == old.activity && new.outgoing_badge == old.outgoing_badge
}

pub proof fn waiting_rights_stay(before: System, after: System, changed: nat)
    requires
        before.waiting_needs_the_right(),
        nobody_loses(before, after),
        nobody_dies(before, after),
        after.may_wait(changed),
        forall|p: nat| p != changed ==> #[trigger] waits_as_before(before, after, p),
    ensures
        after.waiting_needs_the_right(),
{
    assert forall|p: nat| #[trigger] after.may_wait(p) by {
        assert(before.may_wait(p));
        let old = before.processes[p];
        if p != changed {
            assert(waits_as_before(before, after, p));
            match old.activity {
                Activity::Sending { endpoint } => {
                    assert(old.rights.contains(Some(Right::Send { endpoint, badge: old.outgoing_badge })));
                },
                Activity::Receiving { endpoint } => {
                    assert(old.rights.contains(Some(Right::Receive { endpoint })));
                },
                Activity::WaitingForStop { process } => {
                    assert(old.rights.contains(Some(Right::Supervise { process })));
                    assert(after.processes[process].is_live());
                },
                _ => {},
            }
        }
    }
}

pub proof fn reply_keeps_the_system_valid(system: System, server: nat, right: Option<Right>)
    requires
        system.is_valid(),
        system.may_act(server),
    ensures
        system.reply(server, right).is_valid(),
        nobody_loses(system, system.reply(server, right)),
        nobody_dies(system, system.reply(server, right)),
{
    let after = system.reply(server, right);
    if let Some(client) = system.processes[server].owes_reply_to {
        given_only_adds(system.processes[client].woken(), right);
        assert(nobody_loses(system, after));
        assert(nobody_dies(system, after));
        receivers_stay(system, after);
        assert(after.covers_all());
        assert(after.dead_processes_have_nothing());
        assert(after.debts_match());
        waiting_rights_stay(system, after, client);
        assert(after.queues_match());
        assert(after.nobody_waits_in_vain());
    }
}

pub proof fn hand_over_keeps_the_system_valid(system: System, caller: nat, server: nat, endpoint: nat)
    requires
        system.covers_all(),
        system.dead_processes_have_nothing(),
        system.debts_match(),
        system.waiting_needs_the_right(),
        system.nobody_waits_in_vain(),
        caller != server,
        system.processes[caller].activity == sending(endpoint),
        system.processes[server].is_live(),
        system.processes[server].owes_reply_to is None,
        system.processes[server].activity is Ready || system.processes[server].activity == receiving(endpoint),
        forall|e: nat, p: nat|
            #![trigger system.senders[e], system.processes[p]]
            system.senders[e].contains(p)
                <==> p != caller && system.processes[p].activity == sending(e),
        forall|e: nat| (#[trigger] system.senders[e]).no_duplicates(),
        forall|e: nat, p: nat|
            #![trigger system.receivers[e], system.processes[p]]
            system.receivers[e] == Some(p)
                <==> p != server && system.processes[p].activity == receiving(e),
    ensures
        system.hand_over(caller, server).is_valid(),
        nobody_loses(system, system.hand_over(caller, server)),
        nobody_dies(system, system.hand_over(caller, server)),
{
    let after = system.hand_over(caller, server);
    given_only_adds(system.processes[server].woken(), system.processes[caller].outgoing_right);
    assert(nobody_loses(system, after));
    assert(nobody_dies(system, after));
    receivers_stay(system, after);
    assert(after.debts_match());
    waiting_rights_stay(system, after, server);
    assert(after.queues_match());
    assert(after.nobody_waits_in_vain());
}

pub proof fn call_keeps_the_system_valid(system: System, caller: nat, endpoint: nat, badge: nat, right: Option<Right>)
    requires
        system.is_valid(),
        system.may_act(caller),
        system.processes[caller].holds(Right::Send { endpoint, badge }),
    ensures
        system.call(caller, endpoint, badge, right).is_valid(),
{
    let after = system.call(caller, endpoint, badge, right);
    if system.has_live_receiver(endpoint) {
        let sender = Process {
            activity: sending(endpoint),
            outgoing_right: right,
            outgoing_badge: badge,
            ..system.processes[caller]
        };
        let packed = system.with(caller, sender);
        assert(nobody_loses(system, packed));
        assert(nobody_dies(system, packed));
        receivers_stay(system, packed);
        match system.receivers[endpoint] {
            Some(server) => {
                let taken = System { receivers: system.receivers.insert(endpoint, None), ..packed };
                assert(system.processes[server].activity == receiving(endpoint));
                assert(nobody_loses(system, taken));
                assert(nobody_dies(system, taken));
                receivers_stay(system, taken);
                waiting_rights_stay(system, taken, caller);
                hand_over_keeps_the_system_valid(taken, caller, server, endpoint);
            },
            None => {
                assert(nobody_loses(system, after));
                assert(nobody_dies(system, after));
                receivers_stay(system, after);
                let queue = system.senders[endpoint];
                assert(!queue.contains(caller));
                assert forall|p: nat| after.senders[endpoint].contains(p) <==> p == caller || queue.contains(p) by {
                    if p == caller {
                        assert(queue.push(caller)[queue.len() as int] == caller);
                    } else if queue.contains(p) {
                        assert(queue.push(caller)[queue.index_of(p)] == p);
                    }
                }
                assert(after.queues_match());
                waiting_rights_stay(system, after, caller);
                assert(after.debts_match());
                assert(after.nobody_waits_in_vain());
            },
        }
    }
}

pub proof fn receive_keeps_the_system_valid(system: System, server: nat, endpoint: nat)
    requires
        system.is_valid(),
        system.may_act(server),
        system.processes[server].holds(Right::Receive { endpoint }),
    ensures
        system.receive(server, endpoint).is_valid(),
{
    let after = system.receive(server, endpoint);
    if system.receivers[endpoint] is None {
        reply_keeps_the_system_valid(system, server, None);
        let released = system.reply(server, None);
        let queue = released.senders[endpoint];
        assert(released.processes[server].owes_reply_to is None);
        if queue.len() > 0 {
            let caller = queue[0];
            let rest = queue.subrange(1, queue.len() as int);
            assert(queue.contains(caller));
            let taken = System { senders: released.senders.insert(endpoint, rest), ..released };
            assert forall|p: nat| rest.contains(p) <==> p != caller && queue.contains(p) by {
                if rest.contains(p) {
                    assert(queue[rest.index_of(p) + 1] == p);
                }
                if p != caller && queue.contains(p) {
                    assert(rest[queue.index_of(p) - 1] == p);
                }
            }
            assert(nobody_loses(released, taken));
            assert(nobody_dies(released, taken));
            receivers_stay(released, taken);
            waiting_rights_stay(released, taken, server);
            hand_over_keeps_the_system_valid(taken, caller, server, endpoint);
        } else {
            assert(nobody_loses(released, after));
            assert(nobody_dies(released, after));
            receivers_stay(released, after);
            assert forall|p: nat| !queue.contains(p) by {}
            assert(after.queues_match());
            waiting_rights_stay(released, after, server);
            assert(after.debts_match());
            assert(after.nobody_waits_in_vain());
        }
    }
}

pub proof fn releasing_orphans_makes_the_system_valid(system: System)
    requires
        system.covers_all(),
        system.dead_processes_have_nothing(),
        system.debts_match(),
        system.waiting_needs_the_right(),
        system.queues_match(),
        forall|e: nat| (#[trigger] system.senders[e]).len() > 0 ==> system.receivers[e] is None,
    ensures
        system.with_orphans_released().is_valid(),
{
    let after = system.with_orphans_released();
    assert(nobody_loses(system, after));
    assert(nobody_dies(system, after));
    receivers_stay(system, after);
    assert forall|p: nat| #[trigger] waits_as_before(system, after, p) by {}
    assert(system.may_wait(0));
    waiting_rights_stay_everywhere(system, after);
    assert(after.debts_match());
    assert(after.queues_match());
    assert(after.nobody_waits_in_vain());
}

pub proof fn waiting_rights_stay_everywhere(before: System, after: System)
    requires
        before.waiting_needs_the_right(),
        nobody_loses(before, after),
        nobody_dies(before, after),
        forall|p: nat| #[trigger] waits_as_before(before, after, p),
    ensures
        after.waiting_needs_the_right(),
{
    assert forall|p: nat| #[trigger] after.may_wait(p) by {
        assert(before.may_wait(p));
        assert(waits_as_before(before, after, p));
        let old = before.processes[p];
        match old.activity {
            Activity::Sending { endpoint } => {
                assert(old.rights.contains(Some(Right::Send { endpoint, badge: old.outgoing_badge })));
            },
            Activity::Receiving { endpoint } => {
                assert(old.rights.contains(Some(Right::Receive { endpoint })));
            },
            Activity::WaitingForStop { process } => {
                assert(old.rights.contains(Some(Right::Supervise { process })));
                assert(after.processes[process].is_live());
            },
            _ => {},
        }
    }
}

pub proof fn drop_right_keeps_the_system_valid(system: System, owner: nat, slot: int)
    requires
        system.is_valid(),
        system.may_act(owner),
        0 <= slot < system.processes[owner].rights.len(),
    ensures
        system.drop_right(owner, slot).is_valid(),
{
    let process = system.processes[owner];
    let dropped = system.with(
        owner,
        Process { rights: process.rights.update(slot, None), ..process },
    );
    assert forall|p: nat| #[trigger] dropped.may_wait(p) by {
        assert(system.may_wait(p));
    }
    releasing_orphans_makes_the_system_valid(dropped);
}

pub proof fn create_send_right_keeps_the_system_valid(system: System, owner: nat, endpoint: nat, badge: nat)
    requires
        system.is_valid(),
        system.may_act(owner),
    ensures
        system.create_send_right(owner, endpoint, badge).is_valid(),
{
    let after = system.create_send_right(owner, endpoint, badge);
    given_only_adds(system.processes[owner], Some(Right::Send { endpoint, badge }));
    assert(nobody_loses(system, after));
    assert(nobody_dies(system, after));
    receivers_stay(system, after);
    waiting_rights_stay(system, after, owner);
}

pub proof fn wait_for_stop_keeps_the_system_valid(system: System, supervisor: nat, process: nat)
    requires
        system.is_valid(),
        system.may_act(supervisor),
        system.processes[supervisor].holds(Right::Supervise { process }),
    ensures
        system.wait_for_stop(supervisor, process).is_valid(),
{
    let after = system.wait_for_stop(supervisor, process);
    assert(nobody_loses(system, after));
    assert(nobody_dies(system, after));
    receivers_stay(system, after);
    if system.processes[process].is_live() {
        waiting_rights_stay(system, after, supervisor);
    }
}

pub proof fn without_keeps_queues_matching(system: System, stopped: nat)
    requires
        system.is_valid(),
        system.processes[stopped].is_live(),
    ensures
        system.without(stopped).queues_match(),
{
    let removed = system.without(stopped);
    assert forall|e: nat, p: nat|
        #![trigger removed.senders[e], removed.processes[p]]
        removed.senders[e].contains(p) <==> p != stopped && system.senders[e].contains(p) by {
        let queue = system.senders[e];
        if queue.contains(stopped) {
            let gone = queue.index_of(stopped);
            let rest = queue.remove(gone);
            if rest.contains(p) {
                let i = rest.index_of(p);
                assert(queue[if i < gone { i } else { i + 1 }] == p);
            }
            if p != stopped && queue.contains(p) {
                let i = queue.index_of(p);
                assert(rest[if i < gone { i } else { i - 1 }] == p);
            }
        }
    }
}

pub proof fn stop_keeps_the_system_valid(system: System, stopped: nat)
    requires
        system.is_valid(),
        system.processes[stopped].is_live(),
    ensures
        system.stop(stopped).is_valid(),
        system.stop(stopped).processes[stopped].activity is Stopped,
        system.stop(stopped).processes[stopped].has_nothing(),
        forall|p: nat| (#[trigger] system.stop(stopped).processes[p]).activity
            != (Activity::AwaitingReply { server: stopped }),
{
    let removed = system.without(stopped);
    without_keeps_queues_matching(system, stopped);
    assert forall|p: nat| #[trigger] removed.may_wait(p) by {
        assert(system.may_wait(p));
    }
    assert(removed.debts_match());
    assert(removed.queues_match());
    releasing_orphans_makes_the_system_valid(removed);
}

pub proof fn stop_receiving_keeps_the_system_valid(system: System, server: nat)
    requires
        system.is_valid(),
    ensures
        system.stop_receiving(server).is_valid(),
{
    let after = system.stop_receiving(server);
    assert(nobody_loses(system, after));
    assert(nobody_dies(system, after));
    receivers_stay(system, after);
    assert(system.may_wait(server));
    if system.processes[server].activity is Receiving {
        waiting_rights_stay(system, after, server);
        assert(after.debts_match());
        assert(after.queues_match());
    }
}

pub proof fn stop_calling_keeps_the_system_valid(system: System, caller: nat)
    requires
        system.is_valid(),
    ensures
        system.stop_calling(caller).is_valid(),
        !(system.stop_calling(caller).processes[caller].activity is AwaitingReply),
        !(system.stop_calling(caller).processes[caller].activity is Sending),
{
    let after = system.stop_calling(caller);
    assert(nobody_loses(system, after));
    assert(nobody_dies(system, after));
    receivers_stay(system, after);
    if let Activity::Sending { endpoint } = system.processes[caller].activity {
        let queue = system.senders[endpoint];
        assert(queue.contains(caller));
        let place = queue.index_of(caller);
        let rest = queue.remove(place);
        assert forall|p: nat| rest.contains(p) <==> p != caller && queue.contains(p) by {
            if rest.contains(p) {
                let found = rest.index_of(p);
                let original = if found < place { found } else { found + 1 };
                assert(queue[original] == p);
            }
            if p != caller && queue.contains(p) {
                let found = queue.index_of(p);
                let moved = if found < place { found } else { found - 1 };
                assert(rest[moved] == p);
            }
        }
        assert(rest.no_duplicates());
    }
    assert(after.queues_match());
    assert(after.debts_match());
    waiting_rights_stay(system, after, caller);
    assert(after.nobody_waits_in_vain());
}

pub proof fn pause_keeps_the_system_valid(system: System, p: nat)
    requires
        system.is_valid(),
        system.may_act(p),
    ensures
        system.pause(p).is_valid(),
        system.pause(p).processes[p].owes_reply_to == system.processes[p].owes_reply_to,
{
    let after = system.pause(p);
    assert(nobody_loses(system, after));
    assert(nobody_dies(system, after));
    receivers_stay(system, after);
    waiting_rights_stay(system, after, p);
    assert(after.debts_match());
    assert(after.queues_match());
}

pub proof fn resume_keeps_the_system_valid(system: System, p: nat)
    requires
        system.is_valid(),
    ensures
        system.resume(p).is_valid(),
        !(system.resume(p).processes[p].activity is Paused),
{
    let after = system.resume(p);
    assert(nobody_loses(system, after));
    assert(nobody_dies(system, after));
    receivers_stay(system, after);
    if system.processes[p].activity is Paused {
        waiting_rights_stay(system, after, p);
        assert(after.debts_match());
        assert(after.queues_match());
    }
}

pub proof fn start_keeps_the_system_valid(system: System, p: nat, granted: Seq<Option<Right>>)
    requires
        system.is_valid(),
        !system.processes[p].is_live(),
    ensures
        system.start(p, granted).is_valid(),
{
    let after = system.start(p, granted);
    assert(system.processes[p].has_nothing());
    assert(nobody_loses(system, after));
    assert(nobody_dies(system, after));
    receivers_stay(system, after);
    waiting_rights_stay(system, after, p);
    assert(after.debts_match());
    assert(after.queues_match());
}

pub open spec fn gained(before: System, after: System, p: nat, right: Right) -> bool {
    after.processes[p].holds(right) && !before.processes[p].holds(right)
}

pub proof fn call_gives_only_the_attached_right_to_the_receiver(
    system: System,
    caller: nat,
    endpoint: nat,
    badge: nat,
    right: Option<Right>,
)
    requires
        system.is_valid(),
        system.may_act(caller),
    ensures
        forall|p: nat, new: Right| #[trigger]
            gained(system, system.call(caller, endpoint, badge, right), p, new) ==> right == Some(new)
                && system.processes[p].activity == receiving(endpoint),
{
    if let Some(server) = system.receivers[endpoint] {
        assert(system.processes[server].activity == receiving(endpoint));
        given_only_adds(system.processes[server].woken(), right);
    }
}

pub proof fn reply_gives_only_the_attached_right_to_the_client(system: System, server: nat, right: Option<Right>)
    requires
        system.is_valid(),
        system.may_act(server),
    ensures
        forall|p: nat, new: Right| #[trigger]
            gained(system, system.reply(server, right), p, new) ==> right == Some(new)
                && system.processes[p].activity == (Activity::AwaitingReply { server }),
{
    if let Some(client) = system.processes[server].owes_reply_to {
        assert(system.processes[client].activity == (Activity::AwaitingReply { server }));
        given_only_adds(system.processes[client].woken(), right);
    }
}

pub proof fn receive_gives_only_the_right_of_a_waiting_sender(system: System, server: nat, endpoint: nat)
    requires
        system.is_valid(),
        system.may_act(server),
    ensures
        forall|p: nat, new: Right| #[trigger]
            gained(system, system.receive(server, endpoint), p, new) ==> p == server && exists|sender: nat|
                #![trigger system.processes[sender]]
                system.processes[sender].activity == sending(endpoint)
                    && system.processes[sender].outgoing_right == Some(new),
{
    if system.receivers[endpoint] is None {
        reply_gives_only_the_attached_right_to_the_client(system, server, None);
        let released = system.reply(server, None);
        let queue = released.senders[endpoint];
        if queue.len() > 0 {
            assert(system.senders[endpoint].contains(queue[0]));
            assert(system.processes[queue[0]].activity == sending(endpoint));
            given_only_adds(
                released.processes[server].woken(),
                system.processes[queue[0]].outgoing_right,
            );
        }
        assert forall|p: nat, new: Right| #[trigger]
            gained(system, system.receive(server, endpoint), p, new) implies p == server by {
            assert(!gained(system, released, p, new));
        }
    }
}

pub proof fn stop_gives_nobody_a_right(system: System, stopped: nat)
    ensures
        forall|p: nat, new: Right| !(#[trigger] gained(system, system.stop(stopped), p, new)),
{
}

fn main() {}

}
