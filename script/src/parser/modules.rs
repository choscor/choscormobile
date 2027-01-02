use super::{Parser, Result};
use crate::atoms::Atom;
use crate::draft::Kind as FunctionKind;
use crate::lexer::{Kind, Problem, Sign, Word};
use crate::names;
use crate::tree::{Declared, Id, Node};
use alloc::vec::Vec;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Imported {
    Everything,
    Name(Atom),
}

#[derive(Clone, Copy, Debug)]
pub enum Exported {
    Own {
        name: Atom,
        local: Atom,
    },
    Other {
        name: Atom,
        from: u32,
        what: Imported,
    },
    All {
        from: u32,
    },
}

#[derive(Debug, Default)]
pub struct Record {
    pub requests: Vec<Atom>,
    pub imports: Vec<(Atom, u32, Imported)>,
    pub exports: Vec<Exported>,
}

impl Parser<'_> {
    fn request(&mut self) -> Result<u32> {
        let Kind::Text(name) = self.token.kind else {
            return self.unexpected();
        };
        self.advance()?;
        if self.eat_word(Word::With)? {
            self.expect(Sign::OpenBrace)?;
            while !self.eat(Sign::CloseBrace)? {
                self.advance()?;
            }
        }
        let found = self.record.requests.iter().position(|known| *known == name);
        let place = found.unwrap_or_else(|| {
            self.record.requests.push(name);
            self.record.requests.len() - 1
        });
        Ok(u32::try_from(place).unwrap_or(0))
    }

    fn outside_name(&mut self) -> Result<Atom> {
        if let Kind::Text(name) = self.token.kind {
            self.advance()?;
            return Ok(name);
        }
        self.property_name()
    }

    fn check_place(&self) -> Result<()> {
        if self.context.kind != FunctionKind::Module || self.scope != self.context.scope {
            return self.problem("Cannot use import or export here");
        }
        Ok(())
    }

    fn import(&mut self, all: &mut Vec<(Atom, Imported)>, what: Imported) -> Result<()> {
        let place = self.token.start;
        let name = self.binding_name()?;
        self.declare(name, Declared::Import, place)?;
        all.push((name, what));
        Ok(())
    }

    pub(super) fn import_statement(&mut self) -> Result<Id> {
        self.check_place()?;
        let place = self.token.start;
        self.advance()?;
        let mut all = Vec::new();
        if !matches!(self.token.kind, Kind::Text(_)) {
            let has_default = matches!(self.token.kind, Kind::Name(_));
            if has_default {
                self.import(&mut all, Imported::Name(names::DEFAULT))?;
            }
            if !has_default || self.eat(Sign::Comma)? {
                if self.eat(Sign::Times)? {
                    if !self.eat_name(names::AS)? {
                        return self.unexpected();
                    }
                    self.import(&mut all, Imported::Everything)?;
                } else {
                    self.import_list(&mut all)?;
                }
            }
            if !self.eat_name(names::FROM)? {
                return self.unexpected();
            }
        }
        let from = self.request()?;
        for (name, what) in all {
            self.record.imports.push((name, from, what));
        }
        self.end_statement()?;
        Ok(self.node(Node::Empty, place))
    }

    fn import_list(&mut self, all: &mut Vec<(Atom, Imported)>) -> Result<()> {
        self.expect(Sign::OpenBrace)?;
        while !self.eat(Sign::CloseBrace)? {
            let next = self.peek()?;
            if next.kind == Kind::Name(names::AS) && !next.has_escape {
                let name = self.outside_name()?;
                self.advance()?;
                self.import(all, Imported::Name(name))?;
            } else {
                let Kind::Name(name) = self.token.kind else {
                    return self.unexpected();
                };
                self.import(all, Imported::Name(name))?;
            }
            if !self.is(Sign::CloseBrace) {
                self.expect(Sign::Comma)?;
            }
        }
        Ok(())
    }

    fn export(&mut self, exported: Exported) -> Result<()> {
        let name_of = |exported: &Exported| match exported {
            Exported::Own { name, .. } | Exported::Other { name, .. } => Some(*name),
            Exported::All { .. } => None,
        };
        let name = name_of(&exported);
        if name.is_some()
            && self
                .record
                .exports
                .iter()
                .any(|known| name_of(known) == name)
        {
            return self.problem("Duplicate export");
        }
        self.record.exports.push(exported);
        Ok(())
    }

    pub(super) fn export_statement(&mut self) -> Result<Id> {
        self.check_place()?;
        let place = self.token.start;
        self.advance()?;
        if self.eat_word(Word::Default)? {
            return self.export_default();
        }
        if self.eat(Sign::Times)? {
            let name = if self.eat_name(names::AS)? {
                Some(self.outside_name()?)
            } else {
                None
            };
            if !self.eat_name(names::FROM)? {
                return self.unexpected();
            }
            let from = self.request()?;
            self.export(match name {
                Some(name) => Exported::Other {
                    name,
                    from,
                    what: Imported::Everything,
                },
                None => Exported::All { from },
            })?;
            self.end_statement()?;
            return Ok(self.node(Node::Empty, place));
        }
        if self.is(Sign::OpenBrace) {
            self.export_list()?;
            return Ok(self.node(Node::Empty, place));
        }
        let scope = self.scope;
        let before = self.tree.scope(scope).bindings.len();
        let statement = self.item_statement()?;
        let names: Vec<Atom> = match self.tree.node(statement) {
            Node::DeclareFunction { name, .. } | Node::DeclareClass(name, _) => Vec::from([*name]),
            Node::Declare(..) => {
                let bindings = self.tree.scope(scope).bindings[before..].iter();
                bindings.map(|binding| binding.name).collect()
            }
            _ => return self.problem_at("Unexpected token after export", place),
        };
        for name in names {
            self.export(Exported::Own { name, local: name })?;
        }
        Ok(statement)
    }

    fn export_default(&mut self) -> Result<Id> {
        let place = self.token.start;
        let is_function = self.is_word(Word::Function)
            || self.is_name(names::ASYNC) && {
                let next = self.peek()?;
                next.kind == Kind::Word(Word::Function) && !next.is_on_new_line
            };
        let statement = if is_function {
            self.function_statement(true)?
        } else if self.is_word(Word::Class) {
            self.class_statement(true)?
        } else {
            self.declare(names::MODULE_DEFAULT, Declared::Let, place)?;
            let value = self.value()?;
            self.end_statement()?;
            self.node(Node::Default(value), place)
        };
        let local = match self.tree.node(statement) {
            Node::DeclareFunction { name, .. } | Node::DeclareClass(name, _) => *name,
            _ => names::MODULE_DEFAULT,
        };
        self.export(Exported::Own {
            name: names::DEFAULT,
            local,
        })?;
        Ok(statement)
    }

    fn export_list(&mut self) -> Result<()> {
        self.expect(Sign::OpenBrace)?;
        let mut all = Vec::new();
        while !self.eat(Sign::CloseBrace)? {
            let is_text = matches!(self.token.kind, Kind::Text(_) | Kind::Word(_));
            let local = self.outside_name()?;
            let name = if self.eat_name(names::AS)? {
                self.outside_name()?
            } else {
                local
            };
            all.push((name, local, is_text));
            if !self.is(Sign::CloseBrace) {
                self.expect(Sign::Comma)?;
            }
        }
        if self.eat_name(names::FROM)? {
            let from = self.request()?;
            for (name, local, _) in all {
                let what = Imported::Name(local);
                self.export(Exported::Other { name, from, what })?;
            }
        } else {
            for (name, local, is_text) in all {
                if is_text {
                    return self.unexpected();
                }
                self.export(Exported::Own { name, local })?;
            }
        }
        self.end_statement()
    }

    pub(super) fn check_exports(&mut self) -> Result<()> {
        let scope = self.tree.scope(self.context.scope);
        for exported in &mut self.record.exports {
            let Exported::Own { name, local } = *exported else {
                continue;
            };
            if scope.find(local).is_none() {
                return Err(Problem {
                    reason: "An exported name is not declared",
                    place: 0,
                });
            }
            let import = self.record.imports.iter().find(|(own, ..)| *own == local);
            if let Some((_, from, what @ Imported::Name(_))) = import {
                *exported = Exported::Other {
                    name,
                    from: *from,
                    what: *what,
                };
            }
        }
        Ok(())
    }
}
