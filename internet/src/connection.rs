mod pace;
mod pieces;

use crate::pipe::Pipe;
use crate::tcp::{Mark, Segment};
use crate::time::{Milliseconds, Moment, earliest};
use crate::udp::Ports;
use pace::{Pace, Reaction, is_before};
use pieces::Pieces;

pub const LARGEST_SEGMENT_V4: u16 = 1460;
pub const LARGEST_SEGMENT_V6: u16 = 1220;
pub const SEND_ROOM: usize = 16 << 10;
pub const RECEIVE_ROOM: usize = 32 << 10;

const SMALLEST_SEGMENT: u16 = 88;
const USUAL_SEGMENT: u16 = 536;
const MOST_TRIES_TO_START: u32 = 5;
const MOST_TIMEOUTS: u32 = 9;
const WAIT_BEFORE_ACKNOWLEDGING: Milliseconds = 40;
const WAIT_BETWEEN_CORRECTIONS: Milliseconds = 500;
const WAIT_FOR_THEIR_FINISH: Milliseconds = 60_000;
const WAIT_AFTER_BOTH_FINISHED: Milliseconds = 10_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Finished,
    Refused,
    NoAnswer,
    Reset,
    Lost,
    Abandoned,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Starting,
    Open,
    Ended(End),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Read {
    Bytes(usize),
    NothingYet,
    Finished,
    Ended(End),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Finish {
    NotAsked,
    Asked,
    Sent,
    Acknowledged,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TheirFinish {
    Unknown,
    At(u32),
    Reached { after_ours: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Push {
    Nothing,
    AtLeastOneByte,
    FirstAgain,
}

#[derive(Clone, Debug)]
pub struct Connection {
    ports: Ports,
    phase: Phase,
    to_send: Pipe,
    first_unanswered: u32,
    next: u32,
    furthest: u32,
    their_window: u32,
    window_told_at: u32,
    segment: u16,
    own_segment: u16,
    finish: Finish,
    pace: Pace,
    resend_at: Option<Moment>,
    push: Push,
    received: Pipe,
    expected: u32,
    pieces: Pieces,
    their_finish: TheirFinish,
    window_end_told: u32,
    acknowledge_at: Option<Moment>,
    unacknowledged: u8,
    corrected_at: Option<Moment>,
    ends_at: Option<Moment>,
    owes_reset: bool,
}

impl Connection {
    #[must_use]
    pub fn new(ports: Ports, own_segment: u16, start: u32) -> Self {
        Self {
            ports,
            phase: Phase::Starting,
            to_send: Pipe::new(SEND_ROOM),
            first_unanswered: start,
            next: start,
            furthest: start,
            their_window: 0,
            window_told_at: 0,
            segment: USUAL_SEGMENT,
            own_segment,
            finish: Finish::NotAsked,
            pace: Pace::new(),
            resend_at: None,
            push: Push::AtLeastOneByte,
            received: Pipe::new(RECEIVE_ROOM),
            expected: 0,
            pieces: Pieces::default(),
            their_finish: TheirFinish::Unknown,
            window_end_told: 0,
            acknowledge_at: None,
            unacknowledged: 0,
            corrected_at: None,
            ends_at: None,
            owes_reset: false,
        }
    }

    #[must_use]
    pub const fn ports(&self) -> Ports {
        self.ports
    }

    #[must_use]
    pub const fn phase(&self) -> Phase {
        self.phase
    }

    #[must_use]
    pub const fn is_done(&self) -> bool {
        matches!(self.phase, Phase::Ended(_)) && !self.owes_reset
    }

    pub fn write(&mut self, bytes: &[u8]) -> usize {
        if self.finish == Finish::NotAsked && !matches!(self.phase, Phase::Ended(_)) {
            self.to_send.write(bytes)
        } else {
            0
        }
    }

    #[must_use]
    pub const fn room_to_write(&self) -> usize {
        self.to_send.free()
    }

    #[must_use]
    pub const fn has_something_to_read(&self) -> bool {
        self.received.used() > 0 || self.has_their_finish()
    }

    pub fn read(&mut self, into: &mut [u8], now: Moment) -> Read {
        let count = into.len().min(self.received.used());
        if count > 0 {
            self.received.copy(0, &mut into[..count]);
            self.received.drop_first(count);
            let freed = self.window_end().wrapping_sub(self.window_end_told) as usize;
            if self.phase == Phase::Open
                && !self.has_their_finish()
                && freed >= self.received.room() / 2
            {
                self.acknowledge_at = Some(now);
            }
            return Read::Bytes(count);
        }
        match self.phase {
            _ if self.received.used() > 0 => Read::Bytes(0),
            _ if self.has_their_finish() => Read::Finished,
            Phase::Ended(end) => Read::Ended(end),
            Phase::Starting | Phase::Open => Read::NothingYet,
        }
    }

    pub fn finish(&mut self) {
        if self.finish == Finish::NotAsked {
            self.finish = Finish::Asked;
        }
    }

    #[must_use]
    pub fn is_finishing(&self) -> bool {
        self.finish != Finish::NotAsked
    }

    pub fn abandon(&mut self) {
        if !matches!(self.phase, Phase::Ended(_)) {
            self.owes_reset = self.phase == Phase::Open && !self.have_both_finished();
            self.phase = Phase::Ended(End::Abandoned);
        }
    }

    #[must_use]
    pub fn wakes_at(&self, now: Moment) -> Option<Moment> {
        match self.phase {
            Phase::Ended(_) => self.owes_reset.then_some(now),
            Phase::Starting if self.push == Push::AtLeastOneByte => Some(now),
            Phase::Starting => self.resend_at,
            Phase::Open if self.push == Push::FirstAgain || self.count_to_send().is_some() => {
                Some(now)
            }
            Phase::Open => earliest([self.resend_at, self.acknowledge_at, self.ends_at]),
        }
    }

    pub fn receive(&mut self, segment: &Segment<'_>, now: Moment) {
        match self.phase {
            Phase::Starting => self.receive_start(segment, now),
            Phase::Open => self.receive_open(segment, now),
            Phase::Ended(_) => {}
        }
    }

    fn receive_start(&mut self, segment: &Segment<'_>, now: Moment) {
        let after_start = self.first_unanswered.wrapping_add(1);
        if segment.acknowledges != Some(after_start) || self.furthest != after_start {
            return;
        }
        match segment.mark {
            Mark::Reset => self.phase = Phase::Ended(End::Refused),
            Mark::Start => {
                self.phase = Phase::Open;
                self.segment = segment
                    .most_in_segment
                    .unwrap_or(USUAL_SEGMENT)
                    .clamp(SMALLEST_SEGMENT, self.own_segment);
                self.pace.answered(after_start, now);
                self.pace.start(self.segment.into());
                self.first_unanswered = after_start;
                self.next = after_start;
                self.expected = segment.sequence.wrapping_add(1);
                self.window_end_told = self.window_end();
                self.their_window = segment.window.into();
                self.window_told_at = segment.sequence;
                self.resend_at = None;
                self.push = Push::Nothing;
                self.acknowledge_at = Some(now);
            }
            Mark::Nothing | Mark::Finish => {}
        }
    }

    fn receive_open(&mut self, segment: &Segment<'_>, now: Moment) {
        let had_both_finished = self.have_both_finished();
        let offset = segment.sequence.wrapping_sub(self.expected).cast_signed();
        let window = self.window();
        let is_in_window = offset == 0 || u32::try_from(offset).is_ok_and(|offset| offset < window);
        match segment.mark {
            Mark::Reset if offset == 0 => {
                self.phase = Phase::Ended(if self.have_both_finished() {
                    End::Finished
                } else {
                    End::Reset
                });
                return;
            }
            Mark::Reset if !is_in_window => return,
            Mark::Reset | Mark::Start => {
                self.correct(now);
                return;
            }
            Mark::Nothing | Mark::Finish => {}
        }
        let Some(acknowledged) = segment.acknowledges else {
            return;
        };
        let answered = acknowledged
            .wrapping_sub(self.first_unanswered)
            .cast_signed();
        if is_before(self.furthest, acknowledged) || answered < -0xFFFF {
            self.correct(now);
            return;
        }
        let occupied = segment.contents.len() + usize::from(segment.mark == Mark::Finish);
        let reaches_window =
            is_in_window || (offset < 0 && offset.unsigned_abs() as usize <= occupied);
        if !reaches_window {
            self.correct(now);
            return;
        }
        if answered >= 0 {
            self.learn_progress(segment, acknowledged, now);
        }
        if occupied > 0 {
            self.take_contents(segment, offset, window, now);
        }
        if !had_both_finished {
            self.end_when_both_finished(now);
        }
    }

    fn learn_progress(&mut self, segment: &Segment<'_>, acknowledged: u32, now: Moment) {
        let old_window = self.their_window;
        if !is_before(segment.sequence, self.window_told_at) {
            self.their_window = segment.window.into();
            self.window_told_at = segment.sequence;
        }
        let count = acknowledged.wrapping_sub(self.first_unanswered);
        let size = u32::from(self.segment);
        if count > 0 {
            let in_pipe = self.to_send.used().min(count as usize);
            self.to_send.drop_first(in_pipe);
            if count as usize > in_pipe {
                self.finish = Finish::Acknowledged;
            }
            self.first_unanswered = acknowledged;
            if is_before(self.next, acknowledged) {
                self.next = acknowledged;
            }
            self.pace.answered(acknowledged, now);
            self.push = match self.pace.progress(acknowledged, count, size) {
                Reaction::SendFirstAgain => Push::FirstAgain,
                Reaction::Nothing => Push::Nothing,
            };
            self.resend_at = None;
        } else if segment.contents.is_empty()
            && segment.mark == Mark::Nothing
            && old_window == self.their_window
            && self.in_flight() > 0
        {
            let in_flight = self.in_flight();
            if matches!(
                self.pace.repeated(in_flight, self.furthest, size),
                Reaction::SendFirstAgain
            ) {
                self.push = Push::FirstAgain;
            }
        } else if self.their_window > 0 && old_window == 0 {
            self.next = acknowledged;
            self.resend_at = None;
            self.pace.is_heard();
        }
    }

    fn take_contents(&mut self, segment: &Segment<'_>, offset: i32, window: u32, now: Moment) {
        let length = u32::try_from(segment.contents.len()).unwrap_or(0);
        let skipped = offset.min(0).unsigned_abs().min(length);
        let start = offset.max(0).unsigned_abs();
        let end = if offset < 0 {
            length - skipped
        } else {
            start.saturating_add(length)
        };
        let is_new = skipped == offset.min(0).unsigned_abs();
        if segment.mark == Mark::Finish
            && self.their_finish == TheirFinish::Unknown
            && is_new
            && end <= window
        {
            self.their_finish = TheirFinish::At(self.expected.wrapping_add(end));
        }
        let limit = match self.their_finish {
            TheirFinish::Unknown => window,
            TheirFinish::At(finish) => window.min(finish.wrapping_sub(self.expected)),
            TheirFinish::Reached { .. } => 0,
        };
        let end = end.min(limit);
        let had_gap = self.pieces.has_gap();
        if start < end && self.pieces.add(start, end) {
            let first = skipped as usize;
            let count = (end - start) as usize;
            self.received
                .place(start as usize, &segment.contents[first..first + count]);
        }
        let whole = self.pieces.take_first();
        self.received.keep_placed(whole as usize);
        self.expected = self.expected.wrapping_add(whole);
        if self.their_finish == TheirFinish::At(self.expected) {
            self.expected = self.expected.wrapping_add(1);
            self.their_finish = TheirFinish::Reached {
                after_ours: matches!(self.finish, Finish::Sent | Finish::Acknowledged),
            };
        }
        self.unacknowledged = self.unacknowledged.saturating_add(1);
        let is_urgent = whole == 0
            || had_gap
            || self.pieces.has_gap()
            || self.has_their_finish()
            || self.unacknowledged >= 2;
        let wait = if is_urgent {
            0
        } else {
            WAIT_BEFORE_ACKNOWLEDGING
        };
        let at = now.after(wait);
        self.acknowledge_at = Some(self.acknowledge_at.map_or(at, |before| before.min(at)));
    }

    fn end_when_both_finished(&mut self, now: Moment) {
        if self.finish != Finish::Acknowledged {
            return;
        }
        match self.their_finish {
            TheirFinish::Unknown | TheirFinish::At(_) => {
                self.ends_at = Some(now.after(WAIT_FOR_THEIR_FINISH));
            }
            TheirFinish::Reached { after_ours: true } => {
                self.ends_at = Some(now.after(WAIT_AFTER_BOTH_FINISHED));
            }
            TheirFinish::Reached { after_ours: false } => {
                self.phase = Phase::Ended(End::Finished);
            }
        }
    }

    const fn has_their_finish(&self) -> bool {
        matches!(self.their_finish, TheirFinish::Reached { .. })
    }

    fn have_both_finished(&self) -> bool {
        self.has_their_finish() && self.finish == Finish::Acknowledged
    }

    fn correct(&mut self, now: Moment) {
        let may_answer = self
            .corrected_at
            .is_none_or(|before| now.since(before) >= WAIT_BETWEEN_CORRECTIONS);
        if may_answer {
            self.corrected_at = Some(now);
            self.acknowledge_at = Some(now);
        }
    }

    pub fn next_segment<'room>(
        &mut self,
        now: Moment,
        room: &'room mut [u8; LARGEST_SEGMENT_V4 as usize],
    ) -> Option<Segment<'room>> {
        self.notice_time(now);
        match self.phase {
            Phase::Starting => (self.push == Push::AtLeastOneByte).then(|| self.start(now)),
            Phase::Ended(_) => core::mem::take(&mut self.owes_reset)
                .then(|| self.segment(self.furthest, Mark::Reset, &[])),
            Phase::Open => {
                if self.push == Push::FirstAgain {
                    let count = self.to_send.used().min(self.segment.into());
                    return Some(self.send(self.first_unanswered, count, now, room));
                }
                if let Some(count) = self.count_to_send() {
                    return Some(self.send(self.next, count, now, room));
                }
                self.watch_for_silence(now);
                let is_due = self.acknowledge_at.is_some_and(|at| at <= now);
                is_due.then(|| self.segment(self.next, Mark::Nothing, &[]))
            }
        }
    }

    fn watch_for_silence(&mut self, now: Moment) {
        let waits_for_room = self.their_window == 0 && self.to_send.used() > 0;
        if self.resend_at.is_none() && (self.in_flight() > 0 || waits_for_room) {
            self.resend_at = Some(now.after(self.pace.timeout()));
        }
    }

    fn notice_time(&mut self, now: Moment) {
        let is_past = |moment: Option<Moment>| moment.is_some_and(|moment| moment <= now);
        if self.phase == Phase::Open && is_past(self.ends_at) {
            self.owes_reset = !self.has_their_finish();
            self.phase = Phase::Ended(End::Finished);
        }
        if matches!(self.phase, Phase::Ended(_)) || !is_past(self.resend_at) {
            return;
        }
        let (most, end) = match self.phase {
            Phase::Starting => (MOST_TRIES_TO_START, End::NoAnswer),
            Phase::Open | Phase::Ended(_) => (MOST_TIMEOUTS, End::Lost),
        };
        self.pace.timed_out(self.in_flight(), self.segment.into());
        if self.pace.timeouts_in_a_row() >= most {
            self.owes_reset = self.phase == Phase::Open;
            self.phase = Phase::Ended(end);
            return;
        }
        self.resend_at = None;
        self.push = Push::AtLeastOneByte;
        self.next = self.first_unanswered;
    }

    fn start(&mut self, now: Moment) -> Segment<'static> {
        let after_start = self.first_unanswered.wrapping_add(1);
        if self.furthest != after_start {
            self.furthest = after_start;
            self.pace.sent(after_start, now);
        }
        self.push = Push::Nothing;
        self.resend_at = Some(now.after(self.pace.timeout()));
        Segment {
            acknowledges: None,
            most_in_segment: Some(self.own_segment),
            ..self.segment(self.first_unanswered, Mark::Start, &[])
        }
    }

    fn count_to_send(&self) -> Option<usize> {
        let sent = self.in_flight() as usize;
        let unsent = self.to_send.used().checked_sub(sent)?;
        let has_finish_to_send = matches!(self.finish, Finish::Asked | Finish::Sent);
        if unsent == 0 {
            return has_finish_to_send.then_some(0);
        }
        let must_send = self.push == Push::AtLeastOneByte;
        let allowed = self.their_window.min(self.pace.allowed()) as usize;
        let allowed = allowed.saturating_sub(sent).max(usize::from(must_send));
        let whole = usize::from(self.segment).min(unsent);
        let count = whole.min(allowed);
        (count > 0 && (count == whole || sent == 0 || must_send)).then_some(count)
    }

    fn send<'room>(
        &mut self,
        from: u32,
        count: usize,
        now: Moment,
        room: &'room mut [u8; LARGEST_SEGMENT_V4 as usize],
    ) -> Segment<'room> {
        let skipped = from.wrapping_sub(self.first_unanswered) as usize;
        let contents = &mut room[..count];
        self.to_send.copy(skipped, contents);
        let is_last = skipped + count == self.to_send.used();
        let is_finish = is_last && matches!(self.finish, Finish::Asked | Finish::Sent);
        let occupied = u32::try_from(count).unwrap_or(0) + u32::from(is_finish);
        let end = from.wrapping_add(occupied);
        if is_finish {
            self.finish = Finish::Sent;
        }
        if is_before(self.next, end) {
            self.next = end;
        }
        if is_before(self.furthest, end) {
            self.furthest = end;
            self.pace.sent(end, now);
        }
        self.push = Push::Nothing;
        self.resend_at
            .get_or_insert_with(|| now.after(self.pace.timeout()));
        let mark = if is_finish {
            Mark::Finish
        } else {
            Mark::Nothing
        };
        self.segment(from, mark, contents)
    }

    fn segment<'contents>(
        &mut self,
        sequence: u32,
        mark: Mark,
        contents: &'contents [u8],
    ) -> Segment<'contents> {
        self.acknowledge_at = None;
        self.unacknowledged = 0;
        self.window_end_told = self.window_end();
        Segment {
            ports: self.ports,
            sequence,
            acknowledges: Some(self.expected),
            mark,
            window: u16::try_from(self.window()).unwrap_or(u16::MAX),
            most_in_segment: None,
            contents,
        }
    }

    const fn in_flight(&self) -> u32 {
        self.next.wrapping_sub(self.first_unanswered)
    }

    fn window(&self) -> u32 {
        u32::try_from(self.received.free()).unwrap_or(u32::MAX)
    }

    fn window_end(&self) -> u32 {
        self.expected.wrapping_add(self.window())
    }
}
