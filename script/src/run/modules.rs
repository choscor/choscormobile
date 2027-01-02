use super::steps::Here;
use super::{Done, Engine, Mistake, Thrown};
use crate::atoms::Atom;
use crate::code::{Code, Text};
use crate::heap::{CellRef, Heap, Marker, ObjectRef, Value};
use crate::names;
use crate::object::{Kind, Reaction, State};
use crate::parser::{Exported, Imported, Record};
use crate::shape::Flags;
use alloc::collections::BTreeSet;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

pub struct Module {
    address: String,
    record: Record,
    code: Rc<Code>,
    names: Vec<Atom>,
    cells: Vec<CellRef>,
    requests: Vec<usize>,
    namespace: Option<ObjectRef>,
    about: Option<ObjectRef>,
    runner: Option<ObjectRef>,
    is_loading: bool,
    is_linked: bool,
    is_started: bool,
    evaluation: Option<usize>,
}

pub struct Evaluation {
    order: Vec<usize>,
    at: usize,
    pub promise: ObjectRef,
}

#[derive(Clone, Copy)]
enum Resolved {
    Cell(CellRef),
    Space(usize),
}

impl Module {
    pub fn trace(&self, marker: &mut Marker, heap: &Heap) {
        for cell in &self.cells {
            marker.cell(*cell, heap);
        }
        let objects = [self.namespace, self.about, self.runner];
        for object in objects.into_iter().flatten() {
            marker.object(object);
        }
    }
}

impl Engine {
    pub fn add_module(&mut self, address: &str, source: &str) -> Done<usize> {
        self.heap.atoms.is_pinning = true;
        let parsed = crate::parser::module(source, &mut self.heap.atoms);
        self.heap.atoms.is_pinning = false;
        let text = Rc::new(Text {
            name: address.into(),
            source: source.into(),
        });
        let atoms = &self.heap.atoms;
        let is_private = |name| atoms.letters(name).at(0) == Some(u16::from(b'#'));
        let finished = parsed.and_then(|(draft, record)| {
            let finished = draft.finish(&text, &is_private)?;
            Ok((finished, record))
        });
        let (finished, record) = match finished {
            Ok(both) => both,
            Err(problem) => return Err(self.syntax_error(problem, address, source)),
        };
        let cells = finished.exported.iter();
        let cells = cells.map(|_| self.heap.cell(Value::Hole)).collect();
        self.modules.push(Module {
            address: address.into(),
            record,
            code: finished.code,
            names: finished.exported,
            cells,
            requests: Vec::new(),
            namespace: None,
            about: None,
            runner: None,
            is_loading: false,
            is_linked: false,
            is_started: false,
            evaluation: None,
        });
        Ok(self.modules.len() - 1)
    }

    pub fn module(&mut self, request: &str, from: &str) -> Done<usize> {
        let found = self.load_module.and_then(|load| load(self, request, from));
        let Some((address, source)) = found else {
            let text = alloc::format!("Failed to fetch module '{request}'");
            return Err(self.mistake(Mistake::Type, &text));
        };
        let known = |module: &Module| module.address == address;
        if let Some(place) = self.modules.iter().position(known) {
            if !self.modules[place].is_loading {
                self.load_requests(place)?;
            }
            return Ok(place);
        }
        let place = self.add_module(&address, &source)?;
        self.load_requests(place)?;
        Ok(place)
    }

    pub(crate) fn load_requests(&mut self, place: usize) -> Done<()> {
        self.modules[place].is_loading = true;
        let result = self.load_all_requests(place);
        self.modules[place].is_loading = false;
        result
    }

    fn load_all_requests(&mut self, place: usize) -> Done<()> {
        let module = &self.modules[place];
        let address = module.address.clone();
        let wanted = module.record.requests.clone();
        for &name in &wanted[module.requests.len()..] {
            let request = self.heap.atoms.letters(name).text();
            let found = self.deeper(|engine| engine.module(&request, &address))?;
            self.modules[place].requests.push(found);
        }
        Ok(())
    }

    fn find_export(
        &mut self,
        place: usize,
        name: Atom,
        seen: &mut Vec<(usize, Atom)>,
    ) -> Done<Option<Resolved>> {
        if seen.contains(&(place, name)) {
            return Ok(None);
        }
        seen.push((place, name));
        let exports = self.modules[place].record.exports.clone();
        for exported in &exports {
            match *exported {
                Exported::Own { name: own, local } if own == name => {
                    let module = &self.modules[place];
                    let found = module.names.iter().position(|known| *known == local);
                    return Ok(self.import_or_cell(place, local, found));
                }
                Exported::Other {
                    name: own,
                    from,
                    what,
                } if own == name => {
                    let from = self.modules[place].requests[from as usize];
                    return match what {
                        Imported::Everything => Ok(Some(Resolved::Space(from))),
                        Imported::Name(name) => self.find_export(from, name, seen),
                    };
                }
                _ => {}
            }
        }
        if name == names::DEFAULT {
            return Ok(None);
        }
        let mut result: Option<Resolved> = None;
        for exported in &exports {
            let Exported::All { from } = *exported else {
                continue;
            };
            let from = self.modules[place].requests[from as usize];
            let found = self.find_export(from, name, seen)?;
            match (result, found) {
                (None, found) => result = found,
                (Some(Resolved::Cell(one)), Some(Resolved::Cell(two))) if one != two => {
                    return Err(self.mistake(Mistake::Syntax, "An exported name is ambiguous"));
                }
                _ => {}
            }
        }
        Ok(result)
    }

    fn import_or_cell(
        &mut self,
        place: usize,
        local: Atom,
        found: Option<usize>,
    ) -> Option<Resolved> {
        let module = &self.modules[place];
        let import = module.record.imports.iter();
        let import = import.clone().find(|(name, ..)| *name == local);
        if let Some((_, from, Imported::Everything)) = import {
            return Some(Resolved::Space(module.requests[*from as usize]));
        }
        found.map(|found| Resolved::Cell(module.cells[found]))
    }

    fn link(&mut self, place: usize) -> Done<()> {
        if self.modules[place].is_linked {
            return Ok(());
        }
        self.modules[place].is_linked = true;
        for request in self.modules[place].requests.clone() {
            if let Err(thrown) = self.deeper(|engine| engine.link(request)) {
                self.modules[place].is_linked = false;
                return Err(thrown);
            }
        }
        let exports = self.modules[place].record.exports.clone();
        for exported in exports {
            if let Exported::Other { name, .. } = exported
                && self.find_export(place, name, &mut Vec::new())?.is_none()
            {
                return Err(self.no_export(name));
            }
        }
        for (name, from, what) in self.modules[place].record.imports.clone() {
            let from = self.modules[place].requests[from as usize];
            let resolved = match what {
                Imported::Everything => Resolved::Space(from),
                Imported::Name(wanted) => match self.find_export(from, wanted, &mut Vec::new())? {
                    Some(resolved) => resolved,
                    None => return Err(self.no_export(wanted)),
                },
            };
            let cell = match resolved {
                Resolved::Cell(cell) => cell,
                Resolved::Space(from) => {
                    let space = self.namespace(from);
                    self.heap.cell(Value::Object(space))
                }
            };
            let module = &mut self.modules[place];
            if let Some(found) = module.names.iter().position(|known| *known == name) {
                module.cells[found] = cell;
            }
        }
        self.start_module(place)
    }

    fn no_export(&mut self, name: Atom) -> Thrown {
        let name = self.heap.atoms.letters(name).text();
        let text = alloc::format!("The requested module does not provide an export named '{name}'");
        self.mistake(Mistake::Syntax, &text)
    }

    fn start_module(&mut self, place: usize) -> Done<()> {
        let module = &self.modules[place];
        let (code, all) = (module.code.clone(), module.cells.clone());
        let captures = code.sources.iter().map(|source| match source {
            crate::code::Source::Captured(at) | crate::code::Source::Local(at) => all[*at as usize],
        });
        let captures: Rc<[CellRef]> = captures.collect();
        let function = self.closure_of(&code, captures, None);
        let runner = self.call(Value::Object(function), Value::Undefined, &[])?;
        self.modules[place].runner = runner.object();
        Ok(())
    }

    fn order(&mut self, place: usize, into: &mut Vec<usize>) {
        if core::mem::replace(&mut self.modules[place].is_started, true) {
            return;
        }
        for request in self.modules[place].requests.clone() {
            self.order(request, into);
        }
        into.push(place);
    }

    fn load_graph(&mut self, place: usize) -> Done<()> {
        let mut waiting = Vec::from([place]);
        let mut seen = BTreeSet::new();
        while let Some(place) = waiting.pop() {
            if seen.insert(place) {
                self.load_requests(place)?;
                waiting.extend(&self.modules[place].requests);
            }
        }
        Ok(())
    }

    pub fn run_module(&mut self, place: usize) -> Done<ObjectRef> {
        self.load_graph(place)?;
        self.link(place)?;
        if let Some(evaluation) = self.modules[place].evaluation {
            let evaluation = &self.evaluations[evaluation];
            let (promise, at) = (evaluation.promise, evaluation.at);
            let is_finished = evaluation
                .order
                .iter()
                .take(at.saturating_sub(1))
                .any(|known| *known == place);
            let is_broken = self
                .promise(promise)
                .is_some_and(|promise| matches!(promise.state, State::Broken));
            if is_finished && !is_broken {
                let promise = self.new_promise();
                self.resolve(promise, Value::Undefined)?;
                return Ok(promise);
            }
            return Ok(promise);
        }
        let promise = self.new_promise();
        let mut order = Vec::new();
        self.order(place, &mut order);
        let number = self.evaluations.len();
        for module in &order {
            self.modules[*module].evaluation = Some(number);
        }
        self.evaluations.push(Evaluation {
            order,
            at: 0,
            promise,
        });
        self.proceed(u32::try_from(number).unwrap_or(0), true, Value::Undefined)?;
        Ok(promise)
    }

    pub(crate) fn proceed(&mut self, number: u32, is_right: bool, value: Value) -> Done<()> {
        let place = number as usize;
        let promise = self.evaluations[place].promise;
        if !is_right {
            self.reject(promise, value);
            return Ok(());
        }
        loop {
            let evaluation = &mut self.evaluations[place];
            let Some(module) = evaluation.order.get(evaluation.at).copied() else {
                return self.resolve(promise, Value::Undefined);
            };
            evaluation.at += 1;
            let Some(runner) = self.modules[module].runner else {
                continue;
            };
            let waited = self.run_async(runner)?;
            let Some(inner) = self.promise(waited) else {
                continue;
            };
            inner.is_handled = true;
            match inner.state {
                State::Kept => {}
                State::Broken => {
                    let value = inner.value;
                    self.unhandled.retain(|known| *known != waited);
                    self.reject(promise, value);
                    return Ok(());
                }
                State::Waiting => {
                    self.react(waited, Reaction::Proceed(number));
                    return Ok(());
                }
            }
        }
    }

    pub(crate) fn exported(&mut self, module: u32, name: Atom) -> Option<Value> {
        let found = self.find_export(module as usize, name, &mut Vec::new());
        match found.ok().flatten()? {
            Resolved::Cell(cell) => Some(self.heap.in_cell(cell)),
            Resolved::Space(place) => Some(Value::Object(self.namespace(place))),
        }
    }

    fn all_names(&self, place: usize, seen: &mut Vec<usize>, into: &mut Vec<Atom>) {
        if seen.contains(&place) {
            return;
        }
        seen.push(place);
        let is_first = seen.len() == 1;
        let module = &self.modules[place];
        for exported in &module.record.exports {
            match *exported {
                Exported::Own { name, .. } | Exported::Other { name, .. } => {
                    if !into.contains(&name) && (is_first || name != names::DEFAULT) {
                        into.push(name);
                    }
                }
                Exported::All { from } => {
                    if let Some(from) = module.requests.get(from as usize) {
                        self.all_names(*from, seen, into);
                    }
                }
            }
        }
    }

    pub(crate) fn exported_names(&mut self, module: u32) -> Vec<Atom> {
        let mut all = Vec::new();
        self.all_names(module as usize, &mut Vec::new(), &mut all);
        all.retain(|name| {
            let found = self.find_export(module as usize, *name, &mut Vec::new());
            matches!(found, Ok(Some(_)))
        });
        all.sort_by_cached_key(|name| self.heap.atoms.letters(*name));
        all.push(names::TO_STRING_TAG);
        all
    }

    pub fn namespace(&mut self, place: usize) -> ObjectRef {
        if let Some(space) = self.modules[place].namespace {
            return space;
        }
        let kind = Kind::Module(u32::try_from(place).unwrap_or(0));
        let space = self.heap.plain(None, kind);
        let tag = self.heap.str("Module");
        self.heap
            .add_slot(space, names::TO_STRING_TAG, tag, Flags::NONE);
        self.heap.object_mut(space).is_closed = true;
        self.modules[place].namespace = Some(space);
        space
    }

    pub(crate) fn module_about(&mut self, code: &Rc<Code>) -> Value {
        let address = code.text.name.clone();
        let known = |module: &Module| module.address == address;
        let Some(place) = self.modules.iter().position(known) else {
            return Value::Undefined;
        };
        if let Some(about) = self.modules[place].about {
            return Value::Object(about);
        }
        let about = self.heap.plain(None, Kind::Plain);
        let url = self.heap.atoms.intern("url");
        let text = self.heap.str(&address);
        self.heap.add_slot(about, url, text, Flags::ALL);
        self.modules[place].about = Some(about);
        Value::Object(about)
    }

    pub(crate) fn import_later(&mut self, here: &Here) -> Done<Value> {
        let promise = self.new_promise();
        let value = self.top();
        let from = here.code.text.name.clone();
        let request = match self.letters(value) {
            Ok(request) => request.text(),
            Err(Thrown::Value(error)) => {
                self.reject(promise, error);
                return Ok(Value::Object(promise));
            }
            Err(thrown) => return Err(thrown),
        };
        let is_late = self
            .wait_module
            .is_some_and(|wait| wait(self, &request, &from, promise));
        if !is_late {
            self.finish_import(&request, &from, promise)?;
        }
        Ok(Value::Object(promise))
    }

    pub fn finish_import(&mut self, request: &str, from: &str, promise: ObjectRef) -> Done<()> {
        let result = (|| {
            let place = self.module(request, from)?;
            let waited = self.run_module(place)?;
            Ok((place, waited))
        })();
        match result {
            Ok((place, waited)) => {
                let space = Value::Object(self.namespace(place));
                let give = self.native(&crate::library::GIVE, &[space]);
                self.react(
                    waited,
                    Reaction::Call {
                        kept: Value::Object(give),
                        broken: Value::Undefined,
                        promise: Some(promise),
                        resolve: Value::Undefined,
                        reject: Value::Undefined,
                    },
                );
            }
            Err(Thrown::Value(error)) => self.reject(promise, error),
            Err(thrown) => return Err(thrown),
        }
        Ok(())
    }

    pub fn requests_of(&mut self, source: &str) -> Vec<String> {
        self.heap.atoms.is_pinning = true;
        let parsed = crate::parser::module(source, &mut self.heap.atoms);
        self.heap.atoms.is_pinning = false;
        let Ok((_, record)) = parsed else {
            return Vec::new();
        };
        let atoms = &self.heap.atoms;
        let requests = record.requests.iter();
        requests.map(|name| atoms.letters(*name).text()).collect()
    }
}
