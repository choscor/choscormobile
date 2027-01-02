use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use std::{env, fs};

use choscormobile_page::tab::{Answer, Opening, Question, Tab, Wish};

const SITE: &str = "https://web-platform.test/";
const LONGEST: Duration = Duration::from_secs(10);
const REPORT: &str = "window.__done = '';
add_completion_callback((tests, status) => {
  window.__done = status.status + '\\n' + tests.map((test) =>
    test.status + '\\t' + test.name.replace(/\\s+/g, ' ') + '\\t' +
    (test.message || '').replace(/\\s+/g, ' ')).join('\\n') + '\\n';
});";

fn read(root: &Path, address: &str) -> Option<Vec<u8>> {
    let path = address.strip_prefix(SITE)?;
    let path = path.split(['?', '#']).next()?;
    if path == "resources/testharnessreport.js" {
        return Some(REPORT.into());
    }
    if let Some(script) = path
        .strip_suffix(".any.html")
        .map(|name| format!("{name}.any.js"))
    {
        return wrapped(root, &script);
    }
    if let Some(script) = path
        .strip_suffix(".window.html")
        .map(|name| format!("{name}.window.js"))
    {
        return wrapped(root, &script);
    }
    fs::read(root.join(path)).ok()
}

fn wrapped(root: &Path, script: &str) -> Option<Vec<u8>> {
    let text = fs::read_to_string(root.join(script)).ok()?;
    let mut page = String::from(
        "<!doctype html><meta charset=utf-8><script src=/resources/testharness.js></script>\
         <script src=/resources/testharnessreport.js></script><script>self.GLOBAL={isWindow(){return true},\
         isWorker(){return false},isShadowRealm(){return false}}</script>",
    );
    for line in text.lines() {
        if let Some(name) = line.strip_prefix("// META: script=") {
            page += &format!("<script src=\"{name}\"></script>");
        }
    }
    page += &format!("<div id=log></div><script src=\"/{script}\"></script>");
    Some(page.into_bytes())
}

fn answer(root: &Path, question: &Question) -> Option<Answer> {
    let place = question.address.strip_prefix(SITE)?;
    let path = place.split(['?', '#']).next()?;
    if path.ends_with(".py") {
        return None;
    }
    let file = read(root, &question.address);
    let kind = match path.rsplit('.').next().unwrap_or_default() {
        "html" | "htm" => "text/html",
        "json" => "application/json",
        "js" => "text/javascript",
        "css" => "text/css",
        "xml" => "text/xml",
        "txt" => "text/plain",
        "png" => "image/png",
        _ => "application/octet-stream",
    };
    let (status, reason) = if file.is_some() {
        (200, "OK")
    } else {
        (404, "Not Found")
    };
    let body = file.unwrap_or_default();
    Some(Answer {
        status,
        reason: reason.into(),
        address: question.address.clone(),
        kind: "basic".into(),
        was_moved: false,
        headers: vec![
            ("content-type".into(), kind.into()),
            ("content-length".into(), body.len().to_string()),
        ],
        body: if question.method == "HEAD" {
            Vec::new()
        } else {
            body
        },
    })
}

fn fulfil(root: &Path, tab: &mut Tab, wish: Wish, now: u64, documents: &mut u32) -> bool {
    let shows = env::var("SHOW").is_ok();
    match wish {
        Wish::Inside { document, wish, .. } => {
            let found = tab.at_document(document);
            found.is_some_and(|tab| fulfil(root, tab, *wish, now, documents))
        }
        Wish::Load { frame, address, .. } => {
            let Some(file) = read(root, &address) else {
                if shows {
                    println!("missing frame {address:.120}");
                }
                tab.fail_frame(frame);
                return true;
            };
            *documents += 1;
            let opening = Opening {
                address: &address,
                file: &file,
                charset: Some("utf-8"),
                now,
                unix: 1_790_000_000_000 + now,
                ..Opening::default()
            };
            tab.open_frame(frame, *documents, opening)
        }
        Wish::Ask(question) => {
            let answer = answer(root, &question);
            if answer.is_none() && shows {
                println!("unanswered {} {:.120}", question.method, question.address);
            }
            tab.answer(question.id, "", answer);
            true
        }
        Wish::Fetch { kind, address } => {
            let data = read(root, &address);
            if data.is_none() && shows {
                println!("missing {kind:?} {address:.120}");
            }
            if address.starts_with(SITE) {
                tab.trust(&address);
            }
            tab.give(kind, &address, data.as_deref());
            true
        }
        _ => false,
    }
}

fn run(root: &Path, name: &str) -> Vec<String> {
    let address = format!("{SITE}{name}");
    let Some(file) = read(root, &address) else {
        return vec!["9\tmissing\t".into()];
    };
    let start = Instant::now();
    let mut tab = Tab::open(Opening {
        address: &address,
        file: &file,
        charset: Some("utf-8"),
        size: (800, 600),
        most_bytes: 256 << 20,
        unix: 1_790_000_000_000,
        ..Opening::default()
    });
    let mut now = 0;
    let mut documents = 0;
    let shows = env::var("SHOW").is_ok();
    loop {
        tab.arrange();
        let wishes = tab.wishes();
        let mut has_given = false;
        for wish in wishes {
            has_given |= fulfil(root, &mut tab, wish, now, &mut documents);
        }
        if shows {
            for line in tab.logs() {
                println!("{line}");
            }
        }
        let done = tab.run("String(window.__done || '')").unwrap_or_default();
        if !done.is_empty() {
            return done.lines().skip(1).map(String::from).collect();
        }
        if has_given {
            continue;
        }
        let Some(wait) = tab.wakes_in() else {
            return vec!["8\tnever ends\t".into()];
        };
        if start.elapsed() > LONGEST || now > 70_000 {
            return vec!["8\ttakes too long\t".into()];
        }
        now += wait.max(1);
        tab.set_time(now);
        tab.tick();
    }
}

fn find(root: &Path, at: &Path, out: &mut Vec<String>) {
    if at.is_file() {
        let name = at
            .strip_prefix(root)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let name = name
            .replace(".any.js", ".any.html")
            .replace(".window.js", ".window.html");
        let is_page = [".html", ".htm", ".xhtml"]
            .iter()
            .any(|end| name.ends_with(end));
        let is_other = [
            "-ref.",
            "-manual",
            "/support/",
            "/resources/",
            ".tentative.",
            "-expected",
        ];
        let is_test = name.contains(".any.")
            || name.contains(".window.")
            || fs::read(at)
                .is_ok_and(|text| String::from_utf8_lossy(&text).contains("testharness.js"));
        if is_page && is_test && !is_other.iter().any(|part| name.contains(part)) {
            out.push(name);
        }
        return;
    }
    let mut all: Vec<PathBuf> = fs::read_dir(at)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .collect();
    all.sort();
    for path in all {
        find(root, &path, out);
    }
}

fn main() {
    let mut args = env::args().skip(1);
    let root = PathBuf::from(args.next().expect("the folder of Web Platform Tests"));
    let mut names = Vec::new();
    for folder in args {
        if folder.ends_with(".html") {
            names.push(folder);
            continue;
        }
        find(&root, &root.join(folder), &mut names);
    }
    if env::var("LIST").is_err()
        && let [name] = &names[..]
    {
        let results = run(&root, name);
        let good = results
            .iter()
            .filter(|line| line.starts_with("0\t"))
            .count();
        println!("{good}/{} {name}", results.len());
        for line in results.iter().filter(|line| !line.starts_with("0\t")) {
            println!("    {line:.300}");
        }
        return;
    }
    for name in names {
        println!("{name}");
    }
}
