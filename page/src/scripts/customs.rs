use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use choscormobile_script::heap::{ObjectRef, Value};
use choscormobile_script::{Call, Done, Engine, Native, Thrown, method, names};

use super::classes::{self, Sort};
use super::collections::{self, Filter};
use super::{
    document, elements, events, fail, held, inside, maybe_wrap, nodes, option, page, report,
    string, text_argument, text_of, this_held, this_node, world, wrap, wrapped,
};
use crate::dom::{Document, Element, NodeId, Space};
use crate::shadow::is_custom_name;

const CALLS: [&str; 8] = [
    "connectedCallback",
    "disconnectedCallback",
    "adoptedCallback",
    "attributeChangedCallback",
    "formAssociatedCallback",
    "formResetCallback",
    "formDisabledCallback",
    "formStateRestoreCallback",
];
const JOINED: usize = 0;
const LEFT: usize = 1;
const MOVED: usize = 2;
const CHANGED: usize = 3;
const FIRST_OF_FORMS: usize = 4;
const RESET: usize = 5;

struct Definition {
    name: String,
    local: String,
    class: ObjectRef,
    calls: [Value; CALLS.len()],
    observed: Vec<String>,
    is_for_forms: bool,
    bars_shadow: bool,
    bars_internals: bool,
}

enum Errand {
    Upgrade(NodeId, usize),
    Call(NodeId, usize, Vec<Value>),
}

#[derive(Default)]
pub struct Customs {
    definitions: Vec<Rc<Definition>>,
    waiting: Vec<(String, ObjectRef)>,
    states: BTreeMap<NodeId, usize>,
    failed: BTreeSet<NodeId>,
    has_internals: BTreeSet<NodeId>,
    building: Vec<(usize, Option<NodeId>)>,
    queue: Vec<Errand>,
    is_defining: bool,
    pub is_asleep: bool,
}

impl Definition {
    fn fits(&self, element: &Element) -> bool {
        element.space == Space::Html
            && *element.name == *self.local
            && (self.name == self.local || element.attribute("is") == Some(&self.name))
    }
}

impl Errand {
    const fn node(&self) -> NodeId {
        match self {
            Self::Upgrade(id, _) | Self::Call(id, ..) => *id,
        }
    }
}

impl Customs {
    pub fn nodes(&self) -> impl Iterator<Item = NodeId> {
        let building = self.building.iter().filter_map(|(_, id)| *id);
        self.queue.iter().map(Errand::node).chain(building)
    }

    pub fn values(&self, found: &mut Vec<Value>) {
        for definition in &self.definitions {
            found.push(Value::Object(definition.class));
            found.extend(definition.calls);
        }
        for (_, promise) in &self.waiting {
            found.push(Value::Object(*promise));
        }
        for errand in &self.queue {
            if let Errand::Call(_, _, values) = errand {
                found.extend(values);
            }
        }
    }

    pub fn forget(&mut self, is_alive: &dyn Fn(NodeId) -> bool) {
        self.states.retain(|id, _| is_alive(*id));
        self.failed.retain(|id| is_alive(*id));
        self.has_internals.retain(|id| is_alive(*id));
    }

    fn of_element(&self, element: &Element) -> Option<usize> {
        let mut definitions = self.definitions.iter();
        definitions.position(|definition| definition.fits(element))
    }

    fn named(&self, name: &str) -> Option<usize> {
        let mut definitions = self.definitions.iter();
        definitions.position(|definition| definition.name == name)
    }

    fn of(&self, id: NodeId) -> Option<&Rc<Definition>> {
        self.definitions.get(*self.states.get(&id)?)
    }
}

pub static REGISTRY: &[Native] = &[
    method("define", 2, |e, c| {
        let name = text_argument(e, c, 0)?;
        let (class, options) = (e.argument(c, 1), e.argument(c, 2));
        let Some(class) = class.object().filter(|_| e.is_constructor(class)) else {
            return Err(e.wrong("The second argument is not a constructor"));
        };
        if !is_custom_name(&name) {
            let text = format!("'{name}' is not a valid custom element name");
            return Err(fail(e, "SyntaxError", &text));
        }
        let extended = option(e, options, "extends")?;
        let local = if extended.is_nothing() {
            name.clone()
        } else {
            text_of(e, extended)?
        };
        let customs = &world(e).customs;
        let is_taken = customs.named(&name).is_some()
            || customs.definitions.iter().any(|known| known.class == class)
            || customs.is_defining
            || local != name && !classes::is_known_tag(&local);
        if is_taken {
            let text = format!("'{name}' can't be defined with this name or class");
            return Err(fail(e, "NotSupportedError", &text));
        }
        world(e).customs.is_defining = true;
        let definition = read(e, name.clone(), local, class);
        world(e).customs.is_defining = false;
        let definition = Rc::new(definition?);
        world(e).customs.definitions.push(definition);
        seek(e, Document::ROOT);
        let waiting = &mut world(e).customs.waiting;
        if let Some(place) = waiting.iter().position(|(known, _)| *known == name) {
            let (_, promise) = waiting.remove(place);
            e.resolve(promise, Value::Object(class))?;
        }
        Ok(Value::Undefined)
    }),
    method("get", 1, |e, c| {
        let name = text_argument(e, c, 0)?;
        let customs = &world(e).customs;
        let found = customs.named(&name);
        let found = found.map(|place| customs.definitions[place].class);
        Ok(found.map_or(Value::Undefined, Value::Object))
    }),
    method("getName", 1, |e, c| {
        let class = e.argument(c, 0);
        let mut definitions = world(e).customs.definitions.iter();
        let found = definitions.find(|known| Value::Object(known.class) == class);
        let name = found.map(|known| known.name.clone());
        Ok(name.map_or(Value::Null, |name| string(e, &name)))
    }),
    method("whenDefined", 1, |e, c| {
        let name = text_argument(e, c, 0)?;
        let customs = &world(e).customs;
        if let Some(place) = customs.named(&name) {
            let class = customs.definitions[place].class;
            return Ok(Value::Object(e.promise_for(Value::Object(class))?));
        }
        let mut waiting = customs.waiting.iter();
        if let Some((_, promise)) = waiting.find(|(known, _)| *known == name) {
            return Ok(Value::Object(*promise));
        }
        let promise = e.new_promise();
        if is_custom_name(&name) {
            world(e).customs.waiting.push((name, promise));
        } else {
            e.keep(&[Value::Object(promise)]);
            let text = format!("'{name}' is not a valid custom element name");
            if let Thrown::Value(error) = fail(e, "SyntaxError", &text) {
                e.reject(promise, error);
            }
        }
        Ok(Value::Object(promise))
    }),
    method("upgrade", 1, |e, c| {
        let root = super::node_argument(e, c, 0)?;
        seek(e, root);
        Ok(Value::Undefined)
    }),
];

fn read(engine: &mut Engine, name: String, local: String, class: ObjectRef) -> Done<Definition> {
    let prototype = engine.get(Value::Object(class), names::PROTOTYPE)?;
    if prototype.object().is_none() {
        return Err(engine.wrong("The class has no prototype"));
    }
    let mut definition = Definition {
        name,
        local,
        class,
        calls: [Value::Undefined; CALLS.len()],
        observed: Vec::new(),
        is_for_forms: false,
        bars_shadow: false,
        bars_internals: false,
    };
    let call = |engine: &mut Engine, place: usize| -> Done<Value> {
        let found = option(engine, prototype, CALLS[place])?;
        if found == Value::Undefined {
            return Ok(found);
        }
        engine.callable(found)
    };
    for (place, held) in definition.calls.iter_mut().enumerate().take(FIRST_OF_FORMS) {
        *held = call(engine, place)?;
    }
    let own = Value::Object(class);
    if definition.calls[CHANGED] != Value::Undefined {
        definition.observed = words(engine, own, "observedAttributes")?;
    }
    let barred = words(engine, own, "disabledFeatures")?;
    definition.bars_shadow = barred.iter().any(|word| word == "shadow");
    definition.bars_internals = barred.iter().any(|word| word == "internals");
    let is_for_forms = option(engine, own, "formAssociated")?;
    definition.is_for_forms = engine.is_true(is_for_forms);
    if definition.is_for_forms {
        for (place, held) in definition.calls.iter_mut().enumerate().skip(FIRST_OF_FORMS) {
            *held = call(engine, place)?;
        }
    }
    Ok(definition)
}

fn words(engine: &mut Engine, class: Value, name: &str) -> Done<Vec<String>> {
    let list = option(engine, class, name)?;
    if list == Value::Undefined {
        return Ok(Vec::new());
    }
    let list = engine.list_from(list)?;
    list.into_iter().map(|word| text_of(engine, word)).collect()
}

fn queue(engine: &mut Engine, errand: Errand) {
    world(engine).customs.queue.push(errand);
    engine.has_errands = true;
}

pub fn seek(engine: &mut Engine, root: NodeId) {
    let world = world(engine);
    if world.customs.definitions.is_empty() {
        return;
    }
    let held = &world.page.document;
    let all = core::iter::once(root).chain(held.deep(root));
    let found: Vec<(NodeId, usize)> = all
        .filter(|id| !world.customs.states.contains_key(id) && !world.customs.failed.contains(id))
        .filter_map(|id| Some((id, world.customs.of_element(held.element(id)?)?)))
        .collect();
    for (id, place) in found {
        queue(engine, Errand::Upgrade(id, place));
    }
}

pub fn seek_one(engine: &mut Engine, id: NodeId) {
    let world = world(engine);
    let element = world.page.document.element(id);
    let place = element.and_then(|element| world.customs.of_element(element));
    if let Some(place) = place
        && !world.customs.is_asleep
    {
        queue(engine, Errand::Upgrade(id, place));
    }
}

pub fn copied(engine: &mut Engine, from: NodeId, to: NodeId) {
    let customs = &world(engine).customs;
    match customs.states.get(&from).copied() {
        Some(place) if !customs.is_asleep => queue(engine, Errand::Upgrade(to, place)),
        _ => seek_one(engine, to),
    }
}

pub fn adopted(engine: &mut Engine, roots: &[NodeId], documents: [NodeId; 2]) {
    if world(engine).customs.states.is_empty() || documents[0] == documents[1] {
        return;
    }
    let documents = documents.map(|id| wrap(engine, id));
    for root in roots {
        let all = document(engine).deep(*root);
        for id in core::iter::once(*root).chain(all) {
            tell(engine, id, MOVED, Vec::from(documents));
        }
    }
}

pub fn joined(engine: &mut Engine, new: &[NodeId]) {
    if world(engine).customs.definitions.is_empty() {
        return;
    }
    for root in new {
        let all = document(engine).deep(*root);
        for id in core::iter::once(*root).chain(all) {
            if world(engine).customs.states.contains_key(&id) {
                tell(engine, id, JOINED, Vec::new());
                continue;
            }
            if !world(engine).customs.failed.contains(&id) {
                seek_one(engine, id);
            }
        }
    }
}

pub fn left(engine: &mut Engine, old: &[NodeId]) {
    if world(engine).customs.states.is_empty() {
        return;
    }
    for root in old {
        let all = document(engine).deep(*root);
        for id in core::iter::once(*root).chain(all) {
            tell(engine, id, LEFT, Vec::new());
        }
    }
}

fn tell(engine: &mut Engine, id: NodeId, call: usize, values: Vec<Value>) {
    let definition = world(engine).customs.of(id);
    if definition.is_some_and(|definition| definition.calls[call] != Value::Undefined) {
        queue(engine, Errand::Call(id, call, values));
    }
}

pub fn was_reset(engine: &mut Engine, form: NodeId) {
    let held = document(engine);
    let root = held.root_of(form);
    let all: Vec<NodeId> = held.descendants(root).collect();
    for id in all {
        if world(engine)
            .customs
            .of(id)
            .is_some_and(|held| held.is_for_forms)
            && super::forms::form_of(document(engine), id) == Some(form)
        {
            tell(engine, id, RESET, Vec::new());
        }
    }
}

fn change(engine: &mut Engine, name: &str, old: Option<&str>, new: Option<&str>) -> Vec<Value> {
    let name = string(engine, name);
    let old = super::maybe_string(engine, old);
    let new = super::maybe_string(engine, new);
    Vec::from([name, old, new, Value::Null])
}

pub fn attribute(
    engine: &mut Engine,
    id: NodeId,
    name: &str,
    old: Option<&str>,
    new: Option<&str>,
) {
    let definition = world(engine).customs.of(id);
    let is_observed = definition.is_some_and(|definition| {
        let mut observed = definition.observed.iter();
        observed.any(|known| *known == *name)
    });
    if is_observed {
        let values = change(engine, name, old, new);
        tell(engine, id, CHANGED, values);
    }
}

pub fn run(engine: &mut Engine) -> Done<()> {
    engine.has_errands = false;
    let errands = core::mem::take(&mut world(engine).customs.queue);
    let start = engine.heap.kept.len();
    for errand in &errands {
        wrap(engine, errand.node());
        if let Errand::Call(_, _, values) = errand {
            engine.keep(values);
        }
    }
    for errand in errands {
        match errand {
            Errand::Upgrade(id, place) => upgrade(engine, id, place)?,
            Errand::Call(id, call, values) => call_back(engine, id, call, &values)?,
        }
    }
    engine.heap.kept.truncate(start);
    Ok(())
}

fn call_back(engine: &mut Engine, id: NodeId, call: usize, values: &[Value]) -> Done<()> {
    let Some(definition) = world(engine).customs.of(id) else {
        return Ok(());
    };
    let work = definition.calls[call];
    if work == Value::Undefined {
        return Ok(());
    }
    let this = wrap(engine, id);
    super::run(engine, work, this, values)
}

fn upgrade(engine: &mut Engine, id: NodeId, place: usize) -> Done<()> {
    let customs = &mut world(engine).customs;
    if customs.states.contains_key(&id) || customs.failed.contains(&id) {
        return Ok(());
    }
    let class = customs.definitions[place].class;
    let has_shadow = document(engine).shadow_of(id).is_some();
    if customs_bar(engine, place) && has_shadow {
        world(engine).customs.failed.insert(id);
        return Ok(());
    }
    world(engine).customs.failed.insert(id);
    world(engine).customs.building.push((place, Some(id)));
    let own = wrap(engine, id);
    let made = engine.construct(class, class, &[]);
    world(engine).customs.building.pop();
    match made {
        Ok(made) if made == own => {}
        Ok(_) => {
            let thrown = engine.wrong("The constructor returned another element");
            return report(engine, thrown);
        }
        Err(thrown) => return report(engine, thrown),
    }
    settle(engine, id, place);
    let attributes = elements::this_element(engine, id).attributes.clone();
    for held in attributes {
        let definition = &world(engine).customs.definitions[place];
        if definition.observed.iter().any(|name| **name == *held.name) {
            let values = change(engine, &held.name, None, Some(&held.value));
            engine.keep(&values);
            call_back(engine, id, CHANGED, &values)?;
        }
    }
    if nodes::is_connected(document(engine), id) {
        call_back(engine, id, JOINED, &[])?;
    }
    Ok(())
}

fn customs_bar(engine: &mut Engine, place: usize) -> bool {
    world(engine).customs.definitions[place].bars_shadow
}

fn settle(engine: &mut Engine, id: NodeId, place: usize) {
    let world = world(engine);
    world.customs.failed.remove(&id);
    world.customs.states.insert(id, place);
    world.page.situation.defined.insert(id);
    world.page.touch();
}

pub fn create(engine: &mut Engine, name: &str, options: Value) -> Done<NodeId> {
    let is = match options {
        Value::Object(_) => option(engine, options, "is")?,
        _ => Value::Undefined,
    };
    let is = if is == Value::Undefined {
        None
    } else {
        Some(text_of(engine, is)?)
    };
    let customs = &world(engine).customs;
    let wanted = is.as_deref().unwrap_or(name);
    let place = customs.named(wanted).or_else(|| customs.named(name));
    let place = place.filter(|place| customs.definitions[*place].local == name);
    let Some(place) = place else {
        return Ok(elements::make(engine, name, Space::Html));
    };
    let definition = Rc::clone(&customs.definitions[place]);
    if definition.local != definition.name {
        let id = elements::make(engine, name, Space::Html);
        upgrade(engine, id, place)?;
        return Ok(id);
    }
    let made = engine.construct(definition.class, definition.class, &[]);
    let problem = match made {
        Ok(made) => {
            let id = wrapped(engine, made);
            let is_plain = id.is_some_and(|id| {
                let node = document(engine).node(id);
                let is_alone = node.parent.is_none() && node.first.is_none();
                let element = elements::this_element(engine, id);
                is_alone && element.attributes.is_empty() && *element.name == *name
            });
            if let Some(id) = id.filter(|_| is_plain) {
                return Ok(id);
            }
            let text = "The constructor must return an empty element of its own name";
            fail(engine, "NotSupportedError", text)
        }
        Err(thrown) => thrown,
    };
    report(engine, problem)?;
    let id = elements::make(engine, name, Space::Html);
    world(engine).customs.failed.insert(id);
    Ok(id)
}

pub fn construct(engine: &mut Engine, call: &Call, sort: Sort) -> Done<Value> {
    let customs = &world(engine).customs;
    let place = call.new_target.and_then(|class| {
        let mut definitions = customs.definitions.iter();
        definitions.position(|known| known.class == class)
    });
    let definition = place.map(|place| Rc::clone(&customs.definitions[place]));
    let (Some(place), Some(definition)) = (place, definition) else {
        return Err(engine.wrong("Illegal constructor"));
    };
    let wanted = if definition.local == definition.name {
        Sort::HTMLElement
    } else {
        classes::sort_of_tag(&definition.local)
    };
    if wanted != sort {
        return Err(engine.wrong("Illegal constructor: the class extends another element"));
    }
    if let Some(top) = world(engine).customs.building.last_mut()
        && top.0 == place
    {
        return match top.1.take() {
            Some(id) => Ok(wrap(engine, id)),
            None => Err(engine.wrong("This element was already constructed")),
        };
    }
    let id = elements::make(engine, &definition.local, Space::Html);
    settle(engine, id, place);
    Ok(wrap(engine, id))
}

pub fn may_have_shadow(engine: &mut Engine, id: NodeId) -> bool {
    let world = world(engine);
    let element = world.page.document.element(id);
    let place = element.and_then(|element| world.customs.of_element(element));
    place.is_none_or(|place| !world.customs.definitions[place].bars_shadow)
}

const STATES: usize = 1;

pub fn attach_internals(engine: &mut Engine, call: &Call) -> Done<Value> {
    let id = this_node(engine, call)?;
    let world = world(engine);
    let element = world.page.document.element(id);
    let place = element.and_then(|element| world.customs.of_element(element));
    let definition = place.map(|place| &world.customs.definitions[place]);
    let is_building = world.customs.failed.contains(&id);
    let fits = definition.is_some_and(|found| found.name == found.local && !found.bars_internals)
        && (is_building || world.customs.states.contains_key(&id));
    if !fits || !world.customs.has_internals.insert(id) {
        let text = "This element can't have internals";
        return Err(fail(engine, "NotSupportedError", text));
    }
    let states = held(engine, Sort::CustomStateSet, Vec::from([call.this]));
    let values = Vec::from([call.this, Value::Object(states)]);
    Ok(Value::Object(held(engine, Sort::ElementInternals, values)))
}

fn owner(engine: &mut Engine, call: &Call, sort: Sort) -> Done<NodeId> {
    let object = this_held(engine, call, sort)?;
    let node = inside(engine, object, 0);
    wrapped(engine, node).ok_or_else(|| engine.wrong("Illegal invocation"))
}

fn form_owner(engine: &mut Engine, call: &Call) -> Done<NodeId> {
    let id = owner(engine, call, Sort::ElementInternals)?;
    let definition = world(engine).customs.of(id);
    if definition.is_some_and(|definition| !definition.is_for_forms) {
        let text = "The element is not form-associated";
        return Err(fail(engine, "NotSupportedError", text));
    }
    Ok(id)
}

fn check(engine: &mut Engine, call: &Call) -> Done<Value> {
    let id = form_owner(engine, call)?;
    let is_valid = !page(engine).situation.problems.contains_key(&id);
    if !is_valid && let Value::Object(target) = wrap(engine, id) {
        let event = events::new(engine, Sort::Event, "invalid", (false, true), &[]);
        events::dispatch(engine, target, event)?;
    }
    Ok(Value::Bool(is_valid))
}

pub static INTERNALS: &[Native] = &[
    method("get shadowRoot", 0, |e, c| {
        let id = owner(e, c, Sort::ElementInternals)?;
        let root = document(e).shadow_of(id);
        Ok(maybe_wrap(e, root))
    }),
    method("get states", 0, |e, c| {
        let own = this_held(e, c, Sort::ElementInternals)?;
        Ok(inside(e, own, STATES))
    }),
    method("get form", 0, |e, c| {
        let id = form_owner(e, c)?;
        let form = super::forms::form_of(document(e), id);
        Ok(maybe_wrap(e, form))
    }),
    method("get labels", 0, |e, c| {
        let id = form_owner(e, c)?;
        let list = collections::live(e, Sort::NodeList, id, Filter::Labels, "");
        Ok(Value::Object(list))
    }),
    method("setFormValue", 1, |e, c| {
        let id = form_owner(e, c)?;
        let value = e.argument(c, 0);
        if value.is_nothing() {
            page(e).situation.values.remove(&id);
        } else {
            let text = text_of(e, value)?;
            page(e).situation.values.insert(id, text);
        }
        page(e).touch();
        Ok(Value::Undefined)
    }),
    method("setValidity", 0, |e, c| {
        let id = form_owner(e, c)?;
        let flags = e.argument(c, 0);
        let mut is_wrong = false;
        for name in [
            "valueMissing",
            "typeMismatch",
            "patternMismatch",
            "tooLong",
            "tooShort",
            "rangeUnderflow",
            "rangeOverflow",
            "stepMismatch",
            "badInput",
            "customError",
        ] {
            let flag = option(e, flags, name)?;
            is_wrong |= e.is_true(flag);
        }
        let text = e.argument(c, 1);
        let text = if text.is_nothing() {
            String::new()
        } else {
            text_of(e, text)?
        };
        if is_wrong && text.is_empty() {
            return Err(e.wrong("A problem needs a message"));
        }
        let problems = &mut page(e).situation.problems;
        if is_wrong {
            problems.insert(id, text);
        } else {
            problems.remove(&id);
        }
        page(e).touch();
        Ok(Value::Undefined)
    }),
    method("get willValidate", 0, |e, c| {
        form_owner(e, c)?;
        Ok(Value::Bool(true))
    }),
    method("get validationMessage", 0, |e, c| {
        let id = form_owner(e, c)?;
        let text = page(e).situation.problems.get(&id).cloned();
        Ok(string(e, &text.unwrap_or_default()))
    }),
    method("checkValidity", 0, check),
    method("reportValidity", 0, check),
];

fn states_of(engine: &mut Engine, call: &Call) -> Done<(NodeId, Vec<String>)> {
    let id = owner(engine, call, Sort::CustomStateSet)?;
    let states = page(engine).situation.states.get(&id);
    let states = states.into_iter().flatten().cloned().collect();
    Ok((id, states))
}

fn list(engine: &mut Engine, call: &Call) -> Done<Value> {
    let (_, states) = states_of(engine, call)?;
    let states = states.iter().map(|state| string(engine, state)).collect();
    let list = engine.array(states);
    let name = engine.heap.atoms.intern("values");
    let work = engine.get(list, name)?;
    engine.call(work, list, &[])
}

pub static STATE_SET: &[Native] = &[
    method("get size", 0, |e, c| {
        let (_, states) = states_of(e, c)?;
        Ok(super::count(states.len()))
    }),
    method("add", 1, |e, c| {
        let (id, _) = states_of(e, c)?;
        let name = text_argument(e, c, 0)?;
        let page = page(e);
        page.situation.states.entry(id).or_default().insert(name);
        page.touch();
        Ok(c.this)
    }),
    method("delete", 1, |e, c| {
        let (id, _) = states_of(e, c)?;
        let name = text_argument(e, c, 0)?;
        let page = page(e);
        page.touch();
        let states = page.situation.states.get_mut(&id);
        Ok(Value::Bool(
            states.is_some_and(|states| states.remove(&name)),
        ))
    }),
    method("has", 1, |e, c| {
        let (_, states) = states_of(e, c)?;
        let name = text_argument(e, c, 0)?;
        Ok(Value::Bool(states.contains(&name)))
    }),
    method("clear", 0, |e, c| {
        let (id, _) = states_of(e, c)?;
        page(e).situation.states.remove(&id);
        page(e).touch();
        Ok(Value::Undefined)
    }),
    method("forEach", 1, |e, c| {
        let (_, states) = states_of(e, c)?;
        let (work, this) = (e.argument(c, 0), e.argument(c, 1));
        let work = e.callable(work)?;
        for state in states {
            let state = string(e, &state);
            e.call(work, this, &[state, state, c.this])?;
        }
        Ok(Value::Undefined)
    }),
    method("values", 0, list),
    method("keys", 0, list),
    method("[Symbol.iterator]", 0, list),
];
