use alloc::string::ToString as _;

use choscormobile_shell::Preferences;
use choscormobile_ui::{Language, Theme};

use crate::{App, AppError, Clock, Request, Setting};

const DONE: &[&[u8]] = &[b"done"];
pub(crate) const MILLISECONDS_PER_MINUTE: u64 = 60_000;
const MINUTES_PER_DAY: i64 = 24 * 60;

impl Clock {
    #[must_use]
    pub fn minute_of_day(&self) -> u16 {
        let minutes = (self.milliseconds / MILLISECONDS_PER_MINUTE).cast_signed();
        let here = (minutes + i64::from(self.zone_minutes)).rem_euclid(MINUTES_PER_DAY);
        u16::try_from(here).unwrap_or(0)
    }
}

impl Request {
    #[must_use]
    pub fn is_about_settings(&self) -> bool {
        self.kind.starts_with("settings ")
    }

    #[must_use]
    pub fn changed(&self, before: Preferences) -> Option<Preferences> {
        let wanted = str::from_utf8(&self.data).ok()?;
        (self.kind == "settings change")
            .then(|| wanted.lines())?
            .try_fold(before, |all, line| {
                let (name, value) = line.split_once('=')?;
                all.with(name, value)
            })
    }
}

impl App {
    pub fn set_preferences(&mut self, preferences: Preferences) -> Result<(), AppError> {
        self.follow(preferences);
        self.surround()
    }

    pub(crate) fn follow(&mut self, preferences: Preferences) {
        self.preferences = Some(preferences);
        self.follow_the_sun();
        self.screen.set_language(if preferences.speaks_vietnamese {
            Language::Vietnamese
        } else {
            Language::English
        });
        self.screen.set_text_percent(preferences.text_percent());
        let settings = [
            (Setting::BoldText, preferences.has_bold_text()),
            (Setting::MoreContrast, preferences.has_more_contrast()),
            (Setting::ReduceMotion, preferences.reduces_motion()),
            (
                Setting::ReduceTransparency,
                preferences.reduces_transparency(),
            ),
        ];
        for (setting, is_on) in settings {
            self.choose(setting, is_on);
        }
    }

    pub(crate) fn until_sun_moves(&self) -> Option<u32> {
        let minute = self.clock.minute_of_day();
        let minutes = self.preferences?.colors.minutes_to_change(minute)?;
        let passed = self.clock.milliseconds % MILLISECONDS_PER_MINUTE;
        u32::try_from(u64::from(minutes) * MILLISECONDS_PER_MINUTE - passed).ok()
    }

    pub(crate) fn follow_the_sun(&mut self) -> bool {
        let Some(preferences) = self.preferences else {
            return false;
        };
        let theme = if preferences.colors.are_dark(self.clock.minute_of_day()) {
            Theme::Dark
        } else {
            Theme::Light
        };
        let has_changed = self.screen.theme() != theme;
        if has_changed {
            self.screen.set_theme(theme);
        }
        has_changed
    }

    pub fn answer_about_settings(
        &mut self,
        request: &Request,
        found: Option<Preferences>,
    ) -> Result<(), AppError> {
        match found {
            Some(found) if request.kind == "settings read" => {
                self.answer(request.number, &[found.to_string().as_bytes()])
            }
            Some(_) => self.answer(request.number, DONE),
            None => self.answer(request.number, &[]),
        }
    }
}
