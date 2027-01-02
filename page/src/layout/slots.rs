use alloc::collections::BTreeMap;
use alloc::format;
use alloc::rc::Rc;
use alloc::vec::Vec;

use crate::css::kinds::{Areas, Breadth, GridFlow, GridLine, Repeat, Track, TrackEntry};
use crate::css::values::Length;

const FARTHEST: i32 = 2000;
const MOST_REPEATS: usize = 1000;

#[derive(Clone, Default)]
pub struct Lines {
    pub tracks: Vec<Track<Length>>,
    names: BTreeMap<Rc<str>, Vec<i32>>,
    pub fitted: core::ops::Range<usize>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Slot {
    pub row: usize,
    pub column: usize,
    pub rows: usize,
    pub columns: usize,
}

#[derive(Clone, Copy)]
struct Wish {
    start: Option<i32>,
    span: i32,
}

pub struct Slots {
    pub items: Vec<Slot>,
    pub rows: usize,
    pub columns: usize,
    pub before: (usize, usize),
}

fn to_line(count: usize) -> i32 {
    i32::try_from(count).unwrap_or(FARTHEST).min(FARTHEST)
}

fn to_place(line: i32) -> usize {
    usize::try_from(line).unwrap_or(0)
}

fn breadth(track: &Track<Length>, available: f32) -> f32 {
    let of = |breadth: &Breadth<Length>| match breadth {
        Breadth::Length(length) => Some(length.at(available)),
        _ => None,
    };
    match (of(&track.most), of(&track.least)) {
        (Some(most), Some(least)) => most.max(least),
        (Some(size), None) | (None, Some(size)) => size,
        (None, None) => 0.0,
    }
}

impl Lines {
    pub fn read(
        entries: &[TrackEntry<Length>],
        available: Option<f32>,
        gap: f32,
        is_least: bool,
    ) -> Self {
        let mut lines = Self::default();
        let mut fixed = 0.0;
        for entry in entries {
            match entry {
                TrackEntry::Track(track) => {
                    fixed += breadth(track, available.unwrap_or(0.0)) + gap;
                }
                TrackEntry::Repeat(Repeat::Times(times), inside) => {
                    for entry in inside.iter() {
                        if let TrackEntry::Track(track) = entry {
                            let size = breadth(track, available.unwrap_or(0.0)) + gap;
                            fixed += size * f32::from(*times);
                        }
                    }
                }
                _ => {}
            }
        }
        for entry in entries {
            match entry {
                TrackEntry::Repeat(Repeat::Times(times), inside) => {
                    for _ in 0..*times {
                        lines.take(inside);
                    }
                }
                TrackEntry::Repeat(kind, inside) => {
                    let size: f32 = inside
                        .iter()
                        .map(|entry| match entry {
                            TrackEntry::Track(track) => {
                                breadth(track, available.unwrap_or(0.0)) + gap
                            }
                            _ => 0.0,
                        })
                        .sum();
                    let mut times = 1;
                    if let Some(available) = available
                        && size > 0.0
                    {
                        let mut used = fixed + size - gap;
                        while times < MOST_REPEATS
                            && if is_least {
                                used < available - 0.01
                            } else {
                                used + size <= available + 0.01
                            }
                        {
                            used += size;
                            times += 1;
                        }
                    }
                    let start = lines.tracks.len();
                    for _ in 0..times {
                        lines.take(inside);
                    }
                    if *kind == Repeat::Fit {
                        lines.fitted = start..lines.tracks.len();
                    }
                }
                other => lines.take(core::slice::from_ref(other)),
            }
        }
        lines
    }

    fn take(&mut self, entries: &[TrackEntry<Length>]) {
        for entry in entries {
            match entry {
                TrackEntry::Names(names) => {
                    for name in names.iter() {
                        self.name(name, self.tracks.len());
                    }
                }
                TrackEntry::Track(track) => self.tracks.push(track.clone()),
                TrackEntry::Repeat(..) | TrackEntry::Subgrid => {}
            }
        }
    }

    fn name(&mut self, name: &Rc<str>, place: usize) {
        let places = self.names.entry(Rc::clone(name)).or_default();
        let place = to_line(place);
        if !places.contains(&place) {
            places.push(place);
            places.sort_unstable();
        }
    }

    pub fn add_areas(&mut self, areas: &Areas, by_row: bool, auto: &[Track<Length>]) {
        let mut edges: BTreeMap<&Rc<str>, (usize, usize)> = BTreeMap::new();
        let mut count = 0;
        for (row, names) in areas.iter().enumerate() {
            for (column, name) in names.iter().enumerate() {
                let place = if by_row { row } else { column };
                count = count.max(place + 1);
                if &**name == "." {
                    continue;
                }
                let found = edges.entry(name).or_insert((place, place + 1));
                found.0 = found.0.min(place);
                found.1 = found.1.max(place + 1);
            }
        }
        for (name, (start, end)) in edges {
            self.name(&Rc::from(format!("{name}-start")), start);
            self.name(&Rc::from(format!("{name}-end")), end);
        }
        let known = self.tracks.len();
        for place in known..count {
            self.tracks
                .push(automatic(auto, to_line(place) - to_line(known)));
        }
    }

    fn line(&self, line: &GridLine, is_end: bool) -> Option<i32> {
        if line.is_span || line.number == 0 && line.name.is_none() {
            return None;
        }
        let last = to_line(self.tracks.len());
        let Some(name) = &line.name else {
            let place = if line.number > 0 {
                line.number - 1
            } else {
                last + 1 + line.number
            };
            return Some(place.clamp(-FARTHEST, FARTHEST));
        };
        if line.number == 0 {
            let edge = format!("{name}{}", if is_end { "-end" } else { "-start" });
            if let Some(places) = self.names.get(edge.as_str()) {
                return places.first().copied();
            }
        }
        let places = self.names.get(name).map_or(&[][..], Vec::as_slice);
        let number = if line.number == 0 { 1 } else { line.number };
        let count = to_line(places.len());
        let place = if number > 0 {
            let found = places.get(to_place(number - 1)).copied();
            found.unwrap_or(last + number - count)
        } else {
            let found = usize::try_from(count + number).ok();
            let found = found.and_then(|index| places.get(index)).copied();
            found.unwrap_or(number + count)
        };
        Some(place.clamp(-FARTHEST, FARTHEST))
    }

    fn named_span(&self, from: i32, line: &GridLine, forward: bool) -> i32 {
        let number = line.number.clamp(1, FARTHEST);
        let Some(name) = &line.name else {
            return number;
        };
        let places = self.names.get(name).map_or(&[][..], Vec::as_slice);
        let last = to_line(self.tracks.len());
        let mut left = number;
        let mut span = 0;
        while left > 0 && span < FARTHEST {
            span += 1;
            let at = if forward { from + span } else { from - span };
            if places.contains(&at) || at > last || at < 0 {
                left -= 1;
            }
        }
        span
    }

    fn wish(&self, start: &GridLine, end: &GridLine) -> Wish {
        match (self.line(start, false), self.line(end, true)) {
            (Some(from), Some(to)) => {
                let (from, to) = (from.min(to), from.max(to));
                Wish {
                    start: Some(from),
                    span: (to - from).max(1),
                }
            }
            (Some(from), None) => Wish {
                start: Some(from),
                span: if end.is_span {
                    self.named_span(from, end, true)
                } else {
                    1
                },
            },
            (None, Some(to)) => {
                let span = if start.is_span {
                    self.named_span(to, start, false)
                } else {
                    1
                };
                Wish {
                    start: Some(to - span),
                    span,
                }
            }
            (None, None) => {
                let line = if start.is_span { start } else { end };
                let is_plain = line.is_span && line.name.is_none();
                Wish {
                    start: None,
                    span: if is_plain {
                        line.number.clamp(1, FARTHEST)
                    } else {
                        1
                    },
                }
            }
        }
    }
}

pub fn automatic(auto: &[Track<Length>], place: i32) -> Track<Length> {
    let plain = Track {
        least: Breadth::Auto,
        most: Breadth::Auto,
        fit: None,
    };
    if auto.is_empty() {
        return plain;
    }
    let index = place.rem_euclid(to_line(auto.len()).max(1));
    auto.get(to_place(index)).cloned().unwrap_or(plain)
}

#[derive(Default)]
struct Taken {
    lanes: Vec<Vec<bool>>,
}

impl Taken {
    fn is_free(&self, major: usize, minor: usize, majors: usize, minors: usize) -> bool {
        self.lanes
            .iter()
            .skip(major)
            .take(majors)
            .all(|lane| !lane.iter().skip(minor).take(minors).any(|taken| *taken))
    }

    fn take(&mut self, major: usize, minor: usize, majors: usize, minors: usize) {
        if self.lanes.len() < major + majors {
            self.lanes.resize(major + majors, Vec::new());
        }
        for lane in self.lanes.iter_mut().skip(major).take(majors) {
            if lane.len() < minor + minors {
                lane.resize(minor + minors, false);
            }
            for cell in lane.iter_mut().skip(minor).take(minors) {
                *cell = true;
            }
        }
    }
}

impl Slots {
    pub fn place(
        items: &[(&GridLine, &GridLine, &GridLine, &GridLine)],
        rows: &Lines,
        columns: &Lines,
        flow: GridFlow,
    ) -> Self {
        let wishes: Vec<(Wish, Wish)> = items
            .iter()
            .map(|(top, bottom, left, right)| {
                let down = rows.wish(top, bottom);
                let across = columns.wish(left, right);
                if flow.by_column {
                    (across, down)
                } else {
                    (down, across)
                }
            })
            .collect();
        let (known_major, known_minor) = if flow.by_column {
            (columns.tracks.len(), rows.tracks.len())
        } else {
            (rows.tracks.len(), columns.tracks.len())
        };
        let lowest = |pick: fn(&(Wish, Wish)) -> Wish| {
            let starts = wishes.iter().filter_map(|wish| pick(wish).start);
            to_place(-starts.fold(0, i32::min))
        };
        let (before_major, before_minor) = (lowest(|wish| wish.0), lowest(|wish| wish.1));
        let mut minors = known_minor + before_minor;
        for (_, minor) in &wishes {
            let start = minor
                .start
                .map_or(0, |start| to_place(start + to_line(before_minor)));
            minors = minors.max(start + to_place(minor.span));
        }
        let at = |start: i32, before: usize| to_place(start + to_line(before));
        let mut taken = Taken::default();
        let mut found: Vec<Option<(usize, usize)>> = alloc::vec![None; wishes.len()];
        for (index, (major, minor)) in wishes.iter().enumerate() {
            if let (Some(first), Some(second)) = (major.start, minor.start) {
                let place = (at(first, before_major), at(second, before_minor));
                taken.take(place.0, place.1, to_place(major.span), to_place(minor.span));
                found[index] = Some(place);
            }
        }
        let mut cursors: BTreeMap<usize, usize> = BTreeMap::new();
        for (index, (major, minor)) in wishes.iter().enumerate() {
            let (Some(first), None) = (major.start, minor.start) else {
                continue;
            };
            let first = at(first, before_major);
            let spans = (to_place(major.span), to_place(minor.span));
            let mut second = if flow.is_dense {
                0
            } else {
                cursors.get(&first).copied().unwrap_or(0)
            };
            while !taken.is_free(first, second, spans.0, spans.1) {
                second += 1;
            }
            taken.take(first, second, spans.0, spans.1);
            cursors.insert(first, second + spans.1);
            minors = minors.max(second + spans.1);
            found[index] = Some((first, second));
        }
        let mut cursor = (0, 0);
        for (index, (major, minor)) in wishes.iter().enumerate() {
            if found[index].is_some() {
                continue;
            }
            let spans = (to_place(major.span), to_place(minor.span));
            if flow.is_dense {
                cursor = (0, 0);
            }
            if let Some(second) = minor.start {
                let second = at(second, before_minor);
                if second < cursor.1 {
                    cursor.0 += 1;
                }
                cursor.1 = second;
                while !taken.is_free(cursor.0, second, spans.0, spans.1) {
                    cursor.0 += 1;
                }
            } else {
                while cursor.1 + spans.1 > minors
                    || !taken.is_free(cursor.0, cursor.1, spans.0, spans.1)
                {
                    cursor.1 += 1;
                    if cursor.1 + spans.1 > minors {
                        cursor = (cursor.0 + 1, 0);
                    }
                }
            }
            taken.take(cursor.0, cursor.1, spans.0, spans.1);
            found[index] = Some(cursor);
        }
        let known = (known_major + before_major, minors);
        Self::turned(&found, &wishes, known, (before_major, before_minor), flow)
    }

    fn turned(
        found: &[Option<(usize, usize)>],
        wishes: &[(Wish, Wish)],
        (known_major, minors): (usize, usize),
        (before_major, before_minor): (usize, usize),
        flow: GridFlow,
    ) -> Self {
        let mut majors = known_major;
        let mut items = Vec::new();
        for (place, (major, minor)) in found.iter().zip(wishes) {
            let (first, second) = place.unwrap_or_default();
            let spans = (to_place(major.span), to_place(minor.span));
            majors = majors.max(first + spans.0);
            items.push(if flow.by_column {
                Slot {
                    row: second,
                    column: first,
                    rows: spans.1,
                    columns: spans.0,
                }
            } else {
                Slot {
                    row: first,
                    column: second,
                    rows: spans.0,
                    columns: spans.1,
                }
            });
        }
        if flow.by_column {
            Self {
                items,
                rows: minors,
                columns: majors,
                before: (before_minor, before_major),
            }
        } else {
            Self {
                items,
                rows: majors,
                columns: minors,
                before: (before_major, before_minor),
            }
        }
    }
}
