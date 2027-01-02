use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use std::{env, fs, panic, process, thread};

use choscormobile_page::address;
use choscormobile_page::css::conditions::Surroundings;
use choscormobile_page::dom::Document;
use choscormobile_page::page::Page;
use choscormobile_ui::{Canvas, PixelRect, Point};

const SIZE: (i32, i32) = (800, 600);

fn local(root: &Path, address: &str) -> Option<Vec<u8>> {
    let path = address.strip_prefix("https://test/")?;
    let path = path.split(['?', '#']).next()?;
    fs::read(root.join(path.replace("%20", " "))).ok()
}

fn html_of(path: &str, text: String) -> String {
    if !path.ends_with(".xht") && !path.ends_with(".xhtml") {
        return text;
    }
    let text = text.replace("<![CDATA[", "").replace("]]>", "");
    let mut out = String::new();
    let mut rest = text.as_str();
    while let Some(place) = rest.find("/>") {
        let (before, after) = rest.split_at(place);
        let name: String = before
            .rsplit_once('<')
            .map(|(_, tag)| {
                tag.chars()
                    .take_while(|letter| letter.is_alphanumeric())
                    .collect()
            })
            .unwrap_or_default();
        out.push_str(before);
        let is_void = matches!(
            name.as_str(),
            "br" | "img" | "link" | "meta" | "hr" | "input" | "col" | "base" | "area" | ""
        );
        if is_void {
            out.push_str("/>");
        } else {
            out.push_str(&format!("></{name}>"));
        }
        rest = after.strip_prefix("/>").unwrap();
    }
    out + rest
}

fn draw(root: &Path, path: &str) -> Option<(Page, Canvas)> {
    let text = String::from_utf8_lossy(&fs::read(root.join(path)).ok()?).into_owned();
    let around = Surroundings {
        view: (SIZE.0 as f32, SIZE.1 as f32),
        density: 1.0,
        runs_scripts: false,
        ..Surroundings::default()
    };
    let mut page = Page::new(
        &format!("https://test/{path}"),
        &html_of(path, text),
        around,
    );
    let mut drawn = page.arrange();
    for _ in 0..6 {
        let wants = page.wants();
        if wants.is_empty() {
            break;
        }
        for (kind, address) in wants {
            let data = local(root, &address);
            page.give(kind, &address, data.as_deref());
        }
        drawn = page.arrange();
    }
    let scene = page.paint(&drawn, Point { x: 0.0, y: 0.0 });
    let mut canvas = Canvas::new(SIZE.0, SIZE.1);
    let whole = PixelRect {
        left: 0,
        top: 0,
        right: SIZE.0,
        bottom: SIZE.1,
    };
    canvas.paint(&scene, page.fonts.setter(), 1.0, whole);
    Some((page, canvas))
}

fn save(canvas: &Canvas, name: &str) {
    let mut out = format!("P6 {} {} 255\n", SIZE.0, SIZE.1).into_bytes();
    for pixel in canvas.pixels() {
        out.extend_from_slice(&pixel.to_be_bytes()[1..]);
    }
    fs::write(name, out).unwrap();
}

fn kept(path: &str, which: &str) -> String {
    let folder = env::var("KEPT").unwrap();
    format!("{folder}/{}.{which}.ppm", path.replace('/', "_"))
}

fn off(one: &Canvas, two: &Canvas) -> (usize, u8) {
    let mut count = 0;
    let mut most = 0;
    for (one, two) in one.pixels().iter().zip(two.pixels()) {
        let parts = one.to_be_bytes().into_iter().zip(two.to_be_bytes());
        let away = parts.map(|(one, two)| one.abs_diff(two)).max().unwrap_or(0);
        most = most.max(away);
        if away > 2 {
            count += 1;
        }
    }
    (count, most)
}

fn judge(root: &Path, path: &str, saves: bool) -> Option<Result<(), String>> {
    let text = String::from_utf8_lossy(&fs::read(root.join(path)).ok()?).into_owned();
    if text.contains("<script") || path.contains("-ref") || path.contains("/reference") {
        return None;
    }
    let (page, canvas) = draw(root, path)?;
    let mut matches = Vec::new();
    let mut allowed = 0;
    for id in page.document.descendants(Document::ROOT) {
        let Some(element) = page.document.element(id) else {
            continue;
        };
        if element.attribute("name") == Some("fuzzy") {
            let content = element.attribute("content").unwrap_or_default();
            allowed = content
                .rsplit(['-', ';', '='])
                .next()
                .and_then(|last| last.trim().parse().ok())
                .unwrap_or(0);
        }
        let rel = element.attribute("rel").unwrap_or_default();
        if rel == "match" || rel == "mismatch" {
            let target = element.attribute("href").unwrap_or_default();
            matches.push((rel == "match", address::join(&page.address, target)?));
        }
    }
    if matches.is_empty() {
        return None;
    }
    if saves {
        save(&canvas, &kept(path, "test"));
    }
    let mut problem = String::new();
    for (wants_same, target) in matches {
        let target = target.strip_prefix("https://test/")?;
        let Some((_, other)) = draw(root, target) else {
            problem = format!("no reference {target}");
            continue;
        };
        if saves {
            save(&other, &kept(path, "ref"));
        }
        let (count, most) = off(&canvas, &other);
        if (count <= allowed) == wants_same {
            return Some(Ok(()));
        }
        problem = format!("{count} pixels off, by {most}");
    }
    Some(Err(problem))
}

fn find(path: &Path, out: &mut Vec<PathBuf>) {
    if path.is_file() {
        out.push(path.into());
        return;
    }
    for entry in fs::read_dir(path).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            find(&path, out);
        } else if path
            .extension()
            .is_some_and(|end| matches!(end.to_str(), Some("html" | "xht" | "htm" | "xhtml")))
        {
            out.push(path);
        }
    }
}

fn main() {
    let mut args = env::args().skip(1);
    let root = PathBuf::from(args.next().expect("the folder of Web Platform Tests"));
    let mut tests = Vec::new();
    let wanted: Vec<String> = args.collect();
    for wanted in &wanted {
        find(&root.join(wanted), &mut tests);
    }
    tests.sort();
    let saves = env::var_os("KEPT").is_some();
    panic::set_hook(Box::new(|_| {}));
    let count = thread::available_parallelism().map_or(4, Into::into);
    let tests: Vec<String> = tests
        .iter()
        .map(|test| {
            test.strip_prefix(&root)
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    let mut results: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let now: Arc<Mutex<BTreeMap<usize, (String, Instant)>>> = Arc::default();
    let watched = Arc::clone(&now);
    thread::spawn(move || {
        loop {
            thread::sleep(Duration::from_secs(1));
            for (test, start) in watched.lock().unwrap().values() {
                if start.elapsed() > Duration::from_secs(8) {
                    println!("stuck: {test}");
                    process::exit(2);
                }
            }
        }
    });
    let workers: Vec<_> = (0..count)
        .map(|worker| {
            let (root, tests, now) = (root.clone(), tests.clone(), Arc::clone(&now));
            thread::Builder::new()
                .stack_size(64 << 20)
                .spawn(move || {
                    let mine = tests.iter().skip(worker).step_by(count);
                    let found = mine
                        .map(|test| {
                            now.lock()
                                .unwrap()
                                .insert(worker, (test.clone(), Instant::now()));
                            let result = panic::catch_unwind(|| judge(&root, test, saves));
                            (
                                test.clone(),
                                result.unwrap_or_else(|_| Some(Err("crashed".into()))),
                            )
                        })
                        .collect::<Vec<_>>();
                    now.lock().unwrap().remove(&worker);
                    found
                })
                .unwrap()
        })
        .collect();
    let mut lines = Vec::new();
    for worker in workers {
        for (test, result) in worker.join().unwrap() {
            let Some(result) = result else { continue };
            let folder = test.rsplit_once('/').map_or("", |(folder, _)| folder);
            let entry = results.entry(folder.into()).or_default();
            entry.1 += 1;
            match result {
                Ok(()) => entry.0 += 1,
                Err(problem) => lines.push(format!("{test}: {problem}")),
            }
        }
    }
    lines.sort();
    for line in &lines {
        println!("{line}");
    }
    let (mut good, mut all) = (0, 0);
    for (folder, (passed, whole)) in &results {
        println!("== {passed}/{whole} {folder}");
        good += passed;
        all += whole;
    }
    println!("== {good}/{all}");
    process::exit(i32::from(all == 0));
}
