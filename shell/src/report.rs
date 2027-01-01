use core::fmt::{self, Display, Formatter};

use crate::shell::{Shell, Trouble, View};

pub struct Report<'a, const SLOTS: usize>(pub &'a Shell<SLOTS>);

impl<const SLOTS: usize> Display for Report<'_, SLOTS> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let shell = self.0;
        match shell.view() {
            View::Home => formatter.write_str("view=home")?,
            View::Switcher => formatter.write_str("view=switcher")?,
            View::App(slot) => {
                formatter.write_str("view=app")?;
                if let Some(app) = shell.app_in(slot) {
                    write!(formatter, " front={}", app.0)?;
                }
            }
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
