use crate::shell::{AppId, Shell, Surface};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Alarm {
    app: AppId,
    left: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Alarms<const MOST: usize>([Option<Alarm>; MOST]);

impl<const MOST: usize> Alarms<MOST> {
    pub const NONE: Self = Self([None; MOST]);

    pub fn set<const SLOTS: usize>(
        &mut self,
        shell: &Shell<SLOTS>,
        from: Surface,
        wait: Option<u32>,
    ) -> bool {
        let Surface::App(slot) = from else {
            return false;
        };
        let Some(app) = shell.app_in(slot) else {
            return false;
        };
        if shell.in_front() != from || shell.picks_for(slot).is_some() {
            return false;
        }
        self.forget(app);
        let Some(left) = wait else {
            return true;
        };
        let free = self.0.iter_mut().find(|place| place.is_none());
        free.is_some_and(|place| {
            *place = Some(Alarm {
                app,
                left: left.max(1),
            });
            true
        })
    }

    pub fn forget(&mut self, app: AppId) {
        for place in &mut self.0 {
            place.take_if(|alarm| alarm.app == app);
        }
    }

    pub fn silence(&mut self, app: AppId) {
        for place in &mut self.0 {
            place.take_if(|alarm| alarm.app == app && alarm.left == 0);
        }
    }

    pub fn silence_seen<const SLOTS: usize>(&mut self, shell: &Shell<SLOTS>) {
        if let Surface::App(slot) = shell.in_front()
            && shell.picks_for(slot).is_none()
            && let Some(app) = shell.app_in(slot)
        {
            self.silence(app);
        }
    }

    pub fn ringing(&self) -> impl Iterator<Item = AppId> {
        let all = self.0.iter().flatten();
        all.filter(|alarm| alarm.left == 0).map(|alarm| alarm.app)
    }

    #[must_use]
    pub fn next_change(&self) -> Option<u32> {
        let all = self.0.iter().flatten();
        all.map(|alarm| alarm.left).filter(|left| *left > 0).min()
    }

    pub fn advance(&mut self, milliseconds: u32) -> bool {
        let mut rings = false;
        for alarm in self.0.iter_mut().flatten().filter(|alarm| alarm.left > 0) {
            alarm.left = alarm.left.saturating_sub(milliseconds);
            rings |= alarm.left == 0;
        }
        rings
    }
}
