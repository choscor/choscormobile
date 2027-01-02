use alloc::rc::Rc;
use alloc::vec::Vec;

use super::block::Column;
use super::tree::{BoxId, Kind};
use super::{Fragment, Frame, Layouter, Room};
use crate::css::kinds::{LineHeight, OverflowWrap, SpaceCollapse, TextCase, WordBreak, WrapMode};
use crate::css::properties::Style;
use crate::fonts::{Choice, Letter};

pub const SOFT_HYPHEN: char = '\u{AD}';
const OBJECT: char = '\u{FFFC}';

#[derive(Clone, Debug)]
pub enum Part {
    Letter(char, Letter),
    Open,
    Close,
    Atom(Option<Rc<Fragment>>),
    Break,
    Float,
    Out,
    Block,
}

#[derive(Clone, Debug)]
pub struct Cell {
    pub part: Part,
    pub id: BoxId,
    pub width: f32,
    pub least: f32,
    pub is_loose: bool,
    pub can_break: bool,
    pub can_split: bool,
}

struct Collector<'c, 'l> {
    layouter: &'c Layouter<'l>,
    column: Option<&'c Column>,
    cells: Vec<Cell>,
    after_space: bool,
    in_word: bool,
}

impl Cell {
    pub const fn is_solid(&self) -> bool {
        matches!(self.part, Part::Letter(..) | Part::Atom(_)) && !self.is_loose
    }

    const fn letter(&self) -> Option<char> {
        match self.part {
            Part::Letter(letter, _) => Some(letter),
            Part::Atom(_) => Some(OBJECT),
            _ => None,
        }
    }
}

const fn is_wide(letter: char) -> bool {
    matches!(u32::from_le_bytes((letter as u32).to_le_bytes()),
        0x1100..=0x11FF | 0x2E80..=0x2FFF | 0x3040..=0xA4CF | 0xAC00..=0xD7FF
        | 0xF900..=0xFAFF | 0xFF00..=0xFFEF | 0x1F000..=0x3_FFFF)
}

const fn joins_before(letter: char) -> bool {
    matches!(
        letter,
        ')' | ']'
            | '}'
            | '!'
            | '?'
            | ','
            | '.'
            | ':'
            | ';'
            | '%'
            | '”'
            | '’'
            | '»'
            | '…'
            | '、'
            | '。'
            | '，'
            | '．'
            | '）'
            | '」'
            | '』'
            | '】'
            | '！'
            | '？'
            | '：'
            | '；'
            | 'ー'
            | '々'
            | '\u{300}'..='\u{36F}' | '\u{200D}' | '\u{FE0F}'
    )
}

const fn joins_after(letter: char) -> bool {
    matches!(
        letter,
        '(' | '[' | '{' | '“' | '‘' | '«' | '（' | '「' | '『' | '【' | '\u{200D}'
    )
}

const fn holds_together(letter: char) -> bool {
    matches!(
        letter,
        '\u{A0}' | '\u{202F}' | '\u{2011}' | '\u{2060}' | '\u{FEFF}'
    )
}

fn breaks_between(before: char, after: char, style: &Style) -> bool {
    if holds_together(before) || holds_together(after) || after == ' ' || after == '\u{200B}' {
        return false;
    }
    if before == ' ' || before == '\u{200B}' || before == SOFT_HYPHEN || before == '\t' {
        return true;
    }
    if before == OBJECT || after == OBJECT {
        return true;
    }
    if joins_before(after) || joins_after(before) {
        return false;
    }
    let word_break = style.text.word_break;
    if word_break == WordBreak::All {
        return true;
    }
    if (is_wide(before) || is_wide(after)) && word_break != WordBreak::Keep {
        return true;
    }
    match before {
        '-' | '/' => after.is_alphabetic(),
        '\u{2010}' | '–' | '—' => true,
        _ => false,
    }
}

impl Collector<'_, '_> {
    fn push(&mut self, part: Part, id: BoxId, width: f32) {
        self.cells.push(Cell {
            part,
            id,
            width,
            least: width,
            is_loose: false,
            can_break: false,
            can_split: false,
        });
    }

    fn inside(&mut self, parent: BoxId) {
        for child in &self.layouter.of(parent).children {
            let child = *child;
            let found = self.layouter.of(child);
            if found.is_out() {
                self.push(Part::Out, child, 0.0);
                continue;
            }
            if found.is_floating() {
                let mut width = 0.0;
                if self.column.is_none() {
                    width = self.layouter.margin_widths(child).most;
                }
                self.push(Part::Float, child, width);
                continue;
            }
            match &found.kind {
                Kind::Text(text) => self.text(child, text),
                Kind::Break => {
                    self.push(Part::Break, child, 0.0);
                    self.after_space = true;
                    self.in_word = false;
                }
                Kind::Element
                    if found.style.shape.display == crate::css::kinds::Display::Inline =>
                {
                    let basis = self.column.map_or(0.0, |column| column.width);
                    let frame = Frame::of(&found.style, basis);
                    let edge = |side| frame.margin(side) + frame.border[side] + frame.padding[side];
                    self.push(Part::Open, child, edge(3));
                    self.inside(child);
                    self.push(Part::Close, child, edge(1));
                }
                _ if found.is_inline() => self.atom(child),
                _ => {
                    let widths = if self.column.is_none() {
                        self.layouter.margin_widths(child)
                    } else {
                        super::Widths::default()
                    };
                    self.push(Part::Block, child, widths.most);
                    if let Some(cell) = self.cells.last_mut() {
                        cell.least = widths.least;
                    }
                    self.after_space = true;
                }
            }
        }
    }

    fn atom(&mut self, id: BoxId) {
        self.after_space = false;
        self.in_word = false;
        let layouter = self.layouter;
        let Some(column) = self.column else {
            let widths = layouter.margin_widths(id);
            self.push(Part::Atom(None), id, widths.most);
            if let Some(cell) = self.cells.last_mut() {
                cell.least = widths.least;
            }
            return;
        };
        let room: Room = Layouter::float_room(column);
        let fragment = layouter.place(id, &room);
        let frame = Frame::of(layouter.style(id), column.width);
        let width = fragment.size.0 + frame.margins_across();
        self.push(Part::Atom(Some(fragment)), id, width);
    }

    fn text(&mut self, id: BoxId, text: &str) {
        let style = self.layouter.style(id);
        let choice = self.layouter.fonts.choose(style);
        let case = style.text.text_transform;
        let collapse = style.text.space_collapse;
        for letter in text.chars() {
            let is_space = matches!(letter, ' ' | '\n' | '\t' | '\r' | '\u{C}');
            let keeps_lines =
                collapse != SpaceCollapse::Collapse && collapse != SpaceCollapse::PreserveSpaces;
            if letter == '\n' && keeps_lines {
                if collapse == SpaceCollapse::PreserveBreaks {
                    while self.cells.last().is_some_and(|cell| cell.is_loose) {
                        self.cells.pop();
                    }
                }
                self.push(Part::Break, id, 0.0);
                self.after_space = collapse == SpaceCollapse::PreserveBreaks;
                self.in_word = false;
                continue;
            }
            if is_space {
                self.in_word = false;
                let collapses = matches!(
                    collapse,
                    SpaceCollapse::Collapse | SpaceCollapse::PreserveBreaks
                );
                if collapses && self.after_space {
                    continue;
                }
                let shown = if letter == '\t' && !collapses {
                    '\t'
                } else {
                    ' '
                };
                self.letter(id, style, &choice, shown, collapses);
                self.after_space = collapses;
                continue;
            }
            self.after_space = false;
            let was_in_word = self.in_word;
            self.in_word = letter.is_alphanumeric() || was_in_word && matches!(letter, '\'' | '’');
            match case {
                TextCase::Upper => {
                    for letter in letter.to_uppercase() {
                        self.letter(id, style, &choice, letter, false);
                    }
                }
                TextCase::Lower => {
                    for letter in letter.to_lowercase() {
                        self.letter(id, style, &choice, letter, false);
                    }
                }
                TextCase::Capital if !was_in_word => {
                    for letter in letter.to_uppercase() {
                        self.letter(id, style, &choice, letter, false);
                    }
                }
                _ => self.letter(id, style, &choice, letter, false),
            }
        }
    }

    fn letter(&mut self, id: BoxId, style: &Style, choice: &Choice, letter: char, is_loose: bool) {
        let found = self.layouter.fonts.letter(choice, letter);
        let mut width = found.advance;
        if width > 0.0 {
            width += style.text.letter_spacing;
        }
        if matches!(letter, ' ' | '\u{A0}') {
            width += style.text.word_spacing;
        }
        if letter == '\t' {
            width = match style.text.tab_size {
                LineHeight::Times(times) => times * width,
                LineHeight::Length(length) => length,
                LineHeight::Normal => width,
            };
        }
        self.push(Part::Letter(letter, found), id, width);
        let text = &style.text;
        if let Some(cell) = self.cells.last_mut() {
            cell.is_loose = is_loose;
            cell.can_split = text.wrap_mode == WrapMode::Wrap
                && (text.overflow_wrap != OverflowWrap::Normal
                    || text.word_break == WordBreak::Word);
        }
    }
}

impl Layouter<'_> {
    pub(super) fn cells(&self, id: BoxId, column: Option<&Column>) -> Vec<Cell> {
        let mut collector = Collector {
            layouter: self,
            column,
            cells: Vec::new(),
            after_space: false,
            in_word: false,
        };
        collector.inside(id);
        let mut cells = collector.cells;
        self.mark_breaks(&mut cells);
        cells
    }

    fn mark_breaks(&self, cells: &mut [Cell]) {
        let mut before: Option<(char, BoxId)> = None;
        let mut place = 0;
        for index in 0..cells.len() {
            match cells[index].part {
                Part::Close => {
                    place = index + 1;
                    continue;
                }
                Part::Open | Part::Float | Part::Out => continue,
                Part::Break | Part::Block => {
                    before = None;
                    place = index + 1;
                    continue;
                }
                Part::Letter(..) | Part::Atom(_) => {}
            }
            let Some(letter) = cells[index].letter() else {
                continue;
            };
            let id = cells[index].id;
            if let Some((last, last_id)) = before {
                let owner = if last == ' ' || last != OBJECT {
                    last_id
                } else {
                    id
                };
                let style = self.style(owner);
                let wraps = style.text.wrap_mode == WrapMode::Wrap
                    || last == OBJECT && self.style(id).text.wrap_mode == WrapMode::Wrap;
                if wraps && breaks_between(last, letter, style) {
                    cells[place].can_break = true;
                }
            }
            before = Some((letter, id));
            place = index + 1;
        }
    }
}
