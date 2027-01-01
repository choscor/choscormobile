use core::ops::BitOr;

use crate::view::{
    Hit, Kind, Layer, Meaning, Role, Snap, Spills, Stick, Style, TouchUse, View, Writing,
};
use crate::wire::{WireError, decode_few};

const MOST_BYTES: usize = 64 << 10;
const MOST_VIEWS: usize = 200;
const DEEPEST: usize = 24;
const MOST_TEXT: usize = 8 << 10;
const MOST_COSTLY: usize = 16;
const GROUP: usize = 3;
const MOST_STEPS: usize = 500;
const SMALLEST_TEXT_COST: usize = 32;
const SHRINKING: usize = 16;
pub const WORK: usize = 10_000;

#[derive(Default)]
struct Count {
    text: usize,
    costly: usize,
    steps: usize,
}

pub fn read_frame(bytes: &[u8]) -> Result<View, WireError> {
    if bytes.len() > MOST_BYTES {
        return Err(WireError::TooMuchInFrame);
    }
    let mut view = decode_few(bytes, MOST_VIEWS).map_err(|error| match error {
        WireError::TooManyViews => WireError::TooMuchInFrame,
        other => other,
    })?;
    Count::default().check(&mut view, 0)?;
    Ok(view)
}

impl Count {
    fn check(&mut self, view: &mut View, depth: usize) -> Result<(), WireError> {
        if depth >= DEEPEST {
            return Err(WireError::TooDeep);
        }
        match &view.kind {
            Kind::Scroll(_) | Kind::Field(_) | Kind::Picture(_) | Kind::Frame(_) => {
                return Err(WireError::NotInFrame);
            }
            Kind::Text(text) => self.text += text.len(),
            Kind::Shape(drawing) => {
                self.steps += drawing.step_count();
                self.costly += usize::from(drawing.is_dashed());
            }
            _ => {}
        }
        self.costly += costs(view);
        self.quiet(&mut view.style);
        if self.text > MOST_TEXT || self.costly > MOST_COSTLY || self.steps > MOST_STEPS {
            return Err(WireError::TooMuchInFrame);
        }
        let mut parts = view.parts_mut();
        parts.try_for_each(|part| self.check(part, depth + 1))
    }

    fn quiet(&mut self, style: &mut Style) {
        if let Some(meaning) = &mut style.meaning {
            self.text += said(meaning);
            if !matches!(meaning.role, Role::Heading | Role::Picture) {
                meaning.role = Role::Plain;
            }
        }
        style.key = None;
        style.name = None;
        style.shared = None;
        style.swap = None;
        style.near = None;
        style.jump = None;
        style.focus = None;
        style.transition = None;
        style.animate = None;
        style.touch = TouchUse::NONE;
        style.spills = Spills(0);
        style.snap = Snap::Free;
        style.stick = Stick::Moves;
        style.hit = Hit {
            reach: 0.0,
            is_round: false,
        };
        style.writing = Writing {
            selectable: Some(false),
            ..style.writing
        };
    }
}

const fn said(meaning: &Meaning) -> usize {
    meaning.label.len()
        + meaning.value.len()
        + meaning.hint.len()
        + meaning.language.len()
        + meaning.group.len()
}

fn costs(view: &View) -> usize {
    let style = &view.style;
    let paints = [style.shadow.is_some(), style.gradient.is_some()];
    let groups = [
        style.effects.is_some(),
        style.material.is_some(),
        style.layer == Layer::Mask,
        style.clip && style.corners.is_some(),
    ];
    let count = |all: &[bool]| all.iter().filter(|&&is_used| is_used).count();
    count(&paints) + count(&groups) * GROUP
}

pub const fn measuring_cost(view: &View) -> usize {
    let Kind::Text(text) = &view.kind else {
        return 1;
    };
    let once = 1 + text.len() / SMALLEST_TEXT_COST;
    if view.style.writing.least_size.is_some() {
        once * SHRINKING
    } else {
        once
    }
}

pub fn fill_frames<'a>(view: &mut View, find: &impl Fn(&str) -> Option<&'a View>) -> bool {
    if let Kind::Frame(name) = &view.kind {
        view.children = find(name).cloned().into_iter().collect();
        return true;
    }
    let filled = view.parts_mut().map(|part| fill_frames(part, find));
    filled.fold(false, BitOr::bitor)
}
