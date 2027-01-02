use vstd::prelude::*;
use vstd::set_lib::*;

verus! {

pub open spec fn tickets() -> nat {
    0x1_0000_0000
}

pub enum Place {
    Away,
    Waiting { ticket: nat },
    Inside { ticket: nat },
}

#[verifier::ext_equal]
pub struct Lock {
    pub next: nat,
    pub serving: nat,
    pub places: IMap<nat, Place>,
    pub line: Seq<nat>,
}

pub open spec fn number_in_memory(ticket: nat) -> nat {
    ticket % tickets()
}

impl Lock {
    pub open spec fn open() -> Lock {
        Lock { next: 0, serving: 0, places: IMap::new(|core: nat| true, |core: nat| Place::Away), line: Seq::empty() }
    }

    pub open spec fn is_inside(self, core: nat) -> bool {
        self.places[core] is Inside
    }

    pub open spec fn is_valid(self, cores: nat) -> bool {
        &&& forall|core: nat| #[trigger] self.places.contains_key(core)
        &&& self.next == self.serving + self.line.len()
        &&& self.line.no_duplicates()
        &&& forall|i: int| 0 <= i < self.line.len() ==> #[trigger] self.line[i] < cores
        &&& forall|core: nat| (#[trigger] self.places[core]) is Away <==> !self.line.contains(core)
        &&& forall|i: int| 0 <= i < self.line.len() ==> match self.places[#[trigger] self.line[i]] {
            Place::Away => false,
            Place::Waiting { ticket } => ticket == self.serving + i,
            Place::Inside { ticket } => i == 0 && ticket == self.serving,
        }
    }

    pub open spec fn take_ticket(self, core: nat) -> Lock {
        Lock {
            next: self.next + 1,
            places: self.places.insert(core, Place::Waiting { ticket: self.next }),
            line: self.line.push(core),
            ..self
        }
    }

    pub open spec fn look(self, core: nat) -> Lock {
        match self.places[core] {
            Place::Waiting { ticket } if number_in_memory(self.serving) == number_in_memory(ticket) =>
                Lock { places: self.places.insert(core, Place::Inside { ticket }), ..self },
            _ => self,
        }
    }

    pub open spec fn leave(self, core: nat) -> Lock {
        match self.places[core] {
            Place::Inside { ticket } => Lock {
                serving: ticket + 1,
                places: self.places.insert(core, Place::Away),
                line: self.line.drop_first(),
                ..self
            },
            _ => self,
        }
    }
}

pub proof fn an_open_lock_is_valid(cores: nat)
    ensures
        Lock::open().is_valid(cores),
{
}

pub proof fn the_line_is_never_longer_than_the_cores(lock: Lock, cores: nat)
    requires
        lock.is_valid(cores),
    ensures
        lock.line.len() <= cores,
{
    let line = lock.line.map_values(|core: nat| core as int);
    let everyone = set_int_range(0, cores as int);
    assert(line.no_duplicates());
    line.unique_seq_to_set();
    lemma_int_range(0, cores as int);
    assert(line.to_set().subset_of(everyone));
    lemma_len_subset(line.to_set(), everyone);
}

pub proof fn taking_a_ticket_keeps_the_lock_valid(lock: Lock, cores: nat, core: nat)
    requires
        lock.is_valid(cores),
        core < cores,
        lock.places[core] is Away,
    ensures
        lock.take_ticket(core).is_valid(cores),
{
    let after = lock.take_ticket(core);
    assert forall|other: nat| (#[trigger] after.places[other]) is Away
        <==> !after.line.contains(other) by {
        if lock.line.contains(other) {
            let i = choose|i: int| 0 <= i < lock.line.len() && lock.line[i] == other;
            assert(after.line[i] == other);
        }
        assert(after.line[lock.line.len() as int] == core);
    }
}

pub proof fn only_the_first_in_line_gets_in(lock: Lock, cores: nat, core: nat)
    requires
        lock.is_valid(cores),
        cores <= tickets(),
        lock.places[core] is Waiting,
    ensures
        lock.look(core).is_inside(core) <==> core == lock.line[0],
{
    the_line_is_never_longer_than_the_cores(lock, cores);
    let i = choose|i: int| 0 <= i < lock.line.len() && lock.line[i] == core;
    assert(lock.line.contains(core));
    let ticket = lock.places[core]->Waiting_ticket;
    assert(ticket == lock.serving + i);
    assert(number_in_memory(lock.serving) == number_in_memory(ticket) ==> i == 0) by (nonlinear_arith)
        requires
            ticket == lock.serving + i,
            0 <= i < tickets(),
            number_in_memory(lock.serving) == lock.serving % tickets(),
            number_in_memory(ticket) == ticket % tickets(),
            tickets() == 0x1_0000_0000,
    ;
}

pub proof fn looking_keeps_the_lock_valid(lock: Lock, cores: nat, core: nat)
    requires
        lock.is_valid(cores),
        cores <= tickets(),
    ensures
        lock.look(core).is_valid(cores),
{
    if lock.places[core] is Waiting {
        only_the_first_in_line_gets_in(lock, cores, core);
    }
}

pub proof fn leaving_keeps_the_lock_valid(lock: Lock, cores: nat, core: nat)
    requires
        lock.is_valid(cores),
        lock.is_inside(core),
    ensures
        lock.leave(core).is_valid(cores),
        lock.leave(core).line =~= lock.line.drop_first(),
{
    let after = lock.leave(core);
    assert(lock.line.contains(core));
    assert(lock.line[0] == core);
    assert forall|other: nat| (#[trigger] after.places[other]) is Away
        <==> !after.line.contains(other) by {
        if lock.line.contains(other) && other != core {
            let i = choose|i: int| 0 <= i < lock.line.len() && lock.line[i] == other;
            assert(after.line[i - 1] == other);
        }
        if after.line.contains(other) {
            let i = choose|i: int| 0 <= i < after.line.len() && after.line[i] == other;
            assert(lock.line[i + 1] == other);
        }
    }
    assert forall|i: int| 0 <= i < after.line.len() implies match after.places[#[trigger] after.line[i]] {
        Place::Away => false,
        Place::Waiting { ticket } => ticket == after.serving + i,
        Place::Inside { ticket } => i == 0 && ticket == after.serving,
    } by {
        assert(after.line[i] == lock.line[i + 1]);
    }
}

pub proof fn two_cores_are_never_inside(lock: Lock, cores: nat, one: nat, other: nat)
    requires
        lock.is_valid(cores),
        lock.is_inside(one),
        lock.is_inside(other),
    ensures
        one == other,
{
    assert(lock.line.contains(one));
    assert(lock.line.contains(other));
}

pub proof fn someone_can_always_go_on(lock: Lock, cores: nat)
    requires
        lock.is_valid(cores),
        cores <= tickets(),
        lock.line.len() > 0,
    ensures
        lock.is_inside(lock.line[0]) || lock.look(lock.line[0]).is_inside(lock.line[0]),
{
    if lock.places[lock.line[0]] is Waiting {
        only_the_first_in_line_gets_in(lock, cores, lock.line[0]);
    }
}

fn main() {
}

}
