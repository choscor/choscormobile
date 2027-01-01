use crate::shell::{MESSAGES, Shell, Surface};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct NewTexts {
    waiting: Option<u32>,
    unread: u32,
}

impl NewTexts {
    pub const NONE: Self = Self {
        waiting: None,
        unread: 0,
    };

    pub fn count(&mut self, waiting: u32) -> bool {
        let before = self.waiting.replace(waiting);
        let arrived = waiting.saturating_sub(before.unwrap_or(0));
        self.unread = self.unread.saturating_add(arrived);
        before.is_some() && arrived > 0
    }

    pub fn see<const SLOTS: usize>(&mut self, shell: &Shell<SLOTS>) {
        if let Surface::App(slot) = shell.in_front()
            && shell.picks_for(slot).is_none()
            && shell.app_in(slot) == Some(MESSAGES)
        {
            self.unread = 0;
        }
    }

    #[must_use]
    pub const fn unread(&self) -> u32 {
        self.unread
    }
}
