mod classes;
mod expressions;
mod functions;
mod modules;
mod statements;

use crate::atoms::{Atom, Atoms};
use crate::compile;
use crate::draft::{Draft, Kind as FunctionKind};
use crate::lexer::{Kind, Lexer, Problem, Sign, Token, Word};
use crate::names;
use crate::tree::{Declared, DraftId, Id, Node, ScopeId, Tree};
use alloc::vec::Vec;
use core::mem::take;

pub use modules::{Exported, Imported, Record};

pub type Result<T> = core::result::Result<T, Problem>;

const DEEPEST: u32 = 300;

pub struct Parser<'a> {
    lexer: Lexer<'a>,
    atoms: &'a mut Atoms,
    token: Token,
    last_end: u32,
    tree: Tree,
    drafts: Vec<Option<Draft>>,
    context: Context,
    outer: Vec<Context>,
    scope: ScopeId,
    depth: u32,
    cover: Option<u32>,
    allows_in: bool,
    record: Record,
    hidden: u32,
    seen: Seen,
    closed: Vec<u32>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Label {
    Loop,
    Other,
}

#[derive(Clone, Copy, Default)]
struct Seen {
    pause: Option<u32>,
    awaited_name: Option<u32>,
}

#[expect(clippy::struct_excessive_bools)]
struct Context {
    kind: FunctionKind,
    is_async: bool,
    is_generator: bool,
    is_strict: bool,
    is_in_parameters: bool,
    is_simple: bool,
    refuses_await: bool,
    double: Option<u32>,
    seen: Seen,
    scope: ScopeId,
    labels: Vec<(Atom, Label)>,
    loops: u32,
    breaks: u32,
    start: u32,
    size: (usize, usize),
}

pub struct FunctionTree<'a> {
    pub kind: FunctionKind,
    pub is_async: bool,
    pub is_generator: bool,
    pub is_strict: bool,
    pub scope: ScopeId,
    pub name: Option<Atom>,
    pub own_name: Option<Atom>,
    pub parameters: &'a [Id],
    pub body: &'a [Id],
    pub source: (u32, u32),
    pub first: usize,
}

pub fn script(source: &str, atoms: &mut Atoms) -> Result<Draft> {
    let mut parser = Parser::new(source, atoms, FunctionKind::Script)?;
    parser.program()
}

pub fn module(source: &str, atoms: &mut Atoms) -> Result<(Draft, Record)> {
    let mut parser = Parser::new(source, atoms, FunctionKind::Module)?;
    let draft = parser.program()?;
    parser.check_exports()?;
    Ok((draft, take(&mut parser.record)))
}

impl<'a> Parser<'a> {
    fn new(source: &'a str, atoms: &'a mut Atoms, kind: FunctionKind) -> Result<Self> {
        let is_module = kind == FunctionKind::Module;
        let mut tree = Tree::default();
        let scope = tree.open(None);
        tree.scope_mut(scope).is_function = true;
        let mut parser = Self {
            lexer: Lexer::new(source, is_module),
            atoms,
            token: Token {
                kind: Kind::End,
                start: 0,
                end: 0,
                is_on_new_line: false,
                has_escape: false,
                is_old_octal: false,
            },
            last_end: 0,
            tree,
            drafts: Vec::new(),
            context: Context {
                kind,
                is_async: is_module,
                is_generator: false,
                is_strict: is_module,
                is_in_parameters: false,
                is_simple: true,
                refuses_await: false,
                double: None,
                seen: Seen::default(),
                scope,
                labels: Vec::new(),
                loops: 0,
                breaks: 0,
                start: 0,
                size: (0, 0),
            },
            outer: Vec::new(),
            scope,
            depth: 0,
            cover: None,
            allows_in: true,
            record: Record::default(),
            hidden: 0,
            seen: Seen::default(),
            closed: Vec::new(),
        };
        parser.advance()?;
        Ok(parser)
    }

    fn program(&mut self) -> Result<Draft> {
        let body = self.body(Kind::End)?;
        let function = FunctionTree {
            kind: self.context.kind,
            is_async: self.context.is_async,
            is_generator: false,
            is_strict: self.context.is_strict,
            scope: self.context.scope,
            name: None,
            own_name: None,
            parameters: &[],
            body: &body,
            source: (0, self.last_end),
            first: 0,
        };
        compile::draft(&mut self.tree, &mut self.drafts, &function)
    }

    fn advance(&mut self) -> Result<Token> {
        let old = self.token;
        self.last_end = old.end;
        self.token = self.lexer.next(self.atoms)?;
        Ok(old)
    }

    fn peek(&mut self) -> Result<Token> {
        let mut ahead = self.lexer;
        ahead.next(self.atoms)
    }

    const fn problem<T>(&self, reason: &'static str) -> Result<T> {
        self.problem_at(reason, self.token.start)
    }

    #[expect(clippy::unused_self)]
    const fn problem_at<T>(&self, reason: &'static str, place: u32) -> Result<T> {
        Err(Problem { reason, place })
    }

    const fn unexpected<T>(&self) -> Result<T> {
        self.problem(match self.token.kind {
            Kind::End => "Unexpected end of input",
            _ => "Unexpected token",
        })
    }

    fn is(&self, sign: Sign) -> bool {
        self.token.kind == Kind::Sign(sign)
    }

    fn is_word(&self, word: Word) -> bool {
        self.token.kind == Kind::Word(word) && !self.token.has_escape
    }

    fn is_name(&self, name: Atom) -> bool {
        self.token.kind == Kind::Name(name) && !self.token.has_escape
    }

    fn eat(&mut self, sign: Sign) -> Result<bool> {
        let is_there = self.is(sign);
        if is_there {
            self.advance()?;
        }
        Ok(is_there)
    }

    fn eat_word(&mut self, word: Word) -> Result<bool> {
        let is_there = self.is_word(word);
        if is_there {
            self.advance()?;
        }
        Ok(is_there)
    }

    fn eat_name(&mut self, name: Atom) -> Result<bool> {
        let is_there = self.is_name(name);
        if is_there {
            self.advance()?;
        }
        Ok(is_there)
    }

    fn expect(&mut self, sign: Sign) -> Result<()> {
        if self.eat(sign)? {
            Ok(())
        } else {
            self.unexpected()
        }
    }

    fn end_statement(&mut self) -> Result<()> {
        let may_end = self.token.is_on_new_line
            || matches!(self.token.kind, Kind::End | Kind::Sign(Sign::CloseBrace));
        if self.eat(Sign::Semicolon)? || may_end {
            Ok(())
        } else {
            self.unexpected()
        }
    }

    fn deeper<T>(&mut self, work: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        if self.depth >= DEEPEST {
            return self.problem("The program is nested too deeply");
        }
        self.depth += 1;
        let result = work(self);
        self.depth -= 1;
        result
    }

    fn node(&mut self, node: Node, place: u32) -> Id {
        self.tree.add(node, place)
    }

    fn is_reserved(&self, name: Atom) -> bool {
        let is_strict_word = matches!(
            name,
            names::LET
                | names::STATIC
                | names::IMPLEMENTS
                | names::INTERFACE
                | names::PACKAGE
                | names::PRIVATE
                | names::PROTECTED
                | names::PUBLIC
        );
        match name {
            names::YIELD => self.context.is_generator || self.context.is_strict,
            names::AWAIT => {
                self.context.is_async || self.context.refuses_await || self.is_in_module()
            }
            _ => is_strict_word && self.context.is_strict,
        }
    }

    fn is_in_module(&self) -> bool {
        let first = self.outer.first().unwrap_or(&self.context);
        first.kind == FunctionKind::Module
    }

    fn binding_name(&mut self) -> Result<Atom> {
        match self.token.kind {
            Kind::Name(name) if !self.is_reserved(name) => {
                if self.context.is_strict && matches!(name, names::EVAL | names::ARGUMENTS) {
                    return self.problem("Unexpected eval or arguments in strict mode");
                }
                if name == names::AWAIT {
                    self.seen.awaited_name = Some(self.token.start);
                }
                self.advance()?;
                Ok(name)
            }
            _ => self.unexpected(),
        }
    }

    fn property_name(&mut self) -> Result<Atom> {
        match self.advance()?.kind {
            Kind::Name(name) => Ok(name),
            Kind::Word(word) => {
                let text = str::from_utf8(word.text()).unwrap_or_default();
                Ok(self.atoms.intern(text))
            }
            _ => self.unexpected(),
        }
    }

    fn hidden_name(&mut self) -> Atom {
        self.hidden += 1;
        self.atoms.intern(&alloc::format!(" {}", self.hidden))
    }

    fn in_scope<T>(&mut self, work: impl FnOnce(&mut Self) -> Result<T>) -> Result<(ScopeId, T)> {
        let outer = self.scope;
        let scope = self.tree.open(Some(outer));
        self.scope = scope;
        let result = work(self);
        self.scope = outer;
        Ok((scope, result?))
    }

    fn declare(&mut self, name: Atom, declared: Declared, place: u32) -> Result<()> {
        let taken = "Identifier has already been declared";
        match declared {
            Declared::Var => {
                let function = self.context.scope;
                let mut scope = self.scope;
                while scope != function {
                    let here = self.tree.scope_mut(scope);
                    here.passed.insert(name);
                    if let Some(found) = here.find(name)
                        && here.bindings[found].declared != Declared::Caught
                    {
                        return self.problem_at(taken, place);
                    }
                    let Some(parent) = here.parent else { break };
                    scope = parent;
                }
                let here = self.tree.scope_mut(function);
                match here.find(name) {
                    Some(found) => {
                        let old = here.bindings[found].declared;
                        let is_taken = match old {
                            Declared::Let | Declared::Constant | Declared::Class => true,
                            Declared::Function => self.context.kind == FunctionKind::Module,
                            _ => false,
                        };
                        if is_taken {
                            return self.problem_at(taken, place);
                        }
                    }
                    None => {
                        here.add(name, declared);
                    }
                }
            }
            Declared::Parameter => {
                let here = self.tree.scope_mut(self.scope);
                if here.find(name).is_none() {
                    here.add(name, declared);
                } else {
                    self.context.double.get_or_insert(place);
                }
            }
            _ => {
                let is_function = declared == Declared::Function;
                let is_top = self.scope == self.context.scope;
                let is_loose = is_function
                    && if is_top {
                        self.context.kind != FunctionKind::Module
                    } else {
                        !self.context.is_strict
                    };
                if name == names::LET && !is_function {
                    return self.problem_at("let is disallowed as a name", place);
                }
                let here = self.tree.scope_mut(self.scope);
                if here.passed.contains(&name) {
                    return self.problem_at(taken, place);
                }
                if let Some(found) = here.find(name) {
                    let old = &mut here.bindings[found].declared;
                    let is_open = matches!(
                        old,
                        Declared::Var | Declared::Parameter | Declared::Function
                    );
                    if !(is_loose && is_open) {
                        return self.problem_at(taken, place);
                    }
                    *old = Declared::Function;
                } else {
                    here.add(name, declared);
                }
            }
        }
        Ok(())
    }

    fn keep(&mut self, draft: Draft) -> DraftId {
        self.drafts.push(Some(draft));
        let id = DraftId(u32::try_from(self.drafts.len() - 1).unwrap_or(0));
        self.tree.scope_mut(self.scope).drafts.push(id);
        id
    }
}
