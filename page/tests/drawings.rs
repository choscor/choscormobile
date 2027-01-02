use std::fmt::Write as _;

use choscormobile_page::css::conditions::Surroundings;
use choscormobile_page::page::{Kind, Page};
use choscormobile_ui::{Canvas, PixelRect, Point};

const RED: u32 = 0xFF_0000;
const BLUE: u32 = 0x00_00FF;
const WHITE: u32 = 0xFF_FFFF;

fn colors(text: &str, files: &[(&str, &str)], points: &[(i32, i32)]) -> Vec<u32> {
    let around = Surroundings {
        view: (100.0, 100.0),
        density: 1.0,
        ..Surroundings::default()
    };
    let text = format!(
        "<!DOCTYPE html><style>* {{ margin: 0 }} svg, img {{ display: block }}</style>{text}"
    );
    let mut page = Page::new("https://example.test/", &text, around);
    page.arrange();
    for (kind, address) in page.wants() {
        let file = files.iter().find(|(name, _)| address.ends_with(name));
        page.give(kind, &address, file.map(|(_, text)| text.as_bytes()));
        assert!(matches!(kind, Kind::Sprite | Kind::Picture));
    }
    let drawn = page.arrange();
    let scene = page.paint(&drawn, Point { x: 0.0, y: 0.0 });
    let mut canvas = Canvas::new(100, 100);
    let whole = PixelRect {
        left: 0,
        top: 0,
        right: 100,
        bottom: 100,
    };
    canvas.paint(&scene, page.fonts.setter(), 1.0, whole);
    let color = |(x, y): &(i32, i32)| canvas.pixel(*x, *y) & 0xFF_FFFF;
    points.iter().map(color).collect()
}

#[test]
fn a_shape_fills_its_view_box() {
    let found = colors(
        "<svg width=80 height=80 viewBox='0 0 8 8'><path fill='red' d='M0 0h4v8H0z'/></svg>",
        &[],
        &[(20, 40), (60, 40), (20, 90)],
    );
    assert_eq!(found, [RED, WHITE, WHITE]);
}

#[test]
fn the_even_odd_rule_leaves_a_hole() {
    let ring = "M0 0h90v90H0zM30 30h30v30H30z";
    for (rule, middle) in [("evenodd", WHITE), ("nonzero", RED)] {
        let found = colors(
            &format!("<svg width=90 height=90><path fill=red fill-rule={rule} d='{ring}'/></svg>"),
            &[],
            &[(10, 10), (45, 45)],
        );
        assert_eq!(found, [RED, middle]);
    }
}

#[test]
fn an_icon_takes_its_color_from_where_it_is_used() {
    let icon = "<symbol id='box' viewBox='0 0 1 1'><path d='M0 0h1v1H0z'/></symbol>";
    let inside = format!(
        "<svg style='display: none'>{icon}</svg>\
        <svg width=50 height=50 style='fill: blue'><use href='#box'/></svg>"
    );
    assert_eq!(colors(&inside, &[], &[(25, 25)]), [BLUE]);
    let file = format!("<svg xmlns='http://www.w3.org/2000/svg'>{icon}</svg>");
    let outside = "<svg width=50 height=50 style='fill: blue'><use href='/icons.svg#box'/></svg>";
    let found = colors(outside, &[("icons.svg", &file)], &[(25, 25)]);
    assert_eq!(found, [BLUE]);
}

#[test]
fn a_drawing_file_works_as_a_picture() {
    let file = "<?xml version='1.0'?><svg xmlns='http://www.w3.org/2000/svg' width='40' \
        height='20'><style>rect { fill: blue }</style><rect width='50%' height='100%'/></svg>";
    let found = colors(
        "<img src='/a.svg'><p style='height: 20px; background: url(/a.svg)'>",
        &[("a.svg", file)],
        &[(10, 10), (30, 10), (10, 30), (30, 30), (50, 30)],
    );
    assert_eq!(found, [BLUE, WHITE, BLUE, WHITE, BLUE]);
}

#[test]
fn clips_masks_and_patterns_limit_the_paint() {
    let found = colors(
        "<svg width=90 height=90><defs>\
        <clipPath id=c><path d='M0 0h20v20H0z'/></clipPath>\
        <mask id=m><path fill=white d='M30 0h20v20H30z'/><path d='M60 0h20v20H60z'/></mask>\
        <pattern id=p width=20 height=20 patternUnits=userSpaceOnUse>\
        <path fill=blue d='M0 0h10v20H0z'/></pattern></defs>\
        <path clip-path='url(#c)' fill=red d='M0 0h30v30H0z'/>\
        <path mask='url(#m)' fill=red d='M30 0h60v30H30z'/>\
        <path fill='url(#p)' d='M0 40h90v40H0z'/></svg>",
        &[],
        &[
            (10, 10),
            (25, 10),
            (40, 10),
            (70, 10),
            (5, 60),
            (15, 60),
            (45, 60),
        ],
    );
    assert_eq!(found, [RED, WHITE, RED, WHITE, BLUE, WHITE, BLUE]);
}

#[test]
fn drawings_that_multiply_themselves_end() {
    let mut uses = String::from("<svg width=90 height=90><g id=a0><path d='M0 0h9v9z'/></g>");
    let mut tiles = String::from("<svg width=90 height=90>");
    for level in 1..30 {
        let under = level - 1;
        let use_it = format!("<use href='#a{under}'/>").repeat(10);
        write!(uses, "<g id=a{level}>{use_it}</g>").unwrap();
        write!(
            tiles,
            "<pattern id=t{under} width=3 height=3 patternUnits=userSpaceOnUse>\
            <path fill='url(#t{level})' d='M0 0h9v9H0z'/></pattern>"
        )
        .unwrap();
    }
    tiles.push_str("<path fill='url(#t0)' d='M0 0h90v90H0z'/></svg>");
    uses.push_str("</svg>");
    let circle = "<svg><g id=a><use href='#a'/></g><pattern id=p width=1 height=1>\
        <path d='M0 0h9v9z' fill='url(#p)'/></pattern><mask id=m><g mask='url(#m)'><path \
        d='M0 0h9v9z'/></g></mask><path d='M0 0h9v9z' mask='url(#m)' fill='url(#p)'/></svg>";
    for text in [&uses, &tiles, circle] {
        colors(text, &[], &[]);
    }
}

const NUMBERS: &[&str] = &[
    "0", "1", "-7", "1e30", "-1e-30", "50%", "1e99", ".", "9999999", "3.5em", "nan", "",
];

const PARTS: &[&str] = &[
    "<path stroke=red stroke-width='#' d='M# #L# #a# # 0 0 1 # #c# # # # # #z'>",
    "<path fill='url(#a)' stroke-dasharray='# #' stroke=blue d='M0 0h9v#h#q# # # #'>",
    "<rect x='#' y='#' width='#' height='#' rx='#' fill='url(#b)'/>",
    "<circle cx='#' r='#' transform='rotate(#) scale(#)' opacity=.5 />",
    "<linearGradient id=a x1='#' y2='#' gradientTransform='scale(#)'><stop offset='#'/>",
    "<radialGradient id=b r='#' href='#a'><stop stop-color=red offset=1 />",
    "<pattern id=a width='#' height='#' viewBox='# # # #' patternTransform='skewX(#)'>",
    "<clipPath id=c transform='translate(#)'>",
    "<g clip-path='url(#c)' mask='url(#c)' style='filter: blur(3px)'>",
    "<svg x='#' width='#' viewBox='# # # #' preserveAspectRatio='xMaxYMin slice'>",
    "<use href='#a' x='#' width='#'/>",
    "<text x='#' font-size='#' dy='#'>word <tspan x='#'>more</tspan></text>",
    "</g></svg><svg id=b>",
    "<polygon points='# # # # # #' stroke=red stroke-linejoin=bevel />",
];

#[test]
fn strange_drawings_are_survived() {
    let mut state = 0x2545_F491_4F6C_DD1D_u64;
    let mut pick = |list: &[&'static str]| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        list[usize::try_from(state >> 33).unwrap() % list.len()]
    };
    for _ in 0..60 {
        let mut text = String::from("<svg width=90 height=90>");
        for _ in 0..12 {
            for (index, piece) in pick(PARTS).split('#').enumerate() {
                if index > 0 {
                    let is_name = piece.starts_with(['a', 'b', 'c']) && text.ends_with(['(', '\'']);
                    text.push_str(if is_name { "#" } else { pick(NUMBERS) });
                }
                text.push_str(piece);
            }
        }
        let shown = text.clone();
        let result = std::panic::catch_unwind(|| colors(&text, &[], &[]));
        assert!(result.is_ok(), "{shown}");
    }
}
