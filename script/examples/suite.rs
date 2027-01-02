use choscormobile_script::heap::Value;
use choscormobile_script::{Call, Done, Engine, Native, Thrown};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{env, fs, panic, thread};

const MOST_STEPS: u64 = 60_000_000;
const MOST_BYTES: usize = 256 << 20;
const LEFT_OUT: &[&str] = &[
    "Atomics",
    "Atomics.pause",
    "Atomics.waitAsync",
    "SharedArrayBuffer",
    "ShadowRealm",
    "Temporal",
    "cross-realm",
    "decorators",
    "explicit-resource-management",
    "immutable-arraybuffer",
    "import-attributes",
    "import-bytes",
    "import-defer",
    "import-text",
    "json-modules",
    "source-phase-imports",
    "source-phase-imports-module-source",
    "tail-call-optimization",
    "IsHTMLDDA",
    "legacy-regexp",
    "Intl.Era-monthcode",
    "iterator-sequencing",
    "joint-iteration",
    "await-dictionary",
    "error-stack-accessor",
    "iterator-chunking",
    "iterator-includes",
    "Iterator.prototype.join",
    "regexp-buffer-boundaries",
];

#[derive(Default)]
struct About {
    flags: Vec<String>,
    includes: Vec<String>,
    features: Vec<String>,
    negative: Option<(String, String)>,
}

static PRINT: Native = Native {
    name: "print",
    length: 1,
    call: print,
    makes: false,
};

static DETACH: Native = Native {
    name: "detachArrayBuffer",
    length: 1,
    call: |engine, call| {
        if let Value::Object(buffer) = engine.argument(call, 0) {
            engine.detach(buffer);
        }
        Ok(Value::Null)
    },
    makes: false,
};

static SWEEP: Native = Native {
    name: "gc",
    length: 0,
    call: |engine, _| {
        engine.sweep();
        Ok(Value::Undefined)
    },
    makes: false,
};

static SCRIPT: Native = Native {
    name: "evalScript",
    length: 1,
    call: |engine, call| {
        let source = engine.argument(call, 0);
        let source = engine.letters(source)?.text();
        engine.script("evalScript", &source)
    },
    makes: false,
};

struct Host {
    printed: Vec<String>,
}

fn print(engine: &mut Engine, call: &Call) -> Done<Value> {
    let value = engine.argument(call, 0);
    let text = engine.letters(value)?.text();
    if let Some(host) = engine
        .host
        .as_mut()
        .and_then(|host| host.downcast_mut::<Host>())
    {
        host.printed.push(text);
    }
    Ok(Value::Undefined)
}

fn list(text: &str, name: &str) -> Vec<String> {
    let Some(start) = text.find(&format!("\n{name}:")) else {
        return Vec::new();
    };
    let rest = &text[start + name.len() + 2..];
    let first = rest.lines().next().unwrap_or("");
    if let Some(inside) = first.trim().strip_prefix('[') {
        let inside = match inside.split_once(']') {
            Some((inside, _)) => inside,
            None => rest.split_once(']').map_or("", |(inside, _)| inside),
        };
        return inside
            .trim_start_matches([' ', '['])
            .split(',')
            .map(|name| name.trim().to_owned())
            .filter(|name| !name.is_empty())
            .collect();
    }
    rest.lines()
        .skip(1)
        .map_while(|line| line.trim_start().strip_prefix("- "))
        .map(|name| name.trim().to_owned())
        .collect()
}

fn about(source: &str) -> About {
    let text = source
        .split_once("/*---")
        .and_then(|(_, rest)| rest.split_once("---*/"))
        .map_or("", |(text, _)| text);
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let field = |name: &str| {
        let line = text
            .lines()
            .find_map(|line| line.trim_start().strip_prefix(name));
        line.map(|value| value.trim().to_owned())
    };
    let negative = text.contains("\nnegative:").then(|| {
        (
            field("phase:").unwrap_or_default(),
            field("type:").unwrap_or_default(),
        )
    });
    About {
        flags: list(&text, "flags"),
        includes: list(&text, "includes"),
        features: list(&text, "features"),
        negative,
    }
}

fn load(_: &mut Engine, request: &str, from: &str) -> Option<(String, String)> {
    let path = Path::new(from).parent()?.join(request);
    let mut whole = PathBuf::new();
    for part in path.components() {
        match part {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                whole.pop();
            }
            part => whole.push(part),
        }
    }
    let source = fs::read_to_string(&whole).ok()?;
    Some((whole.to_string_lossy().into_owned(), source))
}

fn prepare(root: &Path, about: &About) -> Result<Engine, String> {
    let mut engine = Engine::new(MOST_BYTES);
    engine.allow(MOST_STEPS);
    engine.clock = || {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        now.map_or(0.0, |now| now.as_millis() as f64)
    };
    engine.load_module = Some(load);
    engine.host = Some(Box::new(Host {
        printed: Vec::new(),
    }));
    let print = Value::Object(engine.native(&PRINT, &[]));
    engine.add_global("print", print);
    let tools = engine.new_object();
    engine.add_global("$262", Value::Object(tools));
    for native in [&DETACH, &SWEEP, &SCRIPT] {
        let function = Value::Object(engine.native(native, &[]));
        let _ = engine.put(tools, native.name, function);
    }
    let global = Value::Object(engine.global);
    let _ = engine.put(tools, "global", global);
    if about.flags.iter().any(|flag| flag == "raw") {
        return Ok(engine);
    }
    let mut files = vec!["assert.js".to_owned(), "sta.js".to_owned()];
    if about.flags.iter().any(|flag| flag == "async") {
        files.push("doneprintHandle.js".to_owned());
    }
    files.extend(about.includes.iter().cloned());
    for file in files {
        let source = fs::read_to_string(root.join("harness").join(&file))
            .map_err(|error| format!("{file}: {error}"))?;
        if let Err(thrown) = engine.script(&file, &source) {
            return Err(format!("{file}: {}", engine.explain(thrown)));
        }
    }
    Ok(engine)
}

fn attempt(root: &Path, path: &Path, source: &str, about: &About) -> Result<(), String> {
    let mut engine = prepare(root, about)?;
    let name = path.to_string_lossy();
    let is_module = about.flags.iter().any(|flag| flag == "module");
    let result = if is_module {
        run_module(&mut engine, &name, source)
    } else {
        engine.script(&name, source).map(|_| ())
    };
    let result = result.and_then(|()| engine.run_jobs());
    if let Some((_, wanted)) = &about.negative {
        return match result {
            Ok(()) => Err(format!("expected {wanted}")),
            Err(thrown) => {
                let text = engine.explain(thrown);
                if text.starts_with(wanted.as_str()) {
                    Ok(())
                } else {
                    Err(format!("expected {wanted}, got {text}"))
                }
            }
        };
    }
    if let Err(thrown) = result {
        return Err(engine.explain(thrown));
    }
    if about.flags.iter().any(|flag| flag == "async") {
        let host = engine
            .host
            .as_ref()
            .and_then(|host| host.downcast_ref::<Host>());
        let printed = host.map(|host| host.printed.join("\n")).unwrap_or_default();
        if printed != "Test262:AsyncTestComplete" {
            return Err(format!("printed {printed:?}"));
        }
    }
    Ok(())
}

fn run_module(engine: &mut Engine, name: &str, source: &str) -> Done<()> {
    let place = engine.add_module(name, source)?;
    let promise = engine.run_module(place)?;
    engine.run_jobs()?;
    match engine.broken_reason(promise) {
        Some(reason) => Err(Thrown::Value(reason)),
        None => Ok(()),
    }
}

fn test(root: &Path, path: &Path) -> Option<Result<(), String>> {
    let source = fs::read_to_string(path).ok()?;
    let about = about(&source);
    if about
        .features
        .iter()
        .any(|name| LEFT_OUT.contains(&name.as_str()))
        || about.flags.iter().any(|flag| flag == "CanBlockIsFalse")
    {
        return None;
    }
    let has = |name: &str| about.flags.iter().any(|flag| flag == name);
    let mut sources = Vec::new();
    if !has("onlyStrict") {
        sources.push(source.clone());
    }
    if !(has("noStrict") || has("module") || has("raw")) {
        sources.push(format!("\"use strict\";\n{source}"));
    }
    for source in sources {
        let result = panic::catch_unwind(|| attempt(root, path, &source, &about));
        match result {
            Ok(Ok(())) => {}
            Ok(Err(problem)) => return Some(Err(problem)),
            Err(panic) => {
                let text = panic
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| panic.downcast_ref::<&str>().map(|text| (*text).to_owned()));
                return Some(Err(format!("PANIC {}", text.unwrap_or_default())));
            }
        }
    }
    Some(Ok(()))
}

fn find(folder: &Path, all: &mut Vec<PathBuf>) {
    if folder.is_file() {
        all.push(folder.to_owned());
        return;
    }
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            find(&path, all);
        } else if path.extension().is_some_and(|end| end == "js")
            && !path.to_string_lossy().contains("_FIXTURE")
        {
            all.push(path);
        }
    }
}

fn main() {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let [root, report, folders @ ..] = &arguments[..] else {
        eprintln!("usage: suite TEST262 REPORT FOLDER...");
        return;
    };
    let root = Path::new(root);
    let mut all = Vec::new();
    for folder in folders {
        find(&root.join("test").join(folder), &mut all);
    }
    all.sort();
    panic::set_hook(Box::new(|_| {}));
    let next = AtomicUsize::new(0);
    let results = Mutex::new(Vec::new());
    let count = thread::available_parallelism().map_or(4, usize::from);
    thread::scope(|scope| {
        for _ in 0..count {
            let builder = thread::Builder::new().stack_size(256 << 20);
            let started = builder.spawn_scoped(scope, || {
                while let Some(path) = all.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let result = test(root, path);
                    if let Ok(mut results) = results.lock() {
                        results.push((path, result));
                    }
                }
            });
            if let Err(problem) = started {
                eprintln!("{problem}");
            }
        }
    });
    let mut results = results.into_inner().unwrap_or_default();
    results.sort_by_key(|(path, _)| *path);
    let mut folders: BTreeMap<String, [usize; 3]> = BTreeMap::new();
    let mut failures = String::new();
    for (path, result) in results {
        let short = path.strip_prefix(root.join("test")).unwrap_or(path);
        let parts: Vec<_> = short.iter().map(|part| part.to_string_lossy()).collect();
        let folder = parts[..parts.len().min(3) - 1].join("/");
        let counts = folders.entry(folder).or_default();
        match result {
            Some(Ok(())) => counts[0] += 1,
            Some(Err(problem)) => {
                counts[1] += 1;
                let problem = problem.replace('\n', " ");
                let problem: String = problem.chars().take(200).collect();
                failures += &format!("{}\t{problem}\n", short.display());
            }
            None => counts[2] += 1,
        }
    }
    let mut total = [0; 3];
    for (folder, counts) in &folders {
        for (sum, count) in total.iter_mut().zip(counts) {
            *sum += count;
        }
        let [passed, failed, left_out] = counts;
        println!("{folder:<45} {passed:>6} passed {failed:>6} failed {left_out:>6} left out");
    }
    let [passed, failed, left_out] = total;
    println!(
        "{:<45} {passed:>6} passed {failed:>6} failed {left_out:>6} left out",
        "all"
    );
    if let Err(problem) = fs::write(report, failures) {
        eprintln!("{problem}");
    }
}
