use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet, VecDeque};
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use choscormobile_script::heap::{ObjectRef, Value};
use choscormobile_script::letters::Letters;
use choscormobile_script::{Done, Engine, Thrown, numbers};

use super::classes::{self, Sort};
use super::{
    Action, Answer, KEYS, Ready, Secrets, World, collections, document, elements, events,
    finish_task, names, nodes, number, page, places, report, string, timers, watchers, window,
    world, wrap,
};
use crate::address::join;
use crate::css::selectors::input_kind;
use crate::dom::{Document, Element, NodeId, Space};
use crate::html::{Parser, Progress};
use crate::layout::Point;
use crate::page::{Kind, Page};
use crate::paint::Scrolls;

const DEEPEST_WRITE: u8 = 20;
const LONGEST_WAIT: f64 = 86_400_000.0;
const STEPS_IN_A_MILLISECOND: f64 = 50_000.0;

#[derive(Clone)]
enum Source {
    Asked,
    Missing,
    Text(Rc<str>),
}

#[derive(Clone)]
struct Job {
    base: String,
    id: NodeId,
    address: Option<String>,
    text: Rc<str>,
    is_module: bool,
}

#[expect(clippy::struct_excessive_bools)]
#[derive(Default)]
pub struct Loader {
    parser: Option<Parser>,
    is_parsed: bool,
    is_closed: bool,
    has_told_content: bool,
    has_told_load: bool,
    has_drawn: bool,
    has_found_all: bool,
    writing: u8,
    blocked: Option<Job>,
    deferred: VecDeque<Job>,
    in_order: VecDeque<Job>,
    soon: Vec<Job>,
    imports: Vec<(String, String, ObjectRef)>,
    sources: BTreeMap<String, Source>,
    requests: BTreeMap<String, Vec<String>>,
    map: BTreeMap<String, String>,
    wanted: Vec<String>,
    pub loads: Vec<(NodeId, String)>,
    inline_count: usize,
}

impl Loader {
    pub const fn has_drawn(&self) -> bool {
        self.has_drawn
    }

    pub fn nodes(&self) -> impl Iterator<Item = NodeId> {
        let jobs = self.deferred.iter().chain(&self.in_order);
        let jobs = jobs.chain(&self.soon).chain(&self.blocked);
        jobs.map(|job| job.id)
            .chain(self.loads.iter().map(|(id, _)| *id))
    }

    pub fn values(&self) -> impl Iterator<Item = Value> {
        let imports = self.imports.iter();
        imports.map(|(_, _, promise)| Value::Object(*promise))
    }

    fn ask(&mut self, address: &str) {
        if self.sources.contains_key(address) {
            return;
        }
        let source = if let Some(data) = address.strip_prefix("data:") {
            crate::page::data_of(data).map_or(Source::Missing, |data| {
                Source::Text(Rc::from(String::from_utf8_lossy(&data)))
            })
        } else {
            self.wanted.push(address.into());
            Source::Asked
        };
        self.sources.insert(address.into(), source);
    }

    fn resolve(&self, request: &str, from: &str) -> Option<String> {
        if let Some(mapped) = self.map.get(request) {
            return Some(mapped.clone());
        }
        let folder = self
            .map
            .iter()
            .filter(|(name, _)| name.ends_with('/') && request.starts_with(name.as_str()))
            .max_by_key(|(name, _)| name.len());
        if let Some((name, mapped)) = folder {
            let rest = request.get(name.len()..).unwrap_or_default();
            return Some(format!("{mapped}{rest}"));
        }
        let is_relative = ["./", "../", "/"]
            .iter()
            .any(|start| request.starts_with(start));
        let is_whole = request.contains("://") || request.starts_with("data:");
        let from = from.split('#').next().unwrap_or_default();
        (is_relative || is_whole).then(|| join(from, request))?
    }
}

fn is_plain_kind(kind: &str) -> bool {
    matches!(
        kind,
        "" | "text/javascript"
            | "application/javascript"
            | "application/x-javascript"
            | "application/x-ecmascript"
            | "text/ecmascript"
            | "application/ecmascript"
            | "text/jscript"
            | "text/livescript"
            | "text/x-javascript"
            | "text/x-ecmascript"
            | "text/javascript1.0"
            | "text/javascript1.1"
            | "text/javascript1.2"
            | "text/javascript1.3"
            | "text/javascript1.4"
            | "text/javascript1.5"
    )
}

fn is_for_another_event(element: &Element) -> bool {
    let (Some(target), Some(event)) = (element.attribute("for"), element.attribute("event")) else {
        return false;
    };
    let event = event.trim().to_ascii_lowercase();
    !target.trim().eq_ignore_ascii_case("window") || event != "onload" && event != "onload()"
}

fn script_kind(element: &Element) -> String {
    let kind = match (element.attribute("type"), element.attribute("language")) {
        (Some(kind), _) if !kind.is_empty() && kind.trim().is_empty() => "none".into(),
        (Some(kind), _) => String::from(kind),
        (None, Some(language)) if !language.is_empty() => format!("text/{language}"),
        _ => String::new(),
    };
    kind.trim().to_ascii_lowercase()
}

#[must_use]
pub fn has_scripts(document: &Document) -> bool {
    document.descendants(Document::ROOT).any(|id| {
        document.element(id).is_some_and(|element| {
            let is_script = &*element.name == "script"
                && matches!(script_kind(element).as_str(), kind if is_plain_kind(kind) || kind == "module");
            is_script
                || element.attributes.iter().any(|held| {
                    held.name.len() > 2 && held.name.starts_with("on")
                        || &*held.name == "href"
                            && held
                                .value
                                .trim_start()
                                .get(..11)
                                .is_some_and(|start| start.eq_ignore_ascii_case("javascript:"))
                })
        })
    })
}

fn is_disconnected(engine: &mut Engine, id: NodeId) -> bool {
    !nodes::is_connected(document(engine), id)
}

fn prepare(engine: &mut Engine, id: NodeId, is_parsed: bool) -> Done<()> {
    let world = world(engine);
    if world.done_scripts.contains(&id) {
        return Ok(());
    }
    let Some(element) = world.page.document.element(id).cloned() else {
        return Ok(());
    };
    let text = world.page.document.text(id);
    let source = element.attribute("src").map(String::from);
    let source = source.or_else(|| {
        let is_drawing = element.space == Space::Svg;
        is_drawing.then(|| element.attribute("href").map(String::from))?
    });
    if source.is_none() && text.is_empty() {
        return Ok(());
    }
    let kind = script_kind(&element);
    let is_module = kind == "module";
    if kind == "importmap" {
        world.done_scripts.insert(id);
        return add_map(engine, &text);
    }
    if !is_module && !is_plain_kind(&kind) {
        return Ok(());
    }
    world.done_scripts.insert(id);
    if !is_module && (element.attribute("nomodule").is_some() || is_for_another_event(&element)) {
        return Ok(());
    }
    let address = match source {
        Some(source) => {
            if let Some(address) = join(&world.page.address, &source).filter(|_| !source.is_empty())
            {
                Some(address)
            } else {
                timers::later(engine, id, "error");
                return Ok(());
            }
        }
        None => None,
    };
    let job = Job {
        id,
        text: Rc::from(text),
        is_module,
        base: world.page.address.clone(),
        address,
    };
    let loader = &mut world.loader;
    if let Some(address) = &job.address {
        loader.ask(address);
    }
    let is_async = element.attribute("async").is_some();
    let is_ordered = world.ordered_scripts.contains(&id);
    if !is_module && job.address.is_none() {
        if is_parsed && world.page.is_waiting_for_sheets() {
            world.loader.blocked = Some(job);
            return Ok(());
        }
        return run_job(engine, &job);
    }
    if is_async || !is_parsed && !is_ordered {
        loader.soon.push(job);
    } else if !is_parsed {
        loader.in_order.push_back(job);
    } else if is_module || element.attribute("defer").is_some() {
        loader.deferred.push_back(job);
    } else {
        loader.blocked = Some(job);
    }
    Ok(())
}

fn add_map(engine: &mut Engine, text: &str) -> Done<()> {
    let json = engine.heap.atoms.intern("JSON");
    let json = engine.get(Value::Object(engine.global), json)?;
    let text = string(engine, text);
    let map = match engine.invoke(json, "parse", &[text]) {
        Ok(map) => map,
        Err(thrown) => return report(engine, thrown),
    };
    let imports = super::option(engine, map, "imports")?;
    let Value::Object(imports) = imports else {
        return Ok(());
    };
    let base = page(engine).address.clone();
    for name in engine.own_keys(imports)? {
        let target = engine.get(Value::Object(imports), name)?;
        let name = engine.heap.atoms.letters(name).text();
        let target = super::text_of(engine, target)?;
        if let Some(target) = join(&base, &target) {
            world(engine).loader.map.insert(name, target);
        }
    }
    Ok(())
}

fn is_ready(engine: &mut Engine, job: &Job) -> bool {
    let loader = &mut world(engine).loader;
    let (from, text) = match &job.address {
        Some(address) => match loader.sources.get(address) {
            Some(Source::Asked) => return false,
            Some(Source::Text(text)) => (address.clone(), Rc::clone(text)),
            _ => return true,
        },
        None => (job.base.clone(), Rc::clone(&job.text)),
    };
    !job.is_module || has_all(engine, &from, &text)
}

fn has_all(engine: &mut Engine, from: &str, text: &Rc<str>) -> bool {
    let mut waiting = Vec::from([(String::from(from), Rc::clone(text))]);
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut has_all = true;
    while let Some((from, text)) = waiting.pop() {
        let known = world(engine).loader.requests.get(&from).cloned();
        let requests = known.unwrap_or_else(|| {
            let found = engine.requests_of(&text);
            let loader = &mut world(engine).loader;
            if loader.sources.contains_key(&from) {
                loader.requests.insert(from.clone(), found.clone());
            }
            found
        });
        let loader = &mut world(engine).loader;
        for request in requests {
            let Some(address) = loader.resolve(&request, &from) else {
                continue;
            };
            if !seen.insert(address.clone()) {
                continue;
            }
            loader.ask(&address);
            match loader.sources.get(&address) {
                Some(Source::Asked) => has_all = false,
                Some(Source::Text(text)) => waiting.push((address, Rc::clone(text))),
                _ => {}
            }
        }
    }
    has_all
}

fn load_module(engine: &mut Engine, request: &str, from: &str) -> Option<(String, String)> {
    let loader = &world(engine).loader;
    let address = loader.resolve(request, from)?;
    match loader.sources.get(&address)? {
        Source::Text(text) => Some((address, String::from(&**text))),
        _ => None,
    }
}

fn wait_module(engine: &mut Engine, request: &str, from: &str, promise: ObjectRef) -> bool {
    let from = if from.contains("://") {
        String::from(from)
    } else {
        page(engine).address.clone()
    };
    let loader = &mut world(engine).loader;
    let Some(address) = loader.resolve(request, &from) else {
        return false;
    };
    loader.ask(&address);
    loader.imports.push((address, from, promise));
    true
}

fn run_job(engine: &mut Engine, job: &Job) -> Done<()> {
    let base = &job.base;
    let loader = &mut world(engine).loader;
    let (address, text) = if let Some(address) = &job.address {
        if let Some(Source::Text(text)) = loader.sources.get(address) {
            (address.clone(), Rc::clone(text))
        } else {
            events::fire_at(engine, job.id, "error", false)?;
            return finish_task(engine);
        }
    } else {
        loader.inline_count += 1;
        let place = loader.inline_count;
        (format!("{base}#{place}"), Rc::clone(&job.text))
    };
    let world = world(engine);
    let before = world.current_script;
    world.current_script = (!job.is_module).then_some(job.id);
    let kept = engine.heap.kept.len();
    let result = if job.is_module {
        run_module(engine, job, &address, &text)
    } else {
        engine.script(&address, &text).map(drop)
    };
    engine.heap.kept.truncate(kept);
    if let Err(thrown) = result {
        report(engine, thrown)?;
    }
    super::world(engine).current_script = before;
    if before.is_none() {
        finish_task(engine)?;
    }
    if job.address.is_some() {
        events::fire_at(engine, job.id, "load", false)?;
        finish_task(engine)?;
    }
    Ok(())
}

fn run_module(engine: &mut Engine, job: &Job, address: &str, text: &str) -> Done<()> {
    let place = if job.address.is_some() {
        engine.module(address, address)?
    } else {
        engine.add_module(address, text)?
    };
    engine.run_module(place)?;
    Ok(())
}

fn take_ready(engine: &mut Engine) -> Option<Job> {
    let first = world(engine).loader.in_order.front().cloned();
    if let Some(first) = first
        && is_ready(engine, &first)
    {
        return world(engine).loader.in_order.pop_front();
    }
    for place in 0..world(engine).loader.soon.len() {
        let job = world(engine).loader.soon[place].clone();
        if is_ready(engine, &job) {
            return Some(world(engine).loader.soon.remove(place));
        }
    }
    None
}

fn finish_imports(engine: &mut Engine) -> Done<()> {
    let mut place = 0;
    while let Some((address, from, promise)) = world(engine).loader.imports.get(place).cloned() {
        let job = Job {
            id: Document::ROOT,
            address: Some(address.clone()),
            text: Rc::from(""),
            is_module: true,
            base: String::new(),
        };
        if is_ready(engine, &job) {
            world(engine).loader.imports.remove(place);
            engine.keep(&[Value::Object(promise)]);
            engine.finish_import(&address, &from, promise)?;
            finish_task(engine)?;
        } else {
            place += 1;
        }
    }
    Ok(())
}

fn advance(engine: &mut Engine) -> Option<Progress> {
    let World { page, loader, .. } = world(engine);
    let parser = loader.parser.as_mut()?;
    core::mem::swap(&mut parser.document, &mut page.document);
    let progress = parser.advance();
    core::mem::swap(&mut parser.document, &mut page.document);
    Some(progress)
}

fn parse(engine: &mut Engine) -> Done<()> {
    loop {
        let blocked = world(engine).loader.blocked.clone();
        if let Some(job) = blocked {
            if !is_ready(engine, &job) || page(engine).is_waiting_for_sheets() {
                return Ok(());
            }
            world(engine).loader.blocked = None;
            run_written(engine, |engine| run_job(engine, &job))?;
            continue;
        }
        if let Some(parser) = &mut world(engine).loader.parser {
            parser.finish_writing();
        }
        match advance(engine) {
            Some(Progress::Script(id)) => {
                page(engine).rebase();
                upgrade(engine)?;
                run_written(engine, |engine| prepare(engine, id, true))?;
            }
            Some(Progress::Finished) => {
                let world = world(engine);
                world.loader.parser = None;
                world.loader.is_parsed = true;
                world.page.rebase();
                return upgrade(engine);
            }
            Some(Progress::NeedsMore) | None => return Ok(()),
        }
    }
}

fn upgrade(engine: &mut Engine) -> Done<()> {
    super::shadows::note_new(engine);
    super::customs::seek(engine, Document::ROOT);
    super::customs::run(engine)
}

fn run_written(engine: &mut Engine, work: impl FnOnce(&mut Engine) -> Done<()>) -> Done<()> {
    world(engine).loader.writing += 1;
    let result = work(engine);
    world(engine).loader.writing -= 1;
    result
}

pub fn write(engine: &mut Engine, text: &str) -> Done<()> {
    engine.heap.count(text.len() * 2);
    let loader = &mut world(engine).loader;
    if loader.parser.is_none() {
        open_for_writing(engine);
    }
    let loader = &mut world(engine).loader;
    let is_inside = loader.writing > 0;
    if loader.writing > DEEPEST_WRITE || !is_inside && !loader.is_closed && !loader.is_parsed {
        return Ok(());
    }
    if let Some(parser) = &mut loader.parser {
        if loader.is_closed {
            parser.feed(text);
        } else {
            parser.write(text);
        }
    }
    while world(engine).loader.blocked.is_none() {
        match advance(engine) {
            Some(Progress::Script(id)) => {
                run_written(engine, |engine| prepare(engine, id, true))?;
            }
            _ => break,
        }
    }
    Ok(())
}

pub fn open_for_writing(engine: &mut Engine) {
    if world(engine).loader.parser.is_some() {
        return;
    }
    nodes::clear(engine, Document::ROOT);
    let loader = &mut world(engine).loader;
    loader.parser = Some(Parser::new(true));
    loader.is_closed = true;
}

pub fn close_writing(engine: &mut Engine) -> Done<()> {
    let loader = &mut world(engine).loader;
    if !loader.is_closed {
        return Ok(());
    }
    if let Some(parser) = &mut loader.parser {
        parser.complete();
        loader.is_closed = false;
        parse(engine)?;
    }
    Ok(())
}

fn settle(engine: &mut Engine) -> Done<()> {
    parse(engine)?;
    window::tell_faces(engine)?;
    finish_task(engine)?;
    loop {
        finish_imports(engine)?;
        if let Some(job) = take_ready(engine) {
            run_job(engine, &job)?;
            continue;
        }
        let world = world(engine);
        if !world.loader.is_parsed {
            return Ok(());
        }
        if world.ready == Ready::Loading {
            world.ready = Ready::Interactive;
            events::fire_at(engine, Document::ROOT, "readystatechange", false)?;
            finish_task(engine)?;
            continue;
        }
        if let Some(job) = world.loader.deferred.front().cloned() {
            if !is_ready(engine, &job) || page(engine).is_waiting_for_sheets() {
                return Ok(());
            }
            super::world(engine).loader.deferred.pop_front();
            run_job(engine, &job)?;
            continue;
        }
        if !world.loader.has_told_content {
            world.loader.has_told_content = true;
            events::fire_at(engine, Document::ROOT, "DOMContentLoaded", true)?;
            finish_task(engine)?;
            continue;
        }
        if world.loader.has_drawn && !world.loader.has_found_all {
            world.loader.has_found_all = true;
            world.page.drawn();
        }
        let loader = &world.loader;
        let is_busy = !loader.has_drawn
            || !loader.soon.is_empty()
            || !loader.in_order.is_empty()
            || world.page.is_waiting();
        if is_busy || loader.has_told_load {
            return Ok(());
        }
        world.loader.has_told_load = true;
        world.ready = Ready::Complete;
        events::fire_at(engine, Document::ROOT, "readystatechange", false)?;
        finish_task(engine)?;
        let window = engine.global;
        events::fire(engine, window, "load", false)?;
        finish_task(engine)?;
        let event = events::new(
            engine,
            Sort::PageTransitionEvent,
            "pageshow",
            (false, false),
            &[],
        );
        events::dispatch(engine, window, event)?;
        finish_task(engine)?;
    }
}

pub fn added(engine: &mut Engine, parent: NodeId, new: &[NodeId]) -> Done<()> {
    if is_disconnected(engine, parent) {
        return Ok(());
    }
    super::customs::joined(engine, new);
    let world = world(engine);
    let held = &world.page.document;
    let mut scripts = Vec::new();
    let mut others = Vec::new();
    for id in new {
        for at in core::iter::once(*id).chain(held.deep(*id)) {
            let Some(element) = held.element(at) else {
                continue;
            };
            match &*element.name {
                "script" if !world.done_scripts.contains(&at) => scripts.push(at),
                "link" => others.push(at),
                _ => {}
            }
        }
    }
    let is_script = held
        .element(parent)
        .is_some_and(|element| &*element.name == "script");
    if is_script && !world.done_scripts.contains(&parent) && world.loader.is_parsed {
        scripts.push(parent);
    }
    for id in others {
        expect_load(engine, id);
    }
    for id in scripts {
        if !is_disconnected(engine, id) {
            prepare(engine, id, false)?;
        }
    }
    Ok(())
}

fn expect_load(engine: &mut Engine, id: NodeId) {
    let page = page(engine);
    let Some(element) = page.document.element(id) else {
        return;
    };
    let address = if element.is("img") {
        page.ask_for(id)
    } else {
        sheet_address(page, id).inspect(|address| page.ask_sheet(address))
    };
    let Some(address) = address else {
        return;
    };
    if let Some(is_there) = page.state_of(&address) {
        timers::later(engine, id, if is_there { "load" } else { "error" });
    } else {
        let loads = &mut world(engine).loader.loads;
        loads.retain(|(known, _)| *known != id);
        loads.push((id, address));
    }
}

fn sheet_address(page: &Page, id: NodeId) -> Option<String> {
    let element = page.document.element(id)?;
    let rel = element.attribute("rel").unwrap_or_default();
    let is_early = element.is("link")
        && rel.eq_ignore_ascii_case("preload")
        && element.attribute("as") == Some("style");
    if !is_early && !crate::page::is_sheet(element) {
        return None;
    }
    join(&page.address, element.attribute("href")?)
}

pub fn attribute_changed(engine: &mut Engine, id: NodeId, name: &str, is_same: bool) -> Done<()> {
    let Some(element) = document(engine).element(id) else {
        return Ok(());
    };
    let is_picture = element.is("img") && matches!(name, "src" | "srcset");
    let is_sheet = element.is("link") && matches!(name, "href" | "rel" | "as");
    let is_script = &*element.name == "script" && name == "src";
    if is_picture
        && element
            .attribute("src")
            .is_some_and(|source| !source.is_empty())
        || is_sheet && !is_same && !is_disconnected(engine, id)
    {
        expect_load(engine, id);
    } else if is_script && !is_disconnected(engine, id) {
        prepare(engine, id, false)?;
    }
    Ok(())
}

pub fn has_scrolled(engine: &mut Engine, holder: Option<NodeId>) {
    let scrolled = &mut world(engine).scrolled;
    if !scrolled.contains(&holder) {
        scrolled.push(holder);
    }
}

fn tell_scrolls(engine: &mut Engine) -> Done<()> {
    for holder in core::mem::take(&mut world(engine).scrolled) {
        let id = holder.unwrap_or(Document::ROOT);
        for name in ["scroll", "scrollend"] {
            events::fire_at(engine, id, name, holder.is_none())?;
            finish_task(engine)?;
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug)]
pub struct Start<'a> {
    pub address: &'a str,
    pub language: &'a str,
    pub now: f64,
    pub zone: f64,
    pub seed: u64,
    pub secret: [u32; 8],
    pub cookies: &'a str,
    pub stored: [&'a [u8]; 2],
    pub most_bytes: usize,
    pub most_steps: u64,
}

pub struct Stage {
    engine: Engine,
    is_over: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touching {
    Starts,
    Moves,
    Ends,
    Breaks,
}

fn furnish(engine: &mut Engine) {
    let prototypes = classes::prepare(engine);
    world(engine).prototypes = prototypes;
    collections::prepare(engine);
    for sort in [
        Sort::HTMLElement,
        Sort::SVGElement,
        Sort::MathMLElement,
        Sort::Document,
        Sort::Window,
    ] {
        let prototype = world(engine).prototype(sort);
        events::add_handlers(engine, prototype, sort == Sort::Window);
    }
    let media = world(engine).prototype(Sort::MediaQueryList);
    events::add_handler(engine, media, "change");
    let ready = world(engine).prototype(Sort::Document);
    events::add_handler(engine, ready, "readystatechange");
    events::add_handler(engine, ready, "visibilitychange");
    for (sort, names) in [
        (
            Sort::XMLHttpRequestEventTarget,
            "loadstart progress abort error load timeout loadend",
        ),
        (Sort::XMLHttpRequest, "readystatechange"),
        (
            Sort::FileReader,
            "loadstart progress load abort error loadend",
        ),
        (Sort::MessagePort, "message messageerror close"),
    ] {
        let prototype = world(engine).prototype(sort);
        for name in names.split(' ') {
            events::add_handler(engine, prototype, name);
        }
    }
    window::prepare(engine);
    let named = super::named(engine, Sort::Window, Vec::new());
    let above = world(engine).prototype(Sort::EventTarget);
    let window = world(engine).prototype(Sort::Window);
    let global = engine.global;
    engine.set_prototype(named, Some(above)).ok();
    engine.set_prototype(window, Some(named)).ok();
    engine.set_prototype(global, Some(window)).ok();
    super::shadows::prepare(engine);
    engine.run_errands = Some(super::customs::run);
    engine.naming = Some(names::NAMING);
    engine.load_module = Some(load_module);
    engine.wait_module = Some(wait_module);
    engine.clock = |engine| {
        let world = engine
            .host
            .as_deref()
            .and_then(|host| (host as &dyn core::any::Any).downcast_ref::<World>());
        world.map_or(0.0, |world| {
            let used = world.steps.saturating_sub(engine.steps_left());
            world.now + choscormobile_math::floor(numbers::from_u64(used) / STEPS_IN_A_MILLISECOND)
        })
    };
}

impl Stage {
    #[must_use]
    pub fn new(text: &str, blank: Page, start: Start<'_>) -> Self {
        let Start { address, now, .. } = start;
        let mut engine = Engine::new(start.most_bytes);
        engine.zone = start.zone;
        engine.language = start.language.into();
        engine.seed = start.seed | 1;
        engine.heap.atoms.is_pinning = true;
        let keys = (0..KEYS).map(|_| engine.heap.atoms.symbol(Letters::of(""), true));
        let keys = keys.collect();
        let mut parser = Parser::new(true);
        parser.feed(text);
        parser.complete();
        let loader = Loader {
            parser: Some(parser),
            ..Loader::default()
        };
        let world = World {
            page: blank,
            address: address.into(),
            scroll: (0.0, 0.0),
            scrolls: Scrolls::new(),
            actions: Vec::new(),
            ready: Ready::Loading,
            now,
            started: now,
            logs: Vec::new(),
            language: start.language.into(),
            wrappers: Vec::new(),
            prototypes: Vec::new(),
            keys,
            lists: BTreeMap::new(),
            found: BTreeMap::new(),
            names: None,
            places: None,
            timers: Vec::new(),
            last_timer: 0,
            timer_depth: 0,
            tasks: VecDeque::new(),
            loader,
            done_scripts: BTreeSet::new(),
            made_scripts: BTreeSet::new(),
            ordered_scripts: BTreeSet::new(),
            pages: BTreeSet::new(),
            nothing: Element {
                space: Space::Html,
                name: Rc::from(""),
                attributes: Vec::new(),
                contents: None,
                shadow: None,
            },
            current_script: None,
            observers: Vec::new(),
            sights: Vec::new(),
            watched: None,
            loads: Vec::new(),
            last_load: 0,
            secrets: Secrets::new(start.secret),
            media: Vec::new(),
            timings: Vec::new(),
            clocks: Vec::new(),
            face_waits: Vec::new(),
            selection: None,
            customs: super::customs::Customs::default(),
            slots: super::shadows::Slots::default(),
            relatives: BTreeMap::new(),
            far_ports: BTreeMap::new(),
            silenced: BTreeSet::new(),
            boards: BTreeMap::new(),
            tracks: BTreeMap::new(),
            dyes: BTreeMap::new(),
            picked: BTreeMap::new(),
            typed: None,
            touched: None,
            scrolled: Vec::new(),
            hears_touch: false,
            is_reporting: false,
            event: Value::Undefined,
            name: String::new(),
            entries: Vec::from([(address.into(), Value::Null)]),
            entry: 0,
            storage: start.stored.map(window::unpacked),
            has_stored: [false; 2],
            cookies: start
                .cookies
                .split("; ")
                .filter(|cookie| !cookie.is_empty())
                .map(String::from)
                .collect(),
            seen: Vec::new(),
            bytes: 0,
            steps: 0,
            most_steps: start.most_steps,
        };
        engine.host = Some(Box::new(world));
        furnish(&mut engine);
        engine.heap.atoms.is_pinning = false;
        engine.heap.kept.clear();
        Self {
            engine,
            is_over: false,
        }
    }

    pub fn swap(&mut self, page: &mut Page, scroll: &mut Point, scrolls: &mut Scrolls) {
        let world = world(&mut self.engine);
        core::mem::swap(&mut world.page, page);
        core::mem::swap(&mut world.scroll, scroll);
        core::mem::swap(&mut world.scrolls, scrolls);
    }

    fn act<T>(&mut self, now: f64, work: impl FnOnce(&mut Engine) -> Done<T>) -> Option<T> {
        if self.is_over {
            return None;
        }
        let engine = &mut self.engine;
        let world = world(engine);
        world.now = world.now.max(now);
        world.steps = world.most_steps;
        let steps = world.steps;
        engine.allow(steps);
        let result = work(engine).and_then(|result| {
            finish_task(engine)?;
            Ok(result)
        });
        window::keep_stored(engine);
        let spent = (engine.clock)(engine);
        super::world(engine).now = spent;
        engine.heap.kept.clear();
        match result {
            Ok(result) => Some(result),
            Err(Thrown::Stop(stop)) => {
                self.is_over = true;
                let world = super::world(engine);
                let text = format!("The page's scripts were stopped: {stop:?}");
                world.logs.push(text);
                world.timers.clear();
                world.sights.clear();
                world.loads.clear();
                world.tasks.clear();
                finish_without_scripts(engine);
                None
            }
            Err(thrown) => {
                let text = engine.explain(thrown);
                super::world(engine).logs.push(text);
                None
            }
        }
    }

    pub fn proceed(&mut self, now: f64) {
        self.act(now, settle);
    }

    pub fn has_drawn(&mut self, now: f64) {
        if !world(&mut self.engine).loader.has_drawn {
            world(&mut self.engine).loader.has_drawn = true;
            self.act(now, settle);
        }
    }

    pub fn give(&mut self, kind: Kind, address: &str, data: Option<&[u8]>, now: f64) {
        if kind == Kind::Script {
            let source = data.map_or(Source::Missing, |data| {
                Source::Text(Rc::from(String::from_utf8_lossy(data)))
            });
            let loader = &mut world(&mut self.engine).loader;
            loader.sources.insert(address.into(), source);
        }
        let is_there = data.is_some();
        self.act(now, |engine| {
            if matches!(kind, Kind::Picture | Kind::Sheet) {
                tell_loaded(engine, address, is_there)?;
            }
            settle(engine)
        });
    }

    pub fn answered(&mut self, id: u32, cookies: &str, answer: Option<Answer>, now: f64) {
        let known = cookies.split("; ").filter(|cookie| !cookie.is_empty());
        world(&mut self.engine).cookies = known.map(String::from).collect();
        self.act(now, |engine| {
            super::loads::answered(engine, id, answer)?;
            finish_task(engine)?;
            settle(engine)
        });
    }

    pub fn is_complete(&mut self) -> bool {
        self.is_over || world(&mut self.engine).loader.has_told_load
    }

    pub fn frame_loaded(&mut self, frame: NodeId, now: f64) {
        self.act(now, |engine| {
            events::fire_at(engine, frame, "load", false)?;
            finish_task(engine)?;
            settle(engine)
        });
    }

    pub fn receive(&mut self, mail: &crate::family::Mail, now: f64) {
        self.act(now, |engine| super::relatives::receive(engine, mail));
    }

    pub fn watches(&mut self) -> bool {
        !self.is_over && watchers::is_waiting(&mut self.engine)
    }

    pub fn watch(&mut self, now: f64) {
        self.act(now, watchers::watch);
    }

    pub fn actions(&mut self) -> Vec<Action> {
        core::mem::take(&mut world(&mut self.engine).actions)
    }

    pub fn wanted(&mut self) -> Vec<String> {
        core::mem::take(&mut world(&mut self.engine).loader.wanted)
    }

    pub fn show_boards(&mut self) {
        world(&mut self.engine).show_boards();
    }

    pub fn logs(&mut self) -> Vec<String> {
        core::mem::take(&mut world(&mut self.engine).logs)
    }

    #[must_use]
    pub const fn is_over(&self) -> bool {
        self.is_over
    }

    pub fn wants_frame(&mut self) -> bool {
        !self.is_over
            && (timers::has_frames(&mut self.engine)
                || !world(&mut self.engine).scrolled.is_empty())
    }

    pub fn next_wake(&mut self, now: f64) -> Option<u64> {
        if self.is_over {
            return None;
        }
        let at = timers::next_time(&mut self.engine)?;
        let wait = choscormobile_math::ceil(at - now).clamp(0.0, LONGEST_WAIT);
        Some(numbers::to_usize(wait) as u64)
    }

    pub fn tick(&mut self, now: f64, is_frame: bool) {
        self.act(now, |engine| {
            timers::run_due(engine)?;
            if is_frame {
                tell_scrolls(engine)?;
                timers::run_frames(engine)?;
            }
            settle(engine)
        });
    }

    pub fn has_scrolled(&mut self, holder: Option<NodeId>) {
        has_scrolled(&mut self.engine, holder);
    }

    pub fn resized(&mut self, now: f64) {
        self.act(now, |engine| {
            window::media_changed(engine)?;
            let window = engine.global;
            events::fire(engine, window, "resize", false)?;
            Ok(())
        });
    }

    pub fn touch(&mut self, touching: Touching, point: Point, start: Point, now: f64) -> bool {
        if !world(&mut self.engine).hears_touch {
            return true;
        }
        let result = self.act(now, |engine| tell_touch(engine, touching, point, start));
        result.unwrap_or(true)
    }

    pub fn click(&mut self, id: NodeId, point: Point, now: f64) -> bool {
        let result = self.act(now, |engine| tell_click(engine, id, point));
        result.unwrap_or(true)
    }

    pub fn focus(&mut self, id: Option<NodeId>, now: f64) {
        self.act(now, |engine| elements::set_focus(engine, id));
    }

    pub fn changed(&mut self, id: NodeId, text: Option<&str>, now: f64) {
        self.act(now, |engine| {
            let Value::Object(target) = wrap(engine, id) else {
                return Ok(());
            };
            let Some(text) = text else {
                events::fire(engine, target, "input", true)?;
                events::fire(engine, target, "change", true)?;
                return Ok(());
            };
            key(engine, target, "keydown", ("Unidentified", 229.0))?;
            page(engine).write(id, text);
            let end = text.encode_utf16().count();
            world(engine).picked.insert(id, (end, end));
            let kind = string(engine, "insertText");
            let last = text.chars().next_back().map(String::from);
            let data = super::maybe_string(engine, last.as_deref());
            let given = [("inputType", kind), ("data", data)];
            let event = events::new(engine, Sort::InputEvent, "input", (true, false), &given);
            events::dispatch(engine, target, event)?;
            key(engine, target, "keyup", ("Unidentified", 229.0))?;
            Ok(())
        });
    }

    pub fn enter(&mut self, id: NodeId, now: f64) -> bool {
        let result = self.act(now, |engine| {
            let Value::Object(target) = wrap(engine, id) else {
                return Ok(true);
            };
            let goes_on = key(engine, target, "keydown", ("Enter", 13.0))?
                && key(engine, target, "keypress", ("Enter", 13.0))?;
            key(engine, target, "keyup", ("Enter", 13.0))?;
            Ok(goes_on)
        });
        result.unwrap_or(true)
    }

    pub fn submit(&mut self, form: NodeId, button: NodeId, now: f64) {
        self.act(now, |engine| super::forms::submit(engine, form, button));
    }

    pub fn run(&mut self, source: &str, now: f64) -> Option<String> {
        self.act(now, |engine| {
            let value = engine.script("test", source)?;
            super::text_of(engine, value)
        })
    }

    pub fn move_inside(&mut self, address: &str) {
        window::move_inside(&mut self.engine, address);
    }

    pub fn travelled(&mut self, by: i32) {
        window::travelled(&mut self.engine, by);
    }
}

fn finish_without_scripts(engine: &mut Engine) {
    while let Some(progress) = advance(engine) {
        if progress == Progress::Finished {
            break;
        }
        if progress == Progress::NeedsMore {
            let Some(parser) = &mut world(engine).loader.parser else {
                break;
            };
            parser.finish_writing();
            parser.complete();
        }
    }
    world(engine).loader = Loader::default();
}

fn tell_loaded(engine: &mut Engine, address: &str, is_there: bool) -> Done<()> {
    let World { page, loader, .. } = world(engine);
    let mut found: Vec<NodeId> = Vec::new();
    loader.loads.retain(|(id, known)| {
        let is_it = known == address;
        if is_it {
            found.push(*id);
        }
        !is_it
    });
    for id in page.document.descendants(Document::ROOT) {
        let Some(element) = page.document.element(id) else {
            continue;
        };
        let source = if element.is("img") {
            page.source_of(id)
        } else if element.is("link") {
            sheet_address(page, id)
        } else {
            None
        };
        if source.is_some_and(|source| source == address) && !found.contains(&id) {
            found.push(id);
        }
    }
    let name = if is_there { "load" } else { "error" };
    for id in found {
        events::fire_at(engine, id, name, false)?;
        finish_task(engine)?;
    }
    Ok(())
}

fn key(engine: &mut Engine, target: ObjectRef, name: &str, (key, code): (&str, f64)) -> Done<bool> {
    let word = string(engine, key);
    let code = Value::Number(code);
    let given = [
        ("key", word),
        (
            "code",
            if key == "Enter" {
                word
            } else {
                string(engine, "")
            },
        ),
        ("keyCode", code),
        ("view", Value::Object(engine.global)),
    ];
    let event = events::new(engine, Sort::KeyboardEvent, name, (true, true), &given);
    events::dispatch(engine, target, event)
}

#[expect(clippy::unnecessary_wraps)]
fn mouse(
    engine: &mut Engine,
    target: ObjectRef,
    (sort, name): (Sort, &str),
    point: Point,
    presses: bool,
) -> Done<ObjectRef> {
    let kind = string(engine, "touch");
    let given = [
        ("clientX", number(point.0)),
        ("clientY", number(point.1)),
        ("screenX", number(point.0)),
        ("screenY", number(point.1)),
        ("view", Value::Object(engine.global)),
        ("buttons", Value::Number(if presses { 1.0 } else { 0.0 })),
        ("detail", Value::Number(1.0)),
        ("pointerId", Value::Number(1.0)),
        ("pointerType", kind),
        ("isPrimary", Value::Bool(true)),
    ];
    let event = events::new(engine, sort, name, (true, true), &given);
    engine.keep(&[Value::Object(target)]);
    Ok(event)
}

fn tell_touch(engine: &mut Engine, touching: Touching, point: Point, start: Point) -> Done<bool> {
    if touching == Touching::Starts {
        let found = places::event_target(engine, start);
        world(engine).touched = found.map(|(id, _)| id);
    }
    let Some(id) = world(engine).touched else {
        return Ok(true);
    };
    if matches!(touching, Touching::Ends | Touching::Breaks) {
        world(engine).touched = None;
    }
    let Value::Object(target) = wrap(engine, id) else {
        return Ok(true);
    };
    let (pointer, name) = match touching {
        Touching::Starts => ("pointerdown", "touchstart"),
        Touching::Moves => ("pointermove", "touchmove"),
        Touching::Ends => ("pointerup", "touchend"),
        Touching::Breaks => ("pointercancel", "touchcancel"),
    };
    let is_down = matches!(touching, Touching::Starts | Touching::Moves);
    let event = mouse(
        engine,
        target,
        (Sort::PointerEvent, pointer),
        point,
        is_down,
    )?;
    events::dispatch(engine, target, event)?;
    let scroll = world(engine).scroll;
    let mut values = super::fields::read(engine, Sort::Touch, Value::Undefined)?;
    for (name, value) in [
        ("target", Value::Object(target)),
        ("clientX", number(point.0)),
        ("clientY", number(point.1)),
        ("screenX", number(point.0)),
        ("screenY", number(point.1)),
        ("pageX", number(point.0 + scroll.0)),
        ("pageY", number(point.1 + scroll.1)),
    ] {
        if let Some(place) = super::fields::place_of(Sort::Touch, name) {
            values[place] = value;
        }
    }
    let touch = Value::Object(super::held(engine, Sort::Touch, values));
    let now: &[Value] = if is_down { &[touch] } else { &[] };
    let now = Value::Object(collections::simple(engine, Sort::TouchList, now));
    let changed = Value::Object(collections::simple(engine, Sort::TouchList, &[touch]));
    let given = [
        ("touches", now),
        ("targetTouches", now),
        ("changedTouches", changed),
        ("view", Value::Object(engine.global)),
    ];
    let can_stop = touching != Touching::Breaks;
    let event = events::new(engine, Sort::TouchEvent, name, (true, can_stop), &given);
    events::dispatch(engine, target, event)
}

fn tell_click(engine: &mut Engine, id: NodeId, point: Point) -> Done<bool> {
    let page = page(engine);
    let is_disabled = page
        .document
        .element(id)
        .is_some_and(|element| page.matcher().is_disabled(id, element));
    if is_disabled {
        return Ok(false);
    }
    let target = match places::event_target(engine, point) {
        Some((found, target)) if document(engine).is_shown_within(found, id) => target,
        _ => match wrap(engine, id) {
            Value::Object(target) => target,
            _ => return Ok(true),
        },
    };
    if world(engine).hears_touch {
        for name in ["mouseover", "mousemove", "mousedown", "mouseup"] {
            let is_down = name == "mousedown";
            let event = mouse(engine, target, (Sort::MouseEvent, name), point, is_down)?;
            events::dispatch(engine, target, event)?;
            finish_task(engine)?;
        }
    }
    let event = mouse(engine, target, (Sort::PointerEvent, "click"), point, false)?;
    super::forms::click(engine, Value::Object(target), event)
}

#[must_use]
pub fn is_typed(element: &Element) -> bool {
    element.is("textarea")
        || element.is("input")
            && !matches!(
                input_kind(element).as_str(),
                "checkbox"
                    | "radio"
                    | "button"
                    | "submit"
                    | "reset"
                    | "image"
                    | "hidden"
                    | "file"
                    | "range"
                    | "color"
            )
}
