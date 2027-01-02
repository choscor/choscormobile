use super::{Compiler, Op};
use crate::atoms::Atom;
use crate::names;
use alloc::vec::Vec;

impl Compiler<'_> {
    fn withs_around(&self, name: Atom) -> Vec<Atom> {
        let mut found = Vec::new();
        let mut next = Some(self.scope);
        while let Some(scope) = next {
            let here = self.tree.scope(scope);
            let is_own = scope == self.function.scope && self.function.own_name == Some(name);
            let is_arguments = name == names::ARGUMENTS && here.is_function && !here.is_arrow;
            if here.find(name).is_some() || is_own || is_arguments {
                break;
            }
            found.extend(here.with);
            next = here.parent;
        }
        found
    }

    pub(super) fn holder_of(&mut self, name: Atom) -> Option<u32> {
        if !self.tree.has_with {
            return None;
        }
        let withs = self.withs_around(name);
        let last = withs.len().checked_sub(1)?;
        let found = self.label();
        for (place, with) in withs.into_iter().enumerate() {
            self.load(with);
            self.emit(Op::Holding(name));
            if place < last {
                self.jump(Op::JumpIfPresent, found);
            }
        }
        self.here(found);
        let holder = self.slot();
        self.emit(Op::SetLocal(holder));
        Some(holder)
    }

    fn load_plain(&mut self, name: Atom, is_type: bool) {
        self.load(name);
        if is_type && let Some(Op::Captured(place)) = self.ops.last().copied() {
            self.ops.pop();
            self.ops.push(Op::CapturedType(place));
        }
    }

    pub(super) fn load_from(&mut self, holder: Option<u32>, name: Atom, is_type: bool) {
        let Some(holder) = holder else {
            self.load_plain(name, is_type);
            return;
        };
        let (held, end) = (self.label(), self.label());
        self.emit(Op::Local(holder));
        self.jump(Op::JumpIfPresent, held);
        self.load_plain(name, is_type);
        self.jump(Op::Jump, end);
        self.here(held);
        let site = self.site(name);
        self.emit(Op::Get(site));
        self.here(end);
    }

    pub(super) fn load_name(&mut self, name: Atom, is_type: bool) {
        let holder = self.holder_of(name);
        self.load_from(holder, name, is_type);
        self.free.extend(holder);
    }

    pub(super) fn store_in(&mut self, holder: Option<u32>, name: Atom) {
        let Some(holder) = holder else {
            self.store(name);
            return;
        };
        let (held, end) = (self.label(), self.label());
        self.emit(Op::Local(holder));
        self.jump(Op::JumpIfPresent, held);
        self.store(name);
        self.jump(Op::Jump, end);
        self.height += 2;
        self.here(held);
        self.emit(Op::Swap);
        let site = self.site(name);
        self.emit(Op::Set(site));
        self.emit(Op::Pop);
        self.here(end);
        self.release(holder);
    }

    pub(super) fn store_name(&mut self, name: Atom) {
        let holder = self.holder_of(name);
        self.store_in(holder, name);
    }
}
