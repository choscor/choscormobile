use crate::atoms::Atom;
use crate::lexer::Sign;
use alloc::boxed::Box;
use alloc::vec::Vec;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Id(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScopeId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DraftId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Plain,
    Getter,
    Setter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Declared {
    Var,
    Parameter,
    Function,
    Let,
    Constant,
    Class,
    Caught,
    OwnName,
    Hidden,
    Import,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Each {
    Keys,
    Values,
    AsyncValues,
}

#[derive(Clone, Copy, Debug)]
pub enum Property {
    Value {
        key: Id,
        value: Id,
    },
    Short {
        name: Atom,
        other: Option<Id>,
        place: Id,
    },
    Method {
        key: Id,
        function: DraftId,
        access: Access,
    },
    Prototype(Id),
    Spread(Id),
}

#[derive(Clone, Copy, Debug)]
pub enum Member {
    Method {
        key: Id,
        function: DraftId,
        access: Access,
        is_static: bool,
    },
    Private {
        holder: Atom,
        function: DraftId,
        name: Atom,
        access: Access,
    },
    Key {
        holder: Atom,
        key: Id,
    },
}

#[derive(Debug)]
pub struct Class {
    pub name: Option<Atom>,
    pub scope: ScopeId,
    pub parent: Option<Id>,
    pub constructor: Option<DraftId>,
    pub members: Vec<Member>,
    pub fields: Option<DraftId>,
    pub statics: Option<DraftId>,
    pub private_names: Vec<Atom>,
    pub source: (u32, u32),
}

#[derive(Debug)]
pub struct Loop {
    pub scope: ScopeId,
    pub start: Option<Id>,
    pub test: Option<Id>,
    pub next: Option<Id>,
    pub body: Id,
}

#[derive(Debug)]
pub struct Walk {
    pub scope: ScopeId,
    pub each: Each,
    pub declared: Option<Declared>,
    pub target: Id,
    pub source: Id,
    pub body: Id,
}

#[derive(Debug)]
pub struct Try {
    pub body: Id,
    pub scope: ScopeId,
    pub caught: Option<Id>,
    pub handler: Option<Id>,
    pub at_end: Option<Id>,
}

#[derive(Debug)]
pub struct Switch {
    pub scope: ScopeId,
    pub value: Id,
    pub cases: Vec<(Option<Id>, Box<[Id]>)>,
}

#[derive(Debug)]
pub struct Template {
    pub tag: Option<Id>,
    pub cooked: Box<[Option<Atom>]>,
    pub raw: Box<[Atom]>,
    pub parts: Box<[Id]>,
}

#[derive(Debug)]
pub enum Node {
    Null,
    Bool(bool),
    Number(f64),
    Big(Atom),
    Text(Atom),
    Pattern(Atom, Atom),
    Template(Box<Template>),
    Name(Atom),
    This,
    NewTarget,
    ModuleAbout,
    Gap,
    Spread(Id),
    Array(Box<[Id]>),
    Object(Box<[Property]>),
    Function(DraftId),
    Class(Box<Class>),
    Unary(Unary, Id),
    Change {
        target: Id,
        is_up: bool,
        is_first: bool,
    },
    Binary(Sign, Id, Id),
    InstanceOf(Id, Id),
    In(Id, Id),
    PrivateIn(Atom, Id),
    Either(Sign, Id, Id),
    Assign(Id, Id),
    AssignBy(Sign, Id, Id),
    Choice(Id, Id, Id),
    Sequence(Box<[Id]>),
    Member(Id, Atom),
    Item(Id, Id),
    Private(Id, Atom),
    SuperMember(Atom),
    SuperItem(Id),
    Call(Id, Box<[Id]>),
    New(Id, Box<[Id]>),
    SuperCall(Box<[Id]>),
    Import(Id),
    Chain(Id),
    Maybe(Id),
    Parens(Id),
    Yield(Option<Id>),
    YieldAll(Id),
    Await(Id),
    Empty,
    Expression(Id),
    Block(ScopeId, Box<[Id]>),
    With(Id, ScopeId, Id),
    Declare(Declared, Box<[(Id, Option<Id>)]>),
    DeclareFunction {
        name: Atom,
        function: DraftId,
        also_outside: bool,
    },
    DeclareClass(Atom, Id),
    Default(Id),
    Field(Id, Option<Id>),
    PrivateMethod {
        name: Atom,
        holder: Atom,
        access: Access,
    },
    If(Id, Id, Option<Id>),
    While(Id, Id),
    DoWhile(Id, Id),
    For(Box<Loop>),
    ForEach(Box<Walk>),
    Return(Option<Id>),
    Break(Option<Atom>),
    Continue(Option<Atom>),
    Throw(Id),
    Try(Box<Try>),
    Switch(Box<Switch>),
    Label(Atom, Id),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unary {
    Minus,
    Plus,
    Not,
    BitNot,
    TypeOf,
    Void,
    Delete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    Unplaced,
    Local(u32),
    Cell(u32),
}

#[derive(Clone, Copy, Debug)]
pub struct Binding {
    pub name: Atom,
    pub declared: Declared,
    pub is_captured: bool,
    pub is_ready: bool,
    pub is_checked: bool,
    pub spot: Spot,
}

#[derive(Debug, Default)]
pub struct Scope {
    pub parent: Option<ScopeId>,
    pub is_function: bool,
    pub is_arrow: bool,
    pub is_switch: bool,
    pub with: Option<Atom>,
    pub bindings: Vec<Binding>,
    pub drafts: Vec<DraftId>,
    pub functions: Vec<Id>,
    pub passed: alloc::collections::BTreeSet<Atom>,
    pub fixed: alloc::collections::BTreeSet<Atom>,
    lookup: alloc::collections::BTreeMap<Atom, u32>,
}

const MOST_WALKED: usize = 12;

impl Scope {
    #[must_use]
    pub fn find(&self, name: Atom) -> Option<usize> {
        if self.bindings.len() > MOST_WALKED {
            return self.lookup.get(&name).map(|place| *place as usize);
        }
        self.bindings.iter().position(|known| known.name == name)
    }

    pub fn add(&mut self, name: Atom, declared: Declared) -> usize {
        self.bindings.push(Binding {
            name,
            declared,
            is_captured: false,
            is_ready: false,
            is_checked: false,
            spot: Spot::Unplaced,
        });
        let count = self.bindings.len();
        if count > MOST_WALKED {
            let known = if count == MOST_WALKED + 1 {
                0
            } else {
                count - 1
            };
            for (place, binding) in (0..).zip(&self.bindings).skip(known) {
                self.lookup.entry(binding.name).or_insert(place);
            }
        }
        count - 1
    }
}

#[derive(Default)]
pub struct Tree {
    nodes: Vec<Node>,
    places: Vec<u32>,
    pub scopes: Vec<Scope>,
    pub has_with: bool,
}

impl Tree {
    pub fn add(&mut self, node: Node, place: u32) -> Id {
        self.nodes.push(node);
        self.places.push(place);
        Id(u32::try_from(self.nodes.len() - 1).unwrap_or(0))
    }

    #[must_use]
    pub fn node(&self, id: Id) -> &Node {
        &self.nodes[id.0 as usize]
    }

    #[must_use]
    pub fn uses(&self, name: Atom, from: usize) -> bool {
        let is_name = |node: &Node| matches!(node, Node::Name(known) if *known == name);
        self.nodes[from..].iter().any(is_name)
    }

    pub fn take(&mut self, id: Id) -> Node {
        core::mem::replace(&mut self.nodes[id.0 as usize], Node::Empty)
    }

    #[must_use]
    pub fn place(&self, id: Id) -> u32 {
        self.places[id.0 as usize]
    }

    #[must_use]
    pub const fn size(&self) -> (usize, usize) {
        (self.nodes.len(), self.scopes.len())
    }

    pub fn shrink(&mut self, (nodes, scopes): (usize, usize)) {
        self.nodes.truncate(nodes);
        self.places.truncate(nodes);
        self.scopes.truncate(scopes);
    }

    #[must_use]
    pub fn scope(&self, id: ScopeId) -> &Scope {
        &self.scopes[id.0 as usize]
    }

    pub fn scope_mut(&mut self, id: ScopeId) -> &mut Scope {
        &mut self.scopes[id.0 as usize]
    }

    pub fn open(&mut self, parent: Option<ScopeId>) -> ScopeId {
        self.scopes.push(Scope {
            parent,
            ..Scope::default()
        });
        ScopeId(u32::try_from(self.scopes.len() - 1).unwrap_or(0))
    }
}
