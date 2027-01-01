use crate::address::Address;
use crate::journal::{Files, Journal};
use crate::line::{Event, Kept, Line};
use crate::outbox::State;
use crate::pile::Text;
use crate::service::{MOST_EVENTS_AT_ONCE, NotSent, Service};

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Desk {
    service: Option<Service>,
}

impl Desk {
    pub fn is_locked(&self) -> bool {
        self.service.as_ref().is_none_or(Service::is_locked)
    }

    pub const fn has_started(&self) -> bool {
        self.service.is_some()
    }

    pub fn lock(&mut self) {
        if let Some(service) = &mut self.service {
            service.lock();
        }
    }

    pub fn unlock(&mut self, files: &mut impl Files) -> bool {
        if !self.is_locked() {
            return true;
        }
        let mut journal = Journal::new(files, true);
        let Some(loaded) = journal.unlock() else {
            return false;
        };
        match &mut self.service {
            Some(service) => service.unlock(loaded, &mut journal),
            None => self.service = Some(Service::start(loaded, &mut journal)),
        }
        true
    }

    #[must_use = "says whether the line may have more events, which need another call"]
    pub fn work(&mut self, now: i64, line: &mut impl Line, files: &mut impl Files) -> bool {
        let is_locked = self.is_locked();
        if let Some(service) = &mut self.service {
            return service.work(now, line, &mut Journal::new(files, is_locked));
        }
        let mut taken = 0;
        while taken < MOST_EVENTS_AT_ONCE
            && let Some(event) = line.next_event()
        {
            taken += 1;
            if let Event::Arrived(arrival, _) = event {
                line.acknowledge(arrival, Kept::NoRoom);
            }
        }
        taken == MOST_EVENTS_AT_ONCE
    }

    pub fn lost_the_line(&mut self, files: &mut impl Files) {
        let is_locked = self.is_locked();
        if let Some(service) = &mut self.service {
            service.lost_the_line(&mut Journal::new(files, is_locked));
        }
    }

    pub fn send(
        &mut self,
        to: Address,
        text: &str,
        files: &mut impl Files,
    ) -> Result<u32, NotSent> {
        let service = self.service.as_mut().ok_or(NotSent::Locked)?;
        let is_locked = service.is_locked();
        service.send(to, text, &mut Journal::new(files, is_locked))
    }

    pub fn states(&self) -> impl Iterator<Item = (u32, State)> {
        self.service.iter().flat_map(Service::states)
    }

    pub fn state_of(&self, number: u32) -> Option<State> {
        self.service.as_ref()?.state_of(number)
    }

    pub fn waiting(&self) -> usize {
        self.service.as_ref().map_or(0, Service::waiting)
    }

    pub fn next_text(&self, now: i64) -> Option<Text> {
        self.service.as_ref()?.next_text(now)
    }

    pub fn forget(&mut self, text: &Text, files: &mut impl Files) -> bool {
        let is_locked = self.is_locked();
        self.service
            .as_mut()
            .is_some_and(|service| service.forget(text, &mut Journal::new(files, is_locked)))
    }

    pub fn wakes_at(&self) -> Option<i64> {
        self.service.as_ref()?.wakes_at()
    }
}
