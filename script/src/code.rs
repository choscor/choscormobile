use crate::atoms::Atom;
use crate::heap::{ObjectRef, ShapeRef};
use alloc::boxed::Box;
use alloc::rc::Rc;
use alloc::string::String;
use core::cell::Cell;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Script,
    Module,
    Plain,
    Arrow,
    Method,
    Constructor,
    ChildConstructor,
    Fields,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    Nothing,
    Undefined,
    Null,
    True,
    False,
    Hole,
    Int(i32),
    Number(u32),
    Text(Atom),
    Big(Atom),
    Pop,
    Double,
    DoubleTwo,
    Swap,
    Sink(u32),
    Local(u32),
    LocalChecked(u32),
    SetLocal(u32),
    KeepLocal(u32),
    ClearLocal(u32),
    StepLocal(u32, bool),
    NewCell(u32),
    Wrap(u32),
    Renew(u32),
    Cell(u32),
    CellChecked(u32),
    SetCell(u32),
    SetCellChecked(u32),
    CheckLocal(u32),
    Captured(u32),
    CapturedType(u32),
    CapturedRaw(u32),
    SetCaptured(u32),
    InitCaptured(u32),
    Global(u32),
    GlobalType(u32),
    SetGlobal(u32),
    InitGlobal(u32),
    DeclareVar(Atom),
    DeclareFunction(Atom),
    DeclareLet(Atom),
    DeclareConstant(Atom),
    DeleteGlobal(Atom),
    RefuseConstant(Atom),
    Get(u32),
    GetKeep(u32),
    Set(u32),
    GetItem,
    GetItemKeep,
    SetItem,
    Delete,
    GetPrivate,
    GetPrivateKeep,
    SetPrivate,
    HasPrivate,
    DefinePrivate,
    PrivateMethod(u8),
    GetParent,
    GetParentKeep,
    SetParent,
    NewObject,
    NewArray(u32),
    Append,
    AppendGap,
    AppendAll,
    Define(u32),
    DefineItem,
    DefineMethod(u8),
    SetPrototype,
    CopyAll,
    CopyRest(u32),
    NameBy(u8),
    ToKey,
    Add,
    Subtract,
    Multiply,
    Divide,
    Rest,
    Power,
    BitAnd,
    BitOr,
    BitXor,
    ShiftLeft,
    ShiftRight,
    ShiftRightPlain,
    Minus,
    ToNumber,
    ToNumeric,
    Up,
    Down,
    Not,
    BitNot,
    TypeOf,
    Less,
    LessOrEqual,
    More,
    MoreOrEqual,
    Same,
    NotSame,
    Equal,
    NotEqual,
    In,
    InstanceOf,
    Jump(u32),
    JumpBack(u32),
    JumpIf(u32),
    JumpUnless(u32),
    JumpIfKeep(u32),
    JumpUnlessKeep(u32),
    JumpIfPresent(u32),
    JumpIfAbsent(u32),
    JumpIfNoMethod(u32),
    JumpIfDefined(u32),
    JumpIfHole(u32),
    Call(u32),
    CallAll,
    New(u32),
    NewAll,
    CallParent,
    InitFields,
    Closure(u32),
    Class(u32),
    SetFields,
    SetHome,
    SetHomeOf,
    NewPrivate(Atom),
    Return,
    ReturnFromChild,
    Throw,
    Rethrow,
    This,
    NewTarget,
    OwnFunction,
    Home,
    Arguments,
    RestArguments(u32),
    Iterate(u32),
    IterateAsync(u32),
    Next(u32),
    NextAsync(u32),
    NextOrNothing(u32),
    Unpack(u32),
    RestOf(u32),
    Close(u32),
    CloseQuietly(u32),
    CloseAsync(u32),
    CheckClosed,
    RefuseSecond,
    Keys(u32),
    NextKey(u32),
    Begin,
    Yield,
    Await,
    Delegate(u32),
    Template(u32),
    Pattern(u32),
    ModuleAbout,
    Import,
    NeedObject,
    WithObject,
    Holding(Atom),
    ToText,
    Concat(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Handler {
    pub start: u32,
    pub end: u32,
    pub target: u32,
    pub height: u32,
    pub is_final: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cache {
    #[default]
    Empty,
    Own {
        shape: ShapeRef,
        slot: u32,
        sweep: u32,
    },
    Length,
    Inherited {
        shape: ShapeRef,
        holder: ObjectRef,
        slot: u32,
        epoch: u32,
    },
    Added {
        shape: ShapeRef,
        next: ShapeRef,
        epoch: u32,
    },
}

#[derive(Debug)]
pub struct Site {
    pub name: Atom,
    pub cache: Cell<Cache>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Local(u32),
    Captured(u32),
}

#[derive(Debug)]
pub struct Template {
    pub cooked: Box<[Option<Atom>]>,
    pub raw: Box<[Atom]>,
    pub made: Cell<Option<ObjectRef>>,
}

#[derive(Debug, Default)]
#[expect(clippy::struct_excessive_bools)]
pub struct Traits {
    pub is_async: bool,
    pub is_generator: bool,
    pub is_strict: bool,
    pub uses_this: bool,
    pub keeps_arguments: bool,
    pub is_class: bool,
}

#[derive(Debug)]
pub struct Code {
    pub kind: Kind,
    pub traits: Traits,
    pub name: Option<Atom>,
    pub length: u32,
    pub parameters: u32,
    pub locals: u32,
    pub ops: Box<[Op]>,
    pub numbers: Box<[f64]>,
    pub sites: Box<[Site]>,
    pub handlers: Box<[Handler]>,
    pub inner: Box<[Rc<Code>]>,
    pub sources: Box<[Source]>,
    pub templates: Box<[Template]>,
    pub patterns: Box<[(Atom, Atom)]>,
    pub places: Box<[(u32, u32)]>,
    pub text: Rc<Text>,
    pub range: (u32, u32),
}

#[derive(Debug)]
pub struct Text {
    pub name: String,
    pub source: String,
}

impl Code {
    #[must_use]
    pub fn place(&self, step: usize) -> u32 {
        let after = self.places.partition_point(|(at, _)| *at as usize <= step);
        after
            .checked_sub(1)
            .map_or(self.range.0, |last| self.places[last].1)
    }

    #[must_use]
    pub fn source_text(&self) -> String {
        let (start, end) = (self.range.0 as usize, self.range.1 as usize);
        self.text.source.get(start..end).unwrap_or_default().into()
    }

    #[must_use]
    pub const fn is_constructor(&self) -> bool {
        match self.kind {
            Kind::Plain => !self.traits.is_async && !self.traits.is_generator,
            Kind::Constructor | Kind::ChildConstructor => true,
            _ => false,
        }
    }
}

impl Text {
    #[must_use]
    pub fn line(&self, place: u32) -> (usize, usize) {
        let place = self.source.floor_char_boundary(place as usize);
        let before = self.source.get(..place).unwrap_or_default();
        let line = before.bytes().filter(|byte| *byte == b'\n').count() + 1;
        let start = before.rfind('\n').map_or(0, |at| at + 1);
        (
            line,
            before.get(start..).unwrap_or_default().chars().count() + 1,
        )
    }
}
