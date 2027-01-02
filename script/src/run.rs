mod calls;
mod classes;
mod convert;
mod errors;
mod generators;
mod iterate;
mod less;
mod modules;
mod operators;
mod promises;
mod properties;
mod steps;

use crate::atoms::Atom;
use crate::code::{Code, Kind as CodeKind, Text};
use crate::heap::{CellRef, Heap, Host, Marker, ObjectRef, TextRef, Value};
use crate::letters::Letters;
use crate::object::{Kind, Reaction, State, Way};
use alloc::boxed::Box;
use alloc::collections::{BTreeMap, VecDeque};
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::any::Any;

pub use errors::Mistake;
pub use modules::Module;
pub use operators::{Hint, power};
pub use promises::Capability;
pub use properties::{Found, Own};

pub type Done<T> = Result<T, Thrown>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Thrown {
    Value(Value),
    Return(Value),
    Stop(Stop),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    TooSlow,
    TooBig,
}

pub struct Native {
    pub name: &'static str,
    pub length: u32,
    pub call: fn(&mut Engine, &Call) -> Done<Value>,
    pub makes: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Call {
    pub this: Value,
    pub new_target: Option<ObjectRef>,
    pub function: ObjectRef,
    pub start: usize,
    pub count: usize,
}

pub struct Frame {
    pub code: Rc<Code>,
    pub captures: Rc<[CellRef]>,
    pub function: ObjectRef,
    pub this: Value,
    pub new_target: Option<ObjectRef>,
    pub arguments: Option<ObjectRef>,
    pub at: usize,
    pub base: usize,
    pub below: usize,
}

macro_rules! realm {
    ($($name:ident,)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Known { $($name,)* }

        const KNOWN: usize = [$(Known::$name,)*].len();
    };
}

realm! {
    Object,
    Function,
    Array,
    Text,
    Number,
    Bool,
    Symbol,
    Big,
    Error,
    TypeError,
    RangeError,
    SyntaxError,
    ReferenceError,
    EvalError,
    AddressError,
    AggregateError,
    Iterator,
    IteratorClass,
    AsyncIterator,
    ArrayIterator,
    TextIterator,
    MapIterator,
    SetIterator,
    PatternIterator,
    HelperIterator,
    WrappedIterator,
    NamesIterator,
    AsyncFromSync,
    Generator,
    AsyncGenerator,
    GeneratorFunction,
    AsyncGeneratorFunction,
    AsyncFunction,
    Promise,
    PromiseClass,
    Pattern,
    PatternClass,
    Date,
    Map,
    Set,
    WeakMap,
    WeakSet,
    WeakRef,
    Cleaner,
    Buffer,
    View,
    TypedArray,
    TypedArrayClass,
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
    ArrayClass,
    ArrayValues,
    ArrayNext,
    PatternExec,
    PromiseThen,
    PromiseResolve,
    ThrowTypeError,
    SpokenNumbers,
    SpokenDays,
    SpokenPlurals,
    SpokenOrder,
    SpokenDistance,
    SpokenList,
    SpokenCutter,
    SpokenNames,
    SpokenTag,
}

pub enum Job {
    React {
        reaction: Reaction,
        state: State,
        value: Value,
    },
    Follow {
        promise: ObjectRef,
        thenable: Value,
        then: Value,
    },
}

pub struct Engine {
    pub heap: Heap,
    pub stack: Vec<Value>,
    frames: Vec<Frame>,
    known: Vec<ObjectRef>,
    pub global: ObjectRef,
    lexical: BTreeMap<Atom, (CellRef, bool)>,
    pub jobs: VecDeque<Job>,
    templates: Vec<ObjectRef>,
    symbols: BTreeMap<Letters, Atom>,
    modules: Vec<Module>,
    pub roots: Vec<Value>,
    pub unhandled: Vec<ObjectRef>,
    steps: u64,
    depth: u32,
    way: Way,
    pub joining: Vec<ObjectRef>,
    pub programs: BTreeMap<(Atom, Atom), Rc<crate::pattern::Program>>,
    pub offset: fn(&Self, f64) -> f64,
    pub zone: f64,
    pub language: String,
    pub(crate) bound: Atom,
    evaluations: Vec<modules::Evaluation>,
    pub clock: fn(&Self) -> f64,
    pub seed: u64,
    pub host: Option<Box<dyn Host>>,
    pub load_module: Option<LoadModule>,
    pub wait_module: Option<WaitModule>,
    pub naming: Option<Naming>,
    pub has_errands: bool,
    pub run_errands: Option<fn(&mut Self) -> Done<()>>,
}

#[derive(Clone, Copy)]
pub struct Naming {
    pub get: fn(&mut Engine, ObjectRef, Atom) -> Option<Value>,
    pub set: fn(&mut Engine, ObjectRef, Atom, Value) -> Done<bool>,
    pub delete: fn(&mut Engine, ObjectRef, Atom) -> bool,
    pub names: fn(&mut Engine, ObjectRef) -> Vec<Atom>,
}

pub type LoadModule = fn(&mut Engine, &str, &str) -> Option<(String, String)>;

pub type WaitModule = fn(&mut Engine, &str, &str, ObjectRef) -> bool;

pub(crate) enum Outcome {
    Finished(Value),
    Yielded(Value),
    Waiting(Value),
}

const DEEPEST: u32 = 120;
const JOB_STEPS: u64 = 100;
const MOST_FRAMES: usize = 8000;
const MOST_VALUES: usize = 400_000;

impl Frame {
    pub fn trace(&self, marker: &mut Marker, heap: &Heap) {
        for cell in &*self.captures {
            marker.cell(*cell, heap);
        }
        marker.object(self.function);
        marker.value(self.this, heap);
        for object in self.new_target.iter().chain(&self.arguments) {
            marker.object(*object);
        }
    }
}

impl Engine {
    #[must_use]
    pub fn new(most_bytes: usize) -> Self {
        let mut heap = Heap::new(most_bytes);
        let global = heap.plain(None, Kind::Plain);
        let mut engine = Self {
            heap,
            stack: Vec::new(),
            frames: Vec::new(),
            known: alloc::vec![global; KNOWN],
            global,
            lexical: BTreeMap::new(),
            jobs: VecDeque::new(),
            templates: Vec::new(),
            symbols: BTreeMap::new(),
            modules: Vec::new(),
            roots: Vec::new(),
            unhandled: Vec::new(),
            steps: u64::MAX,
            depth: 0,
            way: Way::Next,
            joining: Vec::new(),
            programs: BTreeMap::new(),
            offset: |engine, _| engine.zone,
            zone: 0.0,
            language: "en-US".into(),
            bound: crate::names::CONSTRUCTOR,
            evaluations: Vec::new(),
            clock: |_| 0.0,
            seed: 0x9E37_79B9_7F4A_7C15,
            host: None,
            load_module: None,
            wait_module: None,
            naming: None,
            has_errands: false,
            run_errands: None,
        };
        crate::library::prepare(&mut engine);
        engine.heap.atoms.fix();
        engine.heap.kept.clear();
        engine
    }

    pub fn host_mut<T: Host>(&mut self) -> Option<&mut T> {
        let host: &mut dyn Any = self.host.as_deref_mut()?;
        host.downcast_mut()
    }

    #[must_use]
    pub fn known(&self, known: Known) -> ObjectRef {
        self.known[known as usize]
    }

    pub fn set_known(&mut self, known: Known, object: ObjectRef) {
        self.known[known as usize] = object;
    }

    pub const fn allow(&mut self, steps: u64) {
        self.steps = steps;
    }

    pub const fn spend(&mut self, steps: u64) {
        if self.steps > 0 {
            let left = self.steps.saturating_sub(steps);
            self.steps = if left == 0 { 1 } else { left };
        }
    }

    #[must_use]
    pub const fn steps_left(&self) -> u64 {
        self.steps
    }

    pub(crate) const fn steps_mut(&mut self) -> &mut u64 {
        &mut self.steps
    }

    pub fn script(&mut self, name: &str, source: &str) -> Done<Value> {
        self.heap.atoms.is_pinning = true;
        let parsed = crate::parser::script(source, &mut self.heap.atoms);
        self.heap.atoms.is_pinning = false;
        let code = parsed.and_then(|draft| self.finish(draft, name, source));
        match code {
            Ok(code) => self.run_code(&code),
            Err(problem) => Err(self.syntax_error(problem, name, source)),
        }
    }

    fn finish(
        &self,
        draft: crate::draft::Draft,
        name: &str,
        source: &str,
    ) -> Result<Rc<Code>, crate::lexer::Problem> {
        let text = Rc::new(Text {
            name: name.into(),
            source: source.into(),
        });
        let atoms = &self.heap.atoms;
        let is_private = |name| atoms.letters(name).at(0) == Some(u16::from(b'#'));
        draft
            .finish(&text, &is_private)
            .map(|finished| finished.code)
    }

    fn run_code(&mut self, code: &Rc<Code>) -> Done<Value> {
        self.check_globals(code)?;
        let function = self.closure_of(code, Rc::new([]), None);
        self.call(Value::Object(function), Value::Object(self.global), &[])
    }

    fn check_globals(&mut self, code: &Rc<Code>) -> Done<()> {
        for op in &code.ops {
            let (name, is_lexical) = match op {
                crate::code::Op::DeclareLet(name) | crate::code::Op::DeclareConstant(name) => {
                    (*name, true)
                }
                crate::code::Op::DeclareVar(name) => (*name, false),
                _ => break,
            };
            let is_taken = self.lexical.contains_key(&name)
                || is_lexical
                    && self
                        .own(self.global, name)?
                        .is_some_and(|own| !own.flags.has(crate::shape::Flags::OPEN));
            if is_taken {
                let name = self.heap.atoms.letters(name).text();
                let message = alloc::format!("Identifier '{name}' has already been declared");
                return Err(self.mistake(Mistake::Syntax, &message));
            }
        }
        Ok(())
    }

    pub fn new_function(
        &mut self,
        start: &str,
        name: &str,
        parameters: &str,
        body: &str,
    ) -> Done<Value> {
        let source = alloc::format!("({start} anonymous({parameters}\n) {{\n{body}\n}})");
        self.heap.atoms.is_pinning = true;
        let parsed = crate::parser::script(&source, &mut self.heap.atoms);
        self.heap.atoms.is_pinning = false;
        let code = match parsed.and_then(|draft| self.finish(draft, name, &source)) {
            Ok(code) => code,
            Err(problem) => return Err(self.syntax_error(problem, name, &source)),
        };
        let is_whole = match &*code.inner {
            [only] => only.range.0 == 1 && only.range.1 as usize + 1 == source.len(),
            _ => false,
        };
        if !is_whole {
            return Err(self.mistake(Mistake::Syntax, "Unexpected token '}'"));
        }
        self.run_code(&code)
    }

    pub fn run_jobs(&mut self) -> Done<()> {
        while let Some(job) = self.jobs.pop_front() {
            self.spend(JOB_STEPS);
            let kept = self.heap.kept.len();
            self.run_job(job)?;
            self.heap.kept.truncate(kept);
        }
        Ok(())
    }

    fn safe_point(&mut self, kept: usize) -> Done<()> {
        self.heap.kept.truncate(kept);
        if self.heap.wants_sweep() {
            self.sweep();
            if self.heap.is_full() {
                return Err(Thrown::Stop(Stop::TooBig));
            }
        }
        Ok(())
    }

    pub fn sweep(&mut self) {
        self.programs.clear();
        let Self {
            heap,
            stack,
            frames,
            known,
            global,
            lexical,
            jobs,
            templates,
            modules,
            roots,
            unhandled,
            symbols,
            evaluations,
            host,
            ..
        } = self;
        heap.sweep(host.as_deref_mut(), |marker, heap| {
            marker.all(stack, heap);
            marker.all(roots, heap);
            for frame in frames {
                frame.trace(marker, heap);
            }
            let objects = known.iter().chain(templates.iter()).chain(unhandled.iter());
            for object in objects.chain([&*global]) {
                marker.object(*object);
            }
            for (name, (cell, _)) in lexical {
                heap.atoms.keep(*name);
                marker.cell(*cell, heap);
            }
            for name in symbols.values() {
                heap.atoms.keep(*name);
            }
            for module in modules {
                module.trace(marker, heap);
            }
            for evaluation in evaluations {
                marker.object(evaluation.promise);
            }
            for job in jobs {
                match job {
                    Job::React {
                        reaction, value, ..
                    } => {
                        reaction.trace(marker, heap);
                        marker.value(*value, heap);
                    }
                    Job::Follow {
                        promise,
                        thenable,
                        then,
                    } => {
                        marker.object(*promise);
                        marker.all(&[*thenable, *then], heap);
                    }
                }
            }
        });
    }

    #[must_use]
    pub fn argument(&self, call: &Call, place: usize) -> Value {
        if place < call.count {
            self.stack[call.start + place]
        } else {
            Value::Undefined
        }
    }

    #[must_use]
    pub fn arguments(&self, call: &Call, from: usize) -> Vec<Value> {
        let end = call.start + call.count;
        self.stack[(call.start + from).min(end)..end].to_vec()
    }

    pub fn symbol_for(&mut self, name: &Letters) -> Atom {
        if let Some(symbol) = self.symbols.get(name) {
            return *symbol;
        }
        let symbol = self.heap.atoms.symbol(name.clone(), false);
        self.symbols.insert(name.clone(), symbol);
        symbol
    }

    #[must_use]
    pub fn shared_name(&self, symbol: Atom) -> Option<Letters> {
        let mut pairs = self.symbols.iter();
        pairs
            .find(|(_, known)| **known == symbol)
            .map(|(name, _)| name.clone())
    }

    pub fn text_ref(&mut self, value: Value) -> Done<TextRef> {
        match value {
            Value::Text(text) => Ok(text),
            _ => self.to_text(value),
        }
    }

    #[must_use]
    pub fn caller_name(&self) -> String {
        self.frames
            .last()
            .map_or_else(|| "anonymous".into(), |frame| frame.code.text.name.clone())
    }

    pub fn current_kind(&self) -> Option<CodeKind> {
        self.frames.last().map(|frame| frame.code.kind)
    }
}
