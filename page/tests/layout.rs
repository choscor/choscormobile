use std::fmt::Write as _;

use choscormobile_page::address::{join, rooted};
use choscormobile_page::css::conditions::Surroundings;
use choscormobile_page::layout::{Fragment, Piece};
use choscormobile_page::page::{Drawn, Page};
use choscormobile_ui::{Canvas, PixelRect, Point};

type Place = (f32, f32, f32, f32);

fn page(text: &str) -> (Page, Drawn) {
    let around = Surroundings {
        view: (400.0, 300.0),
        density: 1.0,
        ..Surroundings::default()
    };
    let text =
        format!("<!DOCTYPE html><style>body {{ margin: 0 }} i {{ display: block }}</style>{text}");
    let mut page = Page::new("https://example.test/folder/page", &text, around);
    let drawn = page.arrange();
    (page, drawn)
}

fn find(
    page: &Page,
    drawn: &Drawn,
    fragment: &Fragment,
    at: (f32, f32),
    out: &mut Vec<(u32, Place)>,
) {
    let held = &drawn.tree.boxes[fragment.id];
    let name = held
        .source
        .and_then(|source| page.document.element(source)?.attribute("id")?.parse().ok());
    if let (Some(name), Piece::Box | Piece::Inline { .. }) = (name, &fragment.piece) {
        out.push((name, (at.0, at.1, fragment.size.0, fragment.size.1)));
    }
    for child in &fragment.children {
        let at = (at.0 + child.at.0, at.1 + child.at.1);
        find(page, drawn, &child.fragment, at, out);
    }
}

fn places(text: &str) -> Vec<Place> {
    let (page, drawn) = page(text);
    let mut out = Vec::new();
    find(&page, &drawn, &drawn.root, (0.0, 0.0), &mut out);
    out.sort_by_key(|(name, _)| *name);
    out.into_iter().map(|(_, place)| place).collect()
}

fn colors(text: &str, points: &[(i32, i32)]) -> Vec<u32> {
    let (mut page, drawn) = page(text);
    let scene = page.paint(&drawn, Point { x: 0.0, y: 0.0 });
    let mut canvas = Canvas::new(400, 300);
    let whole = PixelRect {
        left: 0,
        top: 0,
        right: 400,
        bottom: 300,
    };
    canvas.paint(&scene, page.fonts.setter(), 1.0, whole);
    let color = |(x, y): &(i32, i32)| canvas.pixel(*x, *y) & 0xFF_FFFF;
    points.iter().map(color).collect()
}

#[test]
fn margins_collapse() {
    let found = places(
        "<i id=1 style='margin: 10px 0 20px; height: 30px'></i>
         <i id=2 style='margin-top: 50px'><i id=3 style='margin-top: 60px; height: 5px'></i></i>",
    );
    assert_eq!(
        found,
        [
            (0.0, 10.0, 400.0, 30.0),
            (0.0, 100.0, 400.0, 5.0),
            (0.0, 100.0, 400.0, 5.0)
        ]
    );
}

#[test]
fn floats_push_words_and_clear() {
    let found = places(
        "<i id=1 style='float: left; width: 100px; height: 50px'></i>
         <i id=2 style='float: right; width: 60px; height: 20px'></i>
         <i id=3 style='overflow: hidden; height: 10px'></i>
         <i id=4 style='clear: both; height: 10px'></i>",
    );
    assert_eq!(
        found,
        [
            (0.0, 0.0, 100.0, 50.0),
            (340.0, 0.0, 60.0, 20.0),
            (100.0, 0.0, 240.0, 10.0),
            (0.0, 50.0, 400.0, 10.0)
        ]
    );
}

#[test]
fn flex_shares_room_and_wraps() {
    let found = places(
        "<i id=1 style='display: flex; gap: 10px; height: 40px'>
           <i id=2 style='flex: 1'></i><i id=3 style='flex: 2; max-width: 100px'></i>
           <i id=4 style='width: 80px; align-self: end; height: 10px'></i></i>
         <i style='display: flex; flex-wrap: wrap; justify-content: center'>
           <i id=5 style='width: 250px; height: 10px'></i><i id=6 style='width: 200px; height: 10px'></i></i>",
    );
    assert_eq!(
        found,
        [
            (0.0, 0.0, 400.0, 40.0),
            (0.0, 0.0, 200.0, 40.0),
            (210.0, 0.0, 100.0, 40.0),
            (320.0, 30.0, 80.0, 10.0),
            (75.0, 40.0, 250.0, 10.0),
            (100.0, 50.0, 200.0, 10.0)
        ]
    );
}

#[test]
fn grid_places_by_line_area_and_order() {
    let found = places(
        "<i style='display: grid; grid: \"a a\" 20px \"b c\" 30px / 100px 1fr; gap: 5px'>
           <i id=1 style='grid-area: c'></i><i id=2 style='grid-area: a'></i><i id=3></i>
           <i id=4 style='grid-column: span 2; height: 7px'></i></i>
         <i style='display: grid; grid-template-columns: repeat(auto-fill, minmax(120px, 1fr))'>
           <i id=5 style='height: 9px'></i></i>",
    );
    assert_eq!(
        found,
        [
            (105.0, 25.0, 295.0, 30.0),
            (0.0, 0.0, 400.0, 20.0),
            (0.0, 25.0, 100.0, 30.0),
            (0.0, 60.0, 400.0, 7.0),
            (0.0, 67.0, 400.0 / 3.0, 9.0)
        ]
    );
}

#[test]
fn tables_share_columns_and_spans() {
    let found = places(
        "<table style='border-spacing: 2px; width: 206px'>
           <tr><td id=1 style='width: 50px; padding: 0; height: 10px'><td id=2 style='padding: 0' rowspan=2>
           <tr><td id=3 style='padding: 0; height: 20px'></table>",
    );
    assert_eq!(
        found,
        [
            (2.0, 2.0, 50.0, 10.0),
            (54.0, 2.0, 150.0, 32.0),
            (2.0, 14.0, 50.0, 20.0)
        ]
    );
}

#[test]
fn absolute_boxes_use_their_holder() {
    let found = places(
        "<i style='position: relative; margin: 10px; height: 100px'>
           <i id=1 style='position: absolute; inset: 10px 20px'></i>
           <i id=2 style='position: absolute; right: 0; bottom: 0; width: 50%; height: 5px'></i></i>",
    );
    assert_eq!(
        found,
        [(30.0, 20.0, 340.0, 80.0), (200.0, 105.0, 190.0, 5.0)]
    );
}

#[test]
fn layers_paint_in_order() {
    let text = "<i style='position: absolute; z-index: 1; width: 50px; height: 50px; background: #f00'></i>
         <i style='position: absolute; width: 90px; height: 50px; background: #0f0'></i>
         <i style='opacity: .5; margin-left: 200px; width: 50px; height: 50px; background: #000'></i>
         <i style='transform: translate(0, 50px) rotate(90deg); width: 100px; height: 100px;
           background: linear-gradient(to right, #00f 50%, #fff 50%)'></i>";
    let found = colors(text, &[(10, 10), (70, 10), (220, 20), (50, 110), (50, 190)]);
    assert_eq!(
        found,
        [0xFF_0000, 0x00_FF00, 0x7F_7F7F, 0x00_00FF, 0xFF_FFFF]
    );
}

#[test]
fn rounded_boxes_clip_their_children() {
    let text = "<i style='width: 100px; height: 100px; border-radius: 50px; overflow: hidden'>
         <i style='height: 100px; background: #123456'></i></i>";
    let found = colors(text, &[(2, 2), (97, 97), (50, 50)]);
    assert_eq!(found, [0xFF_FFFF, 0xFF_FFFF, 0x12_3456]);
}

#[test]
fn addresses_join() {
    let base = "https://a.test/b/c?d#e";
    let wanted = [
        ("x", "https://a.test/b/x"),
        ("../../x/./y/", "https://a.test/x/y/"),
        ("/x y", "https://a.test/x%20y"),
        ("?q=ă", "https://a.test/b/c?q=%C4%83"),
        ("#f", "https://a.test/b/c?d#f"),
        ("//Other.test", "https://other.test/"),
        ("HTTPS://o.test/%2e%2e/z", "https://o.test/z"),
        ("data:,x", "data:,x"),
    ];
    for (target, whole) in wanted {
        assert_eq!(join(base, target).as_deref(), Some(whole), "{target}");
    }
    assert_eq!(
        rooted(
            "a { b: url( 'x.png' ) } @import \"y.css\"; c { d: url(#z) }",
            base
        ),
        "a { b: url(\"https://a.test/b/x.png\" ) } @import \"https://a.test/b/y.css\"; c { d: url(\"#z\") }"
    );
}

struct Dice(u64);

impl Dice {
    fn pick<'a>(&mut self, list: &[&'a str]) -> &'a str {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        let count = u64::try_from(list.len()).unwrap();
        list[usize::try_from(self.0 % count).unwrap()]
    }
}

const DISPLAYS: &[&str] = &[
    "block",
    "inline",
    "flex",
    "grid",
    "table",
    "table-cell",
    "table-row",
    "inline-block",
    "inline-flex",
    "inline-grid",
    "list-item",
    "contents",
    "table-caption",
    "table-column",
    "flow-root",
    "inline-table",
    "-webkit-box",
];

const SIZES: &[&str] = &[
    "auto",
    "0",
    "10px",
    "50%",
    "-5px",
    "1e9px",
    "min-content",
    "max-content",
    "100vw",
    "calc(100% - 9px)",
    "fit-content",
    "1e38px",
    "stretch",
];

const NAMES: &[&str] = &[
    "width",
    "height",
    "min-width",
    "max-width",
    "min-height",
    "margin",
    "margin-left",
    "padding",
    "left",
    "top",
    "flex-basis",
    "gap",
    "text-indent",
    "border-width",
    "font-size",
    "border-radius",
    "line-height",
    "background-size",
    "letter-spacing",
];

const OTHERS: &[&str] = &[
    "position: absolute",
    "position: relative",
    "position: sticky",
    "float: left",
    "float: right",
    "clear: both",
    "overflow: hidden",
    "aspect-ratio: 2/1",
    "opacity: .3",
    "transform: rotate(40deg) scale(3)",
    "border: 3px dashed red",
    "flex: 1 1 0",
    "flex-wrap: wrap",
    "flex-direction: column",
    "grid-template-columns: repeat(auto-fit, 20px) 1fr",
    "grid-column: 3 / span 4",
    "grid-row: -5 / 9999",
    "grid-area: 1 / 2 / 1 / 1",
    "white-space: pre-wrap",
    "word-break: break-all",
    "text-align: justify",
    "direction: rtl",
    "border-collapse: collapse; border: 2px solid",
    "box-shadow: 3px 3px 9px 2px red, inset 0 0 4px",
    "filter: blur(3px)",
    "clip-path: circle(40%)",
    "-webkit-line-clamp: 2",
    "background: repeating-linear-gradient(red, blue 3px)",
    "grid-auto-flow: column dense",
    "vertical-align: top",
    "table-layout: fixed",
    "columns: 2",
    "text-overflow: ellipsis",
    "background: radial-gradient(ellipse at 0 0, red, blue)",
    "text-decoration: underline wavy",
];

const WORDS: &[&str] = &[
    "word",
    " ",
    "longer words here ",
    "<br>",
    "Tiếng Việt",
    "&shy;",
    "漢字かな",
    "\t",
    "☃",
    "<img src=x width=9>",
    "<input value=a>",
    "<td rowspan=3 colspan=2>",
    "<svg viewBox='0 0 1 2'></svg>",
];

fn random_page(dice: &mut Dice) -> String {
    let mut text = String::new();
    for _ in 0..25 {
        let way = dice.pick(&["open", "open", "close", "words"]);
        if way == "words" {
            text.push_str(dice.pick(WORDS));
        } else if way == "close" {
            text.push_str("</div>");
        } else {
            write!(text, "<div style='display: {}", dice.pick(DISPLAYS)).unwrap();
            for _ in 0..3 {
                write!(text, "; {}: {}", dice.pick(NAMES), dice.pick(SIZES)).unwrap();
                write!(text, "; {}", dice.pick(OTHERS)).unwrap();
            }
            text.push_str("'>");
        }
    }
    text
}

#[test]
fn strange_pages_are_survived() {
    let mut dice = Dice(0x9E37_79B9_7F4A_7C15);
    for _ in 0..40 {
        let text = random_page(&mut dice);
        let shown = text.clone();
        let result = std::panic::catch_unwind(|| colors(&text, &[(0, 0)]));
        assert!(result.is_ok(), "{shown}");
    }
}
