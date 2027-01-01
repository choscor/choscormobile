use core::fmt::{self, Display, Formatter};

use crate::guard::{Guard, Key};
use crate::shell::{Shell, Trouble, View};

pub struct Report<'a, const SLOTS: usize>(pub &'a Shell<SLOTS>, pub &'a Guard);

impl<const SLOTS: usize> Display for Report<'_, SLOTS> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let Self(shell, guard) = self;
        if shell.is_locked() {
            let lock = match guard.key() {
                Key::Unknown | Key::Open | Key::Unused => "wait",
                Key::Missing => "new",
                Key::Closed => "closed",
                Key::Checking => "checking",
                Key::Failed => "failed",
            };
            write!(formatter, "view=lock lock={lock}")?;
            let seconds = guard.rests().div_ceil(1000);
            return write!(formatter, " wrong={} rest={seconds}", guard.wrong_tries());
        }
        match shell.view() {
            View::Home => formatter.write_str("view=home")?,
            View::Switcher => formatter.write_str("view=switcher")?,
            View::App(slot) => {
                formatter.write_str("view=app")?;
                if let Some(app) = shell.app_in(slot) {
                    write!(formatter, " front={}", app.0)?;
                }
                let asker = shell.picks_for(slot).and_then(|asker| shell.app_in(asker));
                if let Some(asker) = asker {
                    write!(formatter, " asker={}", asker.0)?;
                }
            }
        }
        if guard.key() == Key::Open {
            formatter.write_str(" key=1")?;
        }
        match shell.trouble() {
            Some(Trouble::Stopped(app)) => write!(formatter, " stopped={}", app.0)?,
            Some(Trouble::NoAnswer(app)) => write!(formatter, " silent={}", app.0)?,
            None => {}
        }
        for (_, app, area) in shell.cards() {
            write!(
                formatter,
                " card={},{},{},{},{}",
                app.0,
                area.left,
                area.top,
                area.width(),
                area.height()
            )?;
        }
        Ok(())
    }
}
