use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs;
use std::path::PathBuf;

use choscormobile_page::dom::{Content, Document, Element, Space};
use choscormobile_page::html::{parse, parse_fragment};

#[path = "../tests/outline/mod.rs"]
mod outline;

use outline::{outline, parse_by_letter};

#[derive(Default)]
struct Case {
    parts: BTreeMap<String, String>,
}

impl Case {
    fn part(&self, name: &str) -> Option<&str> {
        self.parts.get(name).map(String::as_str)
    }
}

fn cases(text: &str) -> Vec<Case> {
    let mut cases: Vec<Case> = Vec::new();
    let mut part = String::new();
    for line in text.split('\n') {
        if line == "#data" && part != "#description" || line == "#description" {
            cases.push(Case::default());
        }
        let Some(case) = cases.last_mut() else {
            continue;
        };
        let names = [
            "#description",
            "#data",
            "#errors",
            "#new-errors",
            "#document-fragment",
            "#script-off",
            "#script-on",
            "#document",
        ];
        if names.contains(&line) {
            line.clone_into(&mut part);
            case.parts.insert(part.clone(), String::new());
        } else if let Some(contents) = case.parts.get_mut(&part) {
            contents.push_str(line);
            contents.push('\n');
        }
    }
    cases
}

fn run(case: &Case, has_scripts: bool) -> String {
    let data = case.part("#data").unwrap_or_default();
    let data = data.strip_suffix('\n').unwrap_or(data);
    let Some(context) = case.part("#document-fragment") else {
        let found = outline(&parse(data, has_scripts), Document::ROOT);
        let slow = outline(&parse_by_letter(data, has_scripts), Document::ROOT);
        return if slow == found {
            found
        } else {
            format!("letter by letter it differs:\n{slow}")
        };
    };
    let context = context.trim_end();
    let (space, name) = match context.split_once(' ') {
        Some(("svg", name)) => (Space::Svg, name),
        Some(("math", name)) => (Space::MathMl, name),
        _ => (Space::Html, context),
    };
    let mut document = Document::new();
    let name = document.name(name);
    let context = document.create(Content::Element(Element {
        space,
        name,
        attributes: Vec::new(),
        contents: None,
        shadow: None,
    }));
    let (document, fragment) = parse_fragment(document, context, data, (has_scripts, false));
    outline(&document, fragment)
}

fn main() -> Result<(), Box<dyn Error>> {
    let folder = env::args()
        .nth(1)
        .ok_or("name the folder with .dat files")?;
    let shows_failures = env::args().nth(2).is_some();
    let mut files: Vec<PathBuf> = fs::read_dir(folder)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<_, _>>()?;
    files.retain(|file| file.extension().is_some_and(|extension| extension == "dat"));
    files.sort();
    let (mut passed, mut total) = (0, 0);
    for file in files {
        let text = fs::read_to_string(&file)?;
        let (mut passed_here, mut total_here) = (0, 0);
        for case in cases(&text) {
            let wanted = case.part("#document").unwrap_or_default().trim_end();
            for has_scripts in [false, true] {
                let left_out = if has_scripts {
                    "#script-off"
                } else {
                    "#script-on"
                };
                if case.part(left_out).is_some() {
                    continue;
                }
                total_here += 1;
                let found = run(&case, has_scripts);
                if found.trim_end() == wanted {
                    passed_here += 1;
                } else if shows_failures {
                    let data = case.part("#data").unwrap_or_default();
                    println!(
                        "--- {}\n{data}\nwanted\n{wanted}\nfound\n{found}",
                        file.display()
                    );
                }
            }
        }
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        println!("{passed_here:5} of {total_here:5}  {name}");
        passed += passed_here;
        total += total_here;
    }
    println!("{passed:5} of {total:5}  in all");
    Ok(())
}
