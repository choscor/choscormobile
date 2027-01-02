use crate::atoms::Atom;
use crate::code::Code;
use crate::heap::{BigRef, CellRef, Heap, Marker, ObjectRef, ShapeRef, TextRef, Value};
use crate::pattern::Program;
use crate::run::{Frame, Native};
use crate::table::Table;
use alloc::boxed::Box;
use alloc::rc::Rc;
use alloc::vec::Vec;
use core::mem::size_of;

#[derive(Debug)]
pub struct Closure {
    pub code: Rc<Code>,
    pub captures: Rc<[CellRef]>,
    pub home: Option<ObjectRef>,
    pub fields: Option<ObjectRef>,
}

pub struct Bound {
    pub target: ObjectRef,
    pub this: Value,
    pub values: Vec<Value>,
}

pub struct Pattern {
    pub program: Rc<Program>,
    pub source: Atom,
    pub flags: Atom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Waiting,
    Kept,
    Broken,
}

pub struct Promise {
    pub state: State,
    pub value: Value,
    pub waiting: Vec<Reaction>,
    pub is_handled: bool,
}

#[derive(Clone, Copy)]
pub enum Reaction {
    Resume(ObjectRef),
    Finish(ObjectRef),
    ReturnInto(ObjectRef),
    Proceed(u32),
    Call {
        kept: Value,
        broken: Value,
        promise: Option<ObjectRef>,
        resolve: Value,
        reject: Value,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Walked {
    Keys,
    Values,
    Entries,
}

pub enum Walk {
    Array {
        holder: Value,
        place: usize,
        what: Walked,
    },
    Table {
        holder: Option<ObjectRef>,
        place: usize,
        what: Walked,
    },
    Text {
        text: TextRef,
        place: usize,
    },
    Names {
        holder: ObjectRef,
        names: Vec<Atom>,
        place: usize,
    },
    Matches {
        pattern: ObjectRef,
        text: TextRef,
        is_global: bool,
        is_unicode: bool,
        is_done: bool,
    },
    Helper(Box<Helper>),
}

pub struct Helper {
    pub source: Value,
    pub next: Value,
    pub call: Value,
    pub inner: Option<(Value, Value)>,
    pub left: f64,
    pub count: f64,
    pub kind: HelperKind,
    pub is_done: bool,
    pub is_running: bool,
    pub is_started: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HelperKind {
    Map,
    Filter,
    Take,
    Drop,
    FlatMap,
    Wrapped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Fresh,
    Paused,
    Running,
    Finished,
}

pub struct Generator {
    pub step: Step,
    pub frame: Option<Box<Frame>>,
    pub stack: Vec<Value>,
    pub is_async: bool,
    pub promise: Option<ObjectRef>,
    pub queue: Vec<(Way, Value, ObjectRef)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Next,
    Throw,
    Return,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Number {
    I8,
    U8,
    Clamped,
    I16,
    U16,
    I32,
    U32,
    F16,
    F32,
    F64,
    I64,
    U64,
}

#[derive(Clone, Copy, Debug)]
pub struct View {
    pub buffer: ObjectRef,
    pub number: Number,
    pub start: usize,
    pub length: Option<usize>,
}

#[derive(Default)]
pub enum Kind {
    #[default]
    Plain,
    Free,
    Array,
    Arguments,
    Function(Box<Closure>),
    Native(&'static Native, Box<[Value]>),
    Bound(Box<Bound>),
    Accessor {
        get: Value,
        set: Value,
    },
    Error,
    Bool(bool),
    Number(f64),
    Text(TextRef),
    Symbol(Atom),
    Big(BigRef),
    Date(f64),
    Pattern(Box<Pattern>),
    Map(Box<Table>),
    Set(Box<Table>),
    WeakMap(Box<Table>),
    WeakRef(Value),
    Cleaner(Value),
    Promise(Box<Promise>),
    Generator(Box<Generator>),
    Walk(Box<Walk>),
    Proxy(Box<(Option<ObjectRef>, ObjectRef, bool)>),
    Buffer(Vec<u8>),
    View(Box<View>),
    Data(Box<View>),
    Module(u32),
    Speaker(Box<crate::speech::Speaker>),
    Host(u32, u64),
    Held(u32, Vec<Value>),
    Named(u32, Vec<Value>),
}

#[expect(clippy::struct_excessive_bools)]
pub struct Object {
    pub kind: Kind,
    pub slots: Vec<Value>,
    pub elements: Vec<Value>,
    pub shape: ShapeRef,
    pub length: u32,
    pub is_prototype: bool,
    pub is_closed: bool,
    pub is_lazy: bool,
    pub is_fixed: bool,
}

impl Object {
    #[must_use]
    pub const fn new(shape: ShapeRef, kind: Kind) -> Self {
        Self {
            kind,
            slots: Vec::new(),
            elements: Vec::new(),
            shape,
            length: 0,
            is_prototype: false,
            is_closed: false,
            is_lazy: false,
            is_fixed: false,
        }
    }

    #[must_use]
    pub fn kind_is_array_length(&self, name: Atom) -> bool {
        name == crate::names::LENGTH && matches!(self.kind, Kind::Array)
    }

    #[must_use]
    pub fn held(&self, sort: u32) -> Option<&[Value]> {
        match &self.kind {
            Kind::Held(known, values) | Kind::Named(known, values) if *known == sort => {
                Some(values)
            }
            _ => None,
        }
    }

    pub const fn held_mut(&mut self) -> Option<&mut Vec<Value>> {
        match &mut self.kind {
            Kind::Held(_, values) | Kind::Named(_, values) => Some(values),
            _ => None,
        }
    }

    #[must_use]
    pub const fn free() -> Self {
        Self::new(ShapeRef(0), Kind::Free)
    }

    #[must_use]
    pub fn bytes(&self) -> usize {
        let inner = match &self.kind {
            Kind::Function(_) => size_of::<Closure>(),
            Kind::Map(table) | Kind::Set(table) | Kind::WeakMap(table) => table.bytes(),
            Kind::Buffer(bytes) => bytes.len(),
            Kind::Generator(generator) => {
                size_of::<Generator>() + generator.stack.len() * size_of::<Value>()
            }
            Kind::Plain | Kind::Array | Kind::Host(..) => 0,
            Kind::Held(_, values) | Kind::Named(_, values) => {
                values.capacity() * size_of::<Value>()
            }
            _ => 64,
        };
        (self.slots.capacity() + self.elements.capacity()) * size_of::<Value>() + inner
    }

    pub fn trace(&self, own: ObjectRef, marker: &mut Marker, heap: &Heap) {
        for value in self.slots.iter().chain(&self.elements) {
            marker.value(*value, heap);
        }
        match &self.kind {
            Kind::Function(closure) => {
                for cell in &*closure.captures {
                    marker.cell(*cell, heap);
                }
                for object in closure.home.iter().chain(&closure.fields) {
                    marker.object(*object);
                }
            }
            Kind::Native(_, values) => marker.all(values, heap),
            Kind::Bound(bound) => {
                marker.object(bound.target);
                marker.value(bound.this, heap);
                marker.all(&bound.values, heap);
            }
            Kind::Accessor { get, set } => marker.all(&[*get, *set], heap),
            Kind::Text(text) => marker.text(*text),
            Kind::Symbol(atom) => heap.atoms.keep(*atom),
            Kind::Big(big) => marker.value(Value::Big(*big), heap),
            Kind::Pattern(pattern) => {
                heap.atoms.keep(pattern.source);
                heap.atoms.keep(pattern.flags);
            }
            Kind::Map(table) | Kind::Set(table) => {
                for (key, value) in table.pairs() {
                    marker.all(&[key, value], heap);
                }
            }
            Kind::WeakMap(_) => marker.weak(own),
            Kind::Cleaner(value) => marker.value(*value, heap),
            Kind::Promise(promise) => {
                marker.value(promise.value, heap);
                for reaction in &promise.waiting {
                    reaction.trace(marker, heap);
                }
            }
            Kind::Generator(generator) => {
                if let Some(frame) = &generator.frame {
                    frame.trace(marker, heap);
                }
                marker.all(&generator.stack, heap);
                if let Some(object) = &generator.promise {
                    marker.object(*object);
                }
                for (_, value, promise) in &generator.queue {
                    marker.value(*value, heap);
                    marker.object(*promise);
                }
            }
            Kind::Walk(walk) => walk.trace(marker, heap),
            Kind::Host(_, id) => marker.host(*id),
            Kind::Held(_, values) | Kind::Named(_, values) => marker.all(values, heap),
            Kind::Proxy(pair) => {
                for object in pair.0.iter().chain([&pair.1]) {
                    marker.object(*object);
                }
            }
            Kind::View(view) | Kind::Data(view) => marker.object(view.buffer),
            _ => {}
        }
    }

    pub fn forget_dead(&mut self, marker: &Marker) {
        match &mut self.kind {
            Kind::WeakMap(table) => table.keep_only(|key| marker.is_alive(key)),
            Kind::WeakRef(value) if !marker.is_alive(*value) => *value = Value::Undefined,
            _ => {}
        }
    }
}

impl Reaction {
    pub fn trace(&self, marker: &mut Marker, heap: &Heap) {
        match self {
            Self::Resume(object) | Self::Finish(object) | Self::ReturnInto(object) => {
                marker.object(*object);
            }
            Self::Proceed(_) => {}
            Self::Call {
                kept,
                broken,
                promise,
                resolve,
                reject,
            } => {
                marker.all(&[*kept, *broken, *resolve, *reject], heap);
                if let Some(promise) = promise {
                    marker.object(*promise);
                }
            }
        }
    }
}

impl Walk {
    fn trace(&self, marker: &mut Marker, heap: &Heap) {
        match self {
            Self::Array { holder, .. } => marker.value(*holder, heap),
            Self::Table { holder, .. } => {
                if let Some(holder) = holder {
                    marker.object(*holder);
                }
            }
            Self::Text { text, .. } => marker.text(*text),
            Self::Names { holder, names, .. } => {
                marker.object(*holder);
                for name in names {
                    heap.atoms.keep(*name);
                }
            }
            Self::Matches { pattern, text, .. } => {
                marker.object(*pattern);
                marker.text(*text);
            }
            Self::Helper(helper) => {
                marker.all(&[helper.source, helper.next, helper.call], heap);
                if let Some((one, two)) = helper.inner {
                    marker.all(&[one, two], heap);
                }
            }
        }
    }
}
