pub const SAMPLES_PER_SECOND: u32 = 48_000;
pub const LOUDEST: i16 = 12_000;
const SAMPLES_PER_MILLISECOND: u32 = SAMPLES_PER_SECOND / 1000;
const SAMPLES_TO_RISE: u32 = 4 * SAMPLES_PER_MILLISECOND;
const QUARTER_TURN: i64 = 1 << 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Alarm,
    Message,
}

#[derive(Clone, Copy, Debug)]
pub struct Note {
    pub hertz: u32,
    pub milliseconds: u32,
}

const fn note(hertz: u32, milliseconds: u32) -> Note {
    Note {
        hertz,
        milliseconds,
    }
}

const ALARM: [Note; 6] = [
    note(880, 180),
    note(1109, 180),
    note(880, 180),
    note(1109, 180),
    note(1319, 360),
    note(0, 900),
];
const MESSAGE: [Note; 2] = [note(784, 140), note(1047, 360)];

impl Tone {
    pub const ALL: [Self; 2] = [Self::Alarm, Self::Message];

    #[must_use]
    pub const fn from_number(number: u64) -> Option<Self> {
        match number {
            0 => Some(Self::Alarm),
            1 => Some(Self::Message),
            _ => None,
        }
    }

    #[must_use]
    pub const fn number(self) -> u64 {
        match self {
            Self::Alarm => 0,
            Self::Message => 1,
        }
    }

    #[must_use]
    pub const fn notes(self) -> &'static [Note] {
        match self {
            Self::Alarm => &ALARM,
            Self::Message => &MESSAGE,
        }
    }

    const fn repeats(self) -> bool {
        matches!(self, Self::Alarm)
    }
}

impl Note {
    #[must_use]
    pub const fn samples(&self) -> u32 {
        self.milliseconds * SAMPLES_PER_MILLISECOND
    }
}

#[derive(Clone, Debug)]
pub struct Player {
    tone: Tone,
    place: usize,
    sample: u32,
}

impl Player {
    #[must_use]
    pub const fn new(tone: Tone) -> Self {
        Self::at(tone, 0, 0)
    }

    pub(crate) const fn at(tone: Tone, place: usize, sample: u32) -> Self {
        Self {
            tone,
            place,
            sample,
        }
    }
}

impl Iterator for Player {
    type Item = i16;

    fn next(&mut self) -> Option<i16> {
        let notes = self.tone.notes();
        if self.place >= notes.len() && self.tone.repeats() {
            self.place = 0;
        }
        let note = notes.get(self.place)?;
        let height = height(*note, self.sample);
        self.sample += 1;
        if self.sample >= note.samples() {
            self.sample = 0;
            self.place += 1;
        }
        Some(height)
    }
}

fn height(note: Note, sample: u32) -> i16 {
    let turns = u64::from(sample) * u64::from(note.hertz) * (4 << 15);
    let angle = i64::try_from(turns / u64::from(SAMPLES_PER_SECOND)).unwrap_or(0) % (4 << 15);
    let is_upper_half = angle < 2 * QUARTER_TURN;
    let across = if is_upper_half {
        angle
    } else {
        angle - 2 * QUARTER_TURN
    };
    let arch = across * (2 * QUARTER_TURN - across) / QUARTER_TURN;
    let wave = if is_upper_half { arch } else { -arch };
    let rising = sample.min(SAMPLES_TO_RISE);
    let left = note.samples().saturating_sub(sample);
    let loudness = i64::from(LOUDEST) * i64::from(rising) / i64::from(SAMPLES_TO_RISE)
        * i64::from(left)
        / i64::from(note.samples());
    i16::try_from(wave * loudness / QUARTER_TURN).unwrap_or(0)
}
