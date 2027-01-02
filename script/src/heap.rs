use crate::atoms::{Atom, Atoms};
use crate::big::Big;
use crate::letters::{Builder, Letters};
use crate::object::{Kind, Object};
use crate::shape::{Flags, Shapes};
use alloc::rc::Rc;
use alloc::vec::Vec;
use core::any::Any;
use core::mem::size_of;

macro_rules! references {
    ($($name:ident,)*) => {
        $(
            #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
            pub struct $name(pub(crate) u32);

            impl $name {
                pub(crate) const fn place(self) -> usize {
                    self.0 as usize
                }
            }
        )*
    };
}

references! { ObjectRef, TextRef, CellRef, BigRef, ShapeRef, }

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Value {
    #[default]
    Undefined,
    Null,
    Hole,
    Bool(bool),
    Number(f64),
    Text(TextRef),
    Symbol(Atom),
    Big(BigRef),
    Object(ObjectRef),
    Cell(CellRef),
}

impl Value {
    #[must_use]
    pub const fn is_nothing(self) -> bool {
        matches!(self, Self::Undefined | Self::Null)
    }

    #[must_use]
    pub const fn object(self) -> Option<ObjectRef> {
        match self {
            Self::Object(object) => Some(object),
            _ => None,
        }
    }
}

enum Text {
    Free,
    Flat(Letters),
    Pair(TextRef, TextRef, u32),
}

struct TextEntry {
    text: Text,
    atom: Option<Atom>,
}

struct Marks(Vec<u64>);

impl Marks {
    fn reset(&mut self, count: usize) {
        self.0.clear();
        self.0.resize(count.div_ceil(64), 0);
    }

    fn set(&mut self, place: usize) -> bool {
        let word = &mut self.0[place / 64];
        let bit = 1 << (place % 64);
        let is_new = *word & bit == 0;
        *word |= bit;
        is_new
    }

    fn has(&self, place: usize) -> bool {
        self.0[place / 64] >> (place % 64) & 1 == 1
    }
}

pub struct Heap {
    pub atoms: Atoms,
    pub shapes: Shapes,
    objects: Vec<Object>,
    texts: Vec<TextEntry>,
    cells: Vec<Value>,
    bigs: Vec<Rc<Big>>,
    free_objects: Vec<u32>,
    free_texts: Vec<u32>,
    free_cells: Vec<u32>,
    free_bigs: Vec<u32>,
    atom_texts: Vec<Option<TextRef>>,
    letters: Vec<TextRef>,
    used: usize,
    next: usize,
    most: usize,
    pub kept: Vec<Value>,
}

pub struct Marker {
    objects: Marks,
    texts: Marks,
    cells: Marks,
    bigs: Marks,
    waiting: Vec<ObjectRef>,
    texts_waiting: Vec<TextRef>,
    weak: Vec<ObjectRef>,
    hosts: Vec<u64>,
}

const FIRST_LIMIT: usize = 4 << 20;
const OBJECT_BYTES: usize = size_of::<Object>();
const TEXT_BYTES: usize = size_of::<TextEntry>();

pub trait Host: Any {
    fn begin_sweep(&mut self, _found: &mut Vec<Value>) {}
    fn reach(&mut self, _id: u64, _found: &mut Vec<Value>) {}
    fn end_sweep(&mut self, _is_alive: &dyn Fn(ObjectRef) -> bool) -> usize {
        0
    }
}

impl Heap {
    #[must_use]
    pub fn new(most: usize) -> Self {
        let mut atoms = Atoms::default();
        crate::names::prepare(&mut atoms);
        let mut heap = Self {
            atoms,
            shapes: Shapes::default(),
            objects: Vec::new(),
            texts: Vec::new(),
            cells: Vec::new(),
            bigs: Vec::new(),
            free_objects: Vec::new(),
            free_texts: Vec::new(),
            free_cells: Vec::new(),
            free_bigs: Vec::new(),
            atom_texts: Vec::new(),
            letters: Vec::new(),
            used: 0,
            next: FIRST_LIMIT,
            most,
            kept: Vec::new(),
        };
        for byte in 0..=u8::MAX {
            let text = heap.add_text(Text::Flat(Letters::narrow(&[byte])));
            heap.letters.push(text);
        }
        heap
    }

    #[must_use]
    pub const fn wants_sweep(&self) -> bool {
        self.used >= self.next
    }

    #[must_use]
    pub const fn is_full(&self) -> bool {
        self.used >= self.most
    }

    #[must_use]
    pub const fn used(&self) -> usize {
        self.used
    }

    pub const fn count(&mut self, bytes: usize) {
        self.used += bytes;
    }

    #[must_use]
    pub const fn has_room(&self, bytes: usize) -> bool {
        self.used.saturating_add(bytes) < self.most
    }

    pub fn add(&mut self, object: Object) -> ObjectRef {
        self.used += OBJECT_BYTES + object.slots.capacity() * size_of::<Value>();
        if let Some(place) = self.free_objects.pop() {
            self.objects[place as usize] = object;
            self.kept.push(Value::Object(ObjectRef(place)));
            return ObjectRef(place);
        }
        self.objects.push(object);
        let object = ObjectRef(place_of(self.objects.len() - 1));
        self.kept.push(Value::Object(object));
        object
    }

    #[must_use]
    pub fn object(&self, object: ObjectRef) -> &Object {
        &self.objects[object.place()]
    }

    pub fn object_mut(&mut self, object: ObjectRef) -> &mut Object {
        &mut self.objects[object.place()]
    }

    pub fn cell(&mut self, value: Value) -> CellRef {
        self.used += size_of::<Value>();
        if let Some(place) = self.free_cells.pop() {
            self.cells[place as usize] = value;
            self.kept.push(Value::Cell(CellRef(place)));
            return CellRef(place);
        }
        self.cells.push(value);
        let cell = CellRef(place_of(self.cells.len() - 1));
        self.kept.push(Value::Cell(cell));
        cell
    }

    #[must_use]
    pub fn in_cell(&self, cell: CellRef) -> Value {
        self.cells[cell.place()]
    }

    pub fn set_cell(&mut self, cell: CellRef, value: Value) {
        self.cells[cell.place()] = value;
    }

    pub fn big(&mut self, value: Big) -> Value {
        self.used += value.bytes() + 32;
        let value = Rc::new(value);
        if let Some(place) = self.free_bigs.pop() {
            self.bigs[place as usize] = value;
            self.kept.push(Value::Big(BigRef(place)));
            return Value::Big(BigRef(place));
        }
        self.bigs.push(value);
        let value = Value::Big(BigRef(place_of(self.bigs.len() - 1)));
        self.kept.push(value);
        value
    }

    #[must_use]
    pub fn in_big(&self, big: BigRef) -> Rc<Big> {
        self.bigs[big.place()].clone()
    }

    fn add_text(&mut self, text: Text) -> TextRef {
        self.used += TEXT_BYTES;
        let entry = TextEntry { text, atom: None };
        if let Some(place) = self.free_texts.pop() {
            self.texts[place as usize] = entry;
            self.kept.push(Value::Text(TextRef(place)));
            return TextRef(place);
        }
        self.texts.push(entry);
        let text = TextRef(place_of(self.texts.len() - 1));
        self.kept.push(Value::Text(text));
        text
    }

    pub fn text_ref(&mut self, letters: Letters) -> TextRef {
        if let Letters::Narrow(bytes) = &letters
            && let [byte] = **bytes
        {
            return self.letters[usize::from(byte)];
        }
        self.used += match &letters {
            Letters::Narrow(bytes) => bytes.len(),
            Letters::Wide(units) => units.len() * 2,
        };
        self.add_text(Text::Flat(letters))
    }

    pub fn text(&mut self, letters: Letters) -> Value {
        Value::Text(self.text_ref(letters))
    }

    pub fn str(&mut self, text: &str) -> Value {
        self.text(Letters::of(text))
    }

    pub fn unit(&mut self, unit: u16) -> Value {
        match u8::try_from(unit) {
            Ok(byte) => Value::Text(self.letters[usize::from(byte)]),
            Err(_) => self.text(Letters::of_units(&[unit])),
        }
    }

    pub fn atom_text(&mut self, atom: Atom) -> Value {
        if let Some(index) = atom.index() {
            return match u8::try_from(index) {
                Ok(digit) if digit < 10 => self.unit(u16::from(digit) + 48),
                _ => self.str(&alloc::format!("{index}")),
            };
        }
        let place = atom.number() as usize;
        if let Some(Some(text)) = self.atom_texts.get(place) {
            return Value::Text(*text);
        }
        let letters = self.atoms.letters(atom);
        let text = self.text_ref(letters);
        self.texts[text.place()].atom = Some(atom);
        if self.atom_texts.len() <= place {
            self.atom_texts.resize(place + 1, None);
        }
        self.atom_texts[place] = Some(text);
        Value::Text(text)
    }

    pub fn atom_of(&mut self, text: TextRef) -> Atom {
        if let Some(atom) = self.texts[text.place()].atom {
            return atom;
        }
        let letters = self.letters(text);
        let atom = self.atoms.intern_letters(&letters);
        self.texts[text.place()].atom = Some(atom);
        atom
    }

    #[must_use]
    pub fn known_atom(&self, text: TextRef) -> Option<Atom> {
        self.texts[text.place()].atom
    }

    #[must_use]
    pub fn length(&self, text: TextRef) -> usize {
        match &self.texts[text.place()].text {
            Text::Free => 0,
            Text::Flat(letters) => letters.len(),
            Text::Pair(_, _, length) => *length as usize,
        }
    }

    pub fn letters(&mut self, text: TextRef) -> Letters {
        if let Text::Flat(letters) = &self.texts[text.place()].text {
            return letters.clone();
        }
        let mut whole = Builder::default();
        let mut waiting = Vec::from([text]);
        while let Some(part) = waiting.pop() {
            match &self.texts[part.place()].text {
                Text::Flat(letters) => whole.push(letters),
                Text::Pair(one, two, _) => waiting.extend([*two, *one]),
                Text::Free => {}
            }
        }
        let letters = whole.finish();
        self.used += letters.len();
        self.texts[text.place()].text = Text::Flat(letters.clone());
        letters
    }

    #[must_use]
    pub fn unit_at(&self, text: TextRef, place: usize) -> Option<Option<u16>> {
        match &self.texts[text.place()].text {
            Text::Flat(letters) => Some(letters.at(place)),
            _ => None,
        }
    }

    #[must_use]
    pub fn are_same(&self, one: TextRef, two: TextRef) -> Option<bool> {
        if one == two {
            return Some(true);
        }
        if self.length(one) != self.length(two) {
            return Some(false);
        }
        match (&self.texts[one.place()].text, &self.texts[two.place()].text) {
            (Text::Flat(one), Text::Flat(two)) => Some(one == two),
            _ => None,
        }
    }

    #[must_use]
    pub fn join(&mut self, one: TextRef, two: TextRef) -> Option<TextRef> {
        const SHORT: usize = 24;
        let (first, second) = (self.length(one), self.length(two));
        if first == 0 {
            return Some(two);
        }
        if second == 0 {
            return Some(one);
        }
        let length = first + second;
        if length > MOST_LETTERS {
            return None;
        }
        if length <= SHORT {
            let letters = self.letters(one).joined(&self.letters(two));
            return Some(self.text_ref(letters));
        }
        let length = u32::try_from(length).ok()?;
        Some(self.add_text(Text::Pair(one, two, length)))
    }

    pub fn sweep(
        &mut self,
        mut host: Option<&mut dyn Host>,
        roots: impl FnOnce(&mut Marker, &Self),
    ) {
        let mut marker = Marker {
            objects: Marks(Vec::new()),
            texts: Marks(Vec::new()),
            cells: Marks(Vec::new()),
            bigs: Marks(Vec::new()),
            waiting: Vec::new(),
            texts_waiting: Vec::new(),
            weak: Vec::new(),
            hosts: Vec::new(),
        };
        marker.objects.reset(self.objects.len());
        marker.texts.reset(self.texts.len());
        marker.cells.reset(self.cells.len());
        marker.bigs.reset(self.bigs.len());
        for text in &self.letters {
            marker.texts.set(text.place());
        }
        for value in &self.kept {
            marker.value(*value, self);
        }
        roots(&mut marker, self);
        if let Some(host) = &mut host {
            let mut found = Vec::new();
            host.begin_sweep(&mut found);
            self.add_found(&found, &mut marker);
        }
        self.trace(&mut marker, &mut host);
        loop {
            let mut has_more = false;
            for holder in marker.weak.clone() {
                let Kind::WeakMap(map) = &self.objects[holder.place()].kind else {
                    continue;
                };
                for (key, value) in map.pairs() {
                    if marker.is_alive(key) {
                        has_more |= marker.value_is_new(value);
                    }
                }
            }
            self.trace(&mut marker, &mut host);
            if !has_more {
                break;
            }
        }
        self.free(&marker);
        if let Some(host) = host {
            self.used += host.end_sweep(&|object| marker.objects.has(object.place()));
        }
        self.next = (self.used * 2).clamp(FIRST_LIMIT, self.most.max(FIRST_LIMIT));
    }

    fn add_found(&self, found: &[Value], marker: &mut Marker) {
        for value in found {
            let is_needed = value.object().is_none_or(|object| {
                let object = &self.objects[object.place()];
                !matches!(object.kind, Kind::Host(..)) || !object.slots.is_empty()
            });
            if is_needed {
                marker.value(*value, self);
            }
        }
    }

    fn trace(&mut self, marker: &mut Marker, host: &mut Option<&mut dyn Host>) {
        loop {
            if let Some(object) = marker.waiting.pop() {
                let here = &self.objects[object.place()];
                here.trace(object, marker, self);
                self.shapes.mark(here.shape);
                continue;
            }
            if let Some(text) = marker.texts_waiting.pop() {
                if let Text::Pair(one, two, _) = self.texts[text.place()].text {
                    marker.text(one);
                    marker.text(two);
                }
                continue;
            }
            if let Some(id) = marker.hosts.pop() {
                if let Some(host) = host {
                    let mut found = Vec::new();
                    host.reach(id, &mut found);
                    self.add_found(&found, marker);
                }
                continue;
            }
            let Some(shape) = self.shapes.next_waiting() else {
                return;
            };
            if let Some(prototype) = self.shapes.prototype(shape) {
                marker.object(prototype);
            }
        }
    }

    fn free(&mut self, marker: &Marker) {
        self.used = 0;
        self.free_objects.clear();
        for (place, object) in self.objects.iter_mut().enumerate().rev() {
            if marker.objects.has(place) {
                object.forget_dead(marker);
                self.used += OBJECT_BYTES + object.bytes();
            } else {
                if !matches!(object.kind, Kind::Free) {
                    *object = Object::free();
                }
                self.free_objects.push(place_of(place));
            }
        }
        self.free_texts.clear();
        for (place, entry) in self.texts.iter_mut().enumerate().rev() {
            let is_alive = marker.texts.has(place);
            if is_alive {
                self.used += TEXT_BYTES
                    + match &entry.text {
                        Text::Flat(Letters::Narrow(bytes)) => bytes.len(),
                        Text::Flat(Letters::Wide(units)) => units.len() * 2,
                        _ => 0,
                    };
                if let Some(atom) = entry.atom {
                    self.atoms.keep(atom);
                }
            } else {
                entry.text = Text::Free;
                entry.atom = None;
                self.free_texts.push(place_of(place));
            }
        }
        for text in &mut self.atom_texts {
            if text.is_some_and(|text| !marker.texts.has(text.place())) {
                *text = None;
            }
        }
        self.free_cells.clear();
        for (place, cell) in self.cells.iter_mut().enumerate().rev() {
            if marker.cells.has(place) {
                self.used += size_of::<Value>();
            } else {
                *cell = Value::Undefined;
                self.free_cells.push(place_of(place));
            }
        }
        self.free_bigs.clear();
        let nothing = Rc::new(Big::default());
        for (place, big) in self.bigs.iter_mut().enumerate().rev() {
            if marker.bigs.has(place) {
                self.used += big.bytes() + 32;
            } else {
                *big = nothing.clone();
                self.free_bigs.push(place_of(place));
            }
        }
        self.shapes.sweep(&self.atoms);
        self.atoms.sweep();
    }

    pub fn plain(&mut self, prototype: Option<ObjectRef>, kind: Kind) -> ObjectRef {
        let shape = self.shapes.root(prototype);
        if let Some(prototype) = prototype {
            self.objects[prototype.place()].is_prototype = true;
        }
        self.add(Object::new(shape, kind))
    }

    pub fn add_slot(&mut self, object: ObjectRef, name: Atom, value: Value, flags: Flags) {
        let here = &mut self.objects[object.place()];
        if here.is_prototype {
            self.shapes.epoch += 1;
        }
        here.shape = self.shapes.with(here.shape, name, flags);
        let before = here.slots.capacity();
        here.slots.push(value);
        self.used += (here.slots.capacity() - before) * size_of::<Value>();
    }
}

pub const MOST_LETTERS: usize = (1 << 28) - 16;

fn place_of(place: usize) -> u32 {
    u32::try_from(place).unwrap_or(u32::MAX)
}

impl Marker {
    pub fn object(&mut self, object: ObjectRef) {
        if self.objects.set(object.place()) {
            self.waiting.push(object);
        }
    }

    pub fn host(&mut self, id: u64) {
        self.hosts.push(id);
    }

    pub fn weak(&mut self, object: ObjectRef) {
        self.weak.push(object);
    }

    #[must_use]
    pub fn is_alive(&self, value: Value) -> bool {
        match value {
            Value::Object(object) => self.objects.has(object.place()),
            _ => true,
        }
    }

    pub fn text(&mut self, text: TextRef) {
        if self.texts.set(text.place()) {
            self.texts_waiting.push(text);
        }
    }

    fn value_is_new(&mut self, value: Value) -> bool {
        let is_new = match value {
            Value::Object(object) => !self.objects.has(object.place()),
            Value::Text(text) => !self.texts.has(text.place()),
            Value::Big(big) => !self.bigs.has(big.place()),
            _ => false,
        };
        self.value_alone(value);
        is_new
    }

    fn value_alone(&mut self, value: Value) {
        match value {
            Value::Object(object) => self.object(object),
            Value::Text(text) => self.text(text),
            Value::Big(big) => {
                self.bigs.set(big.place());
            }
            _ => {}
        }
    }

    pub fn value(&mut self, value: Value, heap: &Heap) {
        match value {
            Value::Cell(cell) => self.cell(cell, heap),
            Value::Symbol(atom) => heap.atoms.keep(atom),
            _ => self.value_alone(value),
        }
    }

    pub fn all(&mut self, values: &[Value], heap: &Heap) {
        for value in values {
            self.value(*value, heap);
        }
    }

    pub fn cell(&mut self, cell: CellRef, heap: &Heap) {
        if self.cells.set(cell.place()) {
            self.value(heap.in_cell(cell), heap);
        }
    }
}
