use core::fmt::{self, Display, Formatter};

use crate::alarms::Alarms;
use crate::guard::{Guard, Key};
use crate::new_texts::NewTexts;
use crate::shell::{MESSAGES, Shell, Trouble, View};

pub struct Report<'a, const SLOTS: usize, const ALARMS: usize>(
    pub &'a Shell<SLOTS>,
    pub &'a Guard,
    pub &'a Alarms<ALARMS>,
    pub &'a NewTexts,
);

impl<const SLOTS: usize, const ALARMS: usize> Display for Report<'_, SLOTS, ALARMS> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let Self(shell, guard, alarms, texts) = self;
        if shell.is_locked() {
            let lock = match guard.key() {
                Key::Unknown | Key::Open | Key::Unused => "wait",
                Key::Missing => "new",
                Key::Renewing => "renew",
                Key::Closed => "closed",
                Key::Checking => "checking",
                Key::Failed => "failed",
            };
            write!(formatter, "view=lock lock={lock}")?;
            let seconds = guard.rests().div_ceil(1000);
            write!(formatter, " wrong={} rest={seconds}", guard.wrong_tries())?;
            if guard.will_renew() {
                formatter.write_str(" renews=1")?;
            }
            return write_notices(alarms, texts, formatter);
        }
        match shell.view() {
            View::Home => formatter.write_str("view=home")?,
            View::Switcher => formatter.write_str("view=switcher")?,
            View::App(slot) => {
                formatter.write_str("view=app")?;
                if let Some(app) = shell.app_in(slot) {
                    write!(formatter, " front={}", app.0)?;
                }
                if shell.has_dark_bars() {
                    formatter.write_str(" dark=1")?;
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
        if let Some(app) = shell.may_remove() {
            write!(formatter, " removes={}", app.0)?;
        }
        if let Some(app) = shell.may_connect() {
            write!(formatter, " connects={}", app.0)?;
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
        write_notices(alarms, texts, formatter)
    }
}

fn write_notices<const MOST: usize>(
    alarms: &Alarms<MOST>,
    texts: &NewTexts,
    formatter: &mut Formatter<'_>,
) -> fmt::Result {
    for app in alarms.ringing() {
        write!(formatter, " ring={}", app.0)?;
    }
    if texts.unread() > 0 {
        write!(formatter, " texts={},{}", MESSAGES.0, texts.unread())?;
    }
    Ok(())
}
