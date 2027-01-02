use std::collections::BTreeMap;
use std::rc::Rc;
use std::{env, fs, time::Instant};

use choscormobile_page::css::conditions::Surroundings;
use choscormobile_page::css::selectors::Situation;
use choscormobile_page::css::sheet::Sheet;
use choscormobile_page::dom::{Document, NodeId};
use choscormobile_page::html;
use choscormobile_page::style::{Origin, Rules, Styler, Wardrobe, Worn, plain_sheet};

fn main() {
    let mut args = env::args().skip(1);
    let text = fs::read_to_string(args.next().unwrap()).unwrap();
    let wanted = args.next();
    let start = Instant::now();
    let document = html::parse(&text, false);
    println!("html {:?}, {} nodes", start.elapsed(), document.len());
    let start = Instant::now();
    let mut worn = vec![plain_sheet()];
    for id in document.descendants(Document::ROOT) {
        if document
            .element(id)
            .is_some_and(|element| element.is("style"))
        {
            worn.push(Worn {
                origin: Origin::Author,
                sheet: Rc::new(Sheet::read(&document.text(id))),
                media: Rc::from(""),
                layer: None,
            });
        }
    }
    println!("sheets {:?}", start.elapsed());
    let around = Surroundings::default();
    let start = Instant::now();
    let rules = Rules::new(&worn, &around);
    println!("rules {:?}", start.elapsed());
    let situation = Situation::default();
    let containers = BTreeMap::new();
    let start = Instant::now();
    let wardrobe = Wardrobe {
        main: rules,
        ..Wardrobe::default()
    };
    let styler = Styler::new(&document, &wardrobe, &situation, around, &containers);
    let styles = styler.all();
    println!("styles {:?}", start.elapsed());
    let show = |id: NodeId| {
        let element = document.element(id)?;
        let style = styles.of(id)?;
        let name = element.attribute("id").unwrap_or_default();
        (wanted.as_deref() == Some(name) || wanted.as_deref() == Some(&*element.name))
            .then(|| println!("{} #{name}: {style:#?}", element.name))
    };
    for id in document.descendants(Document::ROOT) {
        show(id);
    }
}
