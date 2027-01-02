use super::values::{IS_LISTED, flags_of};
use super::{Compiler, Result, count};
use crate::atoms::Atom;
use crate::code::{Kind, Op, Traits};
use crate::draft::Draft;
use crate::names;
use crate::tree::{Class, Id, Member, Node};
use alloc::vec::Vec;

fn plain_constructor(has_parent: bool, range: (u32, u32)) -> Draft {
    let ops = if has_parent {
        Vec::from([
            Op::OwnFunction,
            Op::NewTarget,
            Op::RestArguments(0),
            Op::CallParent,
            Op::KeepLocal(0),
            Op::OwnFunction,
            Op::InitFields,
            Op::Pop,
            Op::Undefined,
            Op::Local(0),
            Op::ReturnFromChild,
        ])
    } else {
        Vec::from([Op::Undefined, Op::Return])
    };
    Draft {
        kind: if has_parent {
            Kind::ChildConstructor
        } else {
            Kind::Constructor
        },
        traits: Traits {
            is_strict: true,
            keeps_arguments: has_parent,
            is_class: true,
            ..Traits::default()
        },
        name: None,
        length: 0,
        parameters: 0,
        locals: 1,
        ops,
        numbers: Vec::new(),
        names: Vec::new(),
        handlers: Vec::new(),
        inner: Vec::new(),
        captures: Vec::new(),
        outside: Vec::new(),
        templates: Vec::new(),
        patterns: Vec::new(),
        places: Vec::new(),
        range,
        declared: Vec::new(),
    }
}

impl Compiler<'_> {
    pub(super) fn class(&mut self, id: Id, name: Option<Atom>) -> Result<()> {
        let Node::Class(class) = self.tree.take(id) else {
            return Ok(());
        };
        let class = *class;
        let name = class.name.or(name);
        self.open_scope(class.scope)?;
        self.pseudo_private(&class);
        match class.parent {
            Some(parent) => self.value(parent)?,
            None => self.emit(Op::Hole),
        }
        self.mark(id);
        let given = name.unwrap_or(names::EMPTY);
        self.emit(Op::Text(given));
        let constructor = if let Some(constructor) = class.constructor {
            let place = self.adopt(constructor, Some(given))?;
            self.inner[place as usize].range = class.source;
            place
        } else {
            let mut draft = plain_constructor(class.parent.is_some(), class.source);
            draft.name = Some(given);
            self.inner.push(draft);
            count(self.inner.len() - 1)
        };
        self.emit(Op::Class(constructor));
        self.height -= 1;
        for member in &class.members {
            self.member(*member)?;
        }
        self.emit(Op::Pop);
        if let Some(own) = class.name
            && self.tree.scope(class.scope).find(own).is_some()
        {
            self.emit(Op::Double);
            self.init(own);
        }
        if let Some(fields) = class.fields {
            self.closure(fields, None)?;
            self.emit(Op::SetFields);
        }
        if let Some(statics) = class.statics {
            self.emit(Op::Double);
            self.closure(statics, None)?;
            self.emit(Op::SetHome);
            self.emit(Op::Swap);
            self.emit(Op::Call(0));
            self.emit(Op::Pop);
        }
        self.close_scope(class.scope);
        Ok(())
    }

    fn pseudo_private(&mut self, class: &Class) {
        for name in &class.private_names {
            self.emit(Op::NewPrivate(*name));
            self.init(*name);
        }
    }

    fn member(&mut self, member: Member) -> Result<()> {
        match member {
            Member::Method {
                key,
                function,
                access,
                is_static,
            } => {
                if is_static {
                    self.emit(Op::Swap);
                }
                if let Some(name) = self.key(key)? {
                    self.emit(Op::Text(name));
                }
                self.closure(function, None)?;
                let flags = flags_of(access);
                self.emit(Op::NameBy(flags));
                self.emit(Op::DefineMethod(flags & !IS_LISTED));
                if is_static {
                    self.emit(Op::Swap);
                }
            }
            Member::Private {
                holder,
                function,
                name,
                access,
            } => {
                self.load(name);
                self.closure(function, None)?;
                self.emit(Op::NameBy(flags_of(access)));
                self.emit(Op::SetHomeOf);
                self.init(holder);
            }
            Member::Key { holder, key } => {
                let _ = self.key(key)?;
                self.init(holder);
            }
        }
        Ok(())
    }
}
