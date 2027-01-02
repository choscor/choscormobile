use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::rc::Rc;

use choscormobile_page::css::conditions::Surroundings;
use choscormobile_page::css::kinds::{Align, Display, Float};
use choscormobile_page::css::properties::Style;
use choscormobile_page::css::selectors::{Pseudo, Situation};
use choscormobile_page::css::sheet::Sheet;
use choscormobile_page::css::values::{Extent, Length};
use choscormobile_page::dom::Document;
use choscormobile_page::html;
use choscormobile_page::style::{Origin, Rules, Styler, Styles, Wardrobe, Worn, plain_sheet};
use choscormobile_ui::Rgba;

fn dressed(css: &str, body: &str) -> (Document, Styles) {
    let document = html::parse(&["<!doctype html><body>", body].concat(), false);
    let worn = [
        plain_sheet(),
        Worn {
            origin: Origin::Author,
            sheet: Rc::new(Sheet::read(css)),
            media: Rc::from(""),
            layer: None,
        },
    ];
    let around = Surroundings::default();
    let rules = Wardrobe {
        main: Rules::new(&worn, &around),
        ..Wardrobe::default()
    };
    let (situation, containers) = (Situation::default(), BTreeMap::new());
    let styles = Styler::new(&document, &rules, &situation, around, &containers).all();
    (document, styles)
}

fn style(css: &str, body: &str) -> Rc<Style> {
    let (document, styles) = dressed(css, body);
    let id = document
        .descendants(Document::ROOT)
        .find(|id| {
            document
                .element(*id)
                .is_some_and(|element| element.attribute("id") == Some("x"))
        })
        .unwrap();
    Rc::clone(styles.of(id).unwrap())
}

fn color(css: &str, body: &str) -> u32 {
    let Rgba {
        red, green, blue, ..
    } = style(css, body).text.color;
    u32::from_be_bytes([0, red, green, blue])
}

const X: &str = "<p class=a><b id=x class='c d'>x</b>";

#[test]
fn the_strongest_rule_wins() {
    assert_eq!(color("#x{color:red} b.c{color:blue}", X), 0xFF_0000);
    assert_eq!(color("b{color:red!important} #x{color:blue}", X), 0xFF_0000);
    assert_eq!(color(".c{color:red} .d{color:blue}", X), 0xFF);
    assert_eq!(color(":where(#x){color:red} b{color:blue}", X), 0xFF);
    assert_eq!(color(".a{color:red} p{color:blue}", X), 0xFF_0000);
}

#[test]
fn layers_come_before_plain_rules() {
    let css = "@layer one, two; @layer two{b{color:red}} @layer one{#x{color:blue}}";
    assert_eq!(color(css, X), 0xFF_0000);
    let css = "@layer one{#x{color:blue}} b{color:red}";
    assert_eq!(color(css, X), 0xFF_0000);
    let css = "@layer one{#x{color:blue!important}} b{color:red!important}";
    assert_eq!(color(css, X), 0xFF);
    let css = "@layer one{b{color:red}} @layer two{#x{color:revert-layer}}";
    assert_eq!(color(css, X), 0xFF_0000);
}

#[test]
fn nested_rules_know_their_parent() {
    assert_eq!(color(".a{color:red;& .c{color:blue}}", X), 0xFF);
    assert_eq!(color(".a{.c{color:blue}}", X), 0xFF);
    assert_eq!(color(".c{.a &{color:blue}}", X), 0xFF);
    assert_eq!(
        color(".c{color:red;@media (width<400px){color:blue}}", X),
        0xFF
    );
    assert_eq!(color(".a{b:hover{color:blue} color:red}", X), 0xFF_0000);
}

#[test]
fn variables_are_filled_in() {
    assert_eq!(color(":root{--c:blue} b{color:var(--c)}", X), 0xFF);
    assert_eq!(color("b{color:var(--c,red)}", X), 0xFF_0000);
    let css = ":root{--h:240;--c:hsl(var(--h) 100% 50%)} b{color:var(--c)}";
    assert_eq!(color(css, X), 0xFF);
    let css = "p{color:red} b{--a:var(--b);--b:var(--a);color:var(--a)}";
    assert_eq!(color(css, X), 0xFF_0000);
}

#[test]
fn growing_variables_are_stopped() {
    let mut css = String::from("b{--v0:xxxxxxxxxx;");
    for step in 1..60 {
        let last = step - 1;
        write!(
            css,
            "--v{step}:var(--v{last}) var(--v{last}) var(--v{last});"
        )
        .unwrap();
    }
    css.push_str("color:var(--v59,blue)}");
    assert_eq!(color(&css, X), 0xFF);
}

#[test]
fn questions_about_the_screen_are_answered() {
    let inside = |query: &str| {
        let css = ["@media ", query, "{b{color:red}}"].concat();
        color(&css, X) == 0xFF_0000
    };
    assert!(inside("screen and (max-width:400px)"));
    assert!(inside("(300px <= width <= 400px)"));
    assert!(inside("print, (orientation:portrait)"));
    assert!(inside("not print"));
    assert!(inside("(hover:none) and (pointer:coarse)"));
    assert!(inside("(min-width:10em) or (unknown)"));
    assert!(!inside("print"));
    assert!(!inside("(min-width:768px)"));
    assert!(!inside("not (unknown)"));
    assert!(!inside("(prefers-color-scheme:dark)"));
    assert!(!inside("screen and"));
}

#[test]
fn support_is_told_honestly() {
    let supports = |query: &str| {
        let css = ["@supports ", query, "{b{color:red}}"].concat();
        color(&css, X) == 0xFF_0000
    };
    assert!(supports("(display:grid) and (not (display:none-such))"));
    assert!(supports("selector(:has(a))"));
    assert!(!supports("(display:masonry)"));
    assert!(!supports("selector(:none-such)"));
}

#[test]
fn short_forms_reach_every_side() {
    let found = style("b{margin:1px 2px 3px;padding:1em;border:2px solid}", X);
    let shape = &found.shape;
    assert_eq!(shape.margin_left, Some(Length::Line(2.0, 0.0)));
    assert_eq!(shape.margin_bottom, Some(Length::Line(3.0, 0.0)));
    assert_eq!(shape.padding_top, Length::Line(16.0, 0.0));
    assert!((shape.border_left_width - 2.0).abs() < 0.01);
    let found = style("b{flex:1;place-items:center;inset:0 auto}", X);
    assert_eq!(
        found.shape.flex_basis,
        Extent::Length(Length::Line(0.0, 0.0))
    );
    assert_eq!(found.shape.justify_items, Align::Center);
    assert_eq!(found.shape.left, None);
    let found = style("b{background:url(a.png) 10px 50%/cover no-repeat,red}", X);
    assert_eq!(found.paint.background_color, Rgba::from_hex(0xFFFF_0000));
    assert_eq!(found.paint.background_image.len(), 2);
    let found = style("b{font:italic bold 20px/1.5 'A B',serif}", X);
    assert!((found.text.font_size - 20.0).abs() < 0.01);
    assert_eq!(found.text.font_family.len(), 2);
    let found = style("b{transition:opacity .3s ease-in,color 1s}", X);
    assert_eq!(found.effects.transition_duration.len(), 2);
}

#[test]
fn logical_sides_follow_the_direction() {
    let found = style("b{margin-inline-start:5px}", X);
    assert_eq!(found.shape.margin_left, Some(Length::Line(5.0, 0.0)));
    let found = style("b{direction:rtl;margin-inline-start:5px}", X);
    assert_eq!(found.shape.margin_right, Some(Length::Line(5.0, 0.0)));
}

#[test]
fn boxes_become_blocks_when_they_must() {
    assert_eq!(style("b{float:left}", X).shape.display, Display::Block);
    let found = style("p{display:flex} b{float:left}", X);
    assert_eq!(found.shape.display, Display::Block);
    assert_eq!(found.shape.float, Float::None);
}

#[test]
fn old_attributes_still_count() {
    let found = style("", "<table id=x width=50% bgcolor=red border=1><td>");
    assert_eq!(found.shape.width, Extent::Length(Length::Line(0.0, 50.0)));
    assert_eq!(found.paint.background_color, Rgba::from_hex(0xFFFF_0000));
    let found = style("img{width:5px}", "<img id=x width=100 height=50>");
    assert_eq!(found.shape.width, Extent::Length(Length::Line(5.0, 0.0)));
    assert_eq!(found.shape.ratio.value, Some(2.0));
}

#[test]
fn parts_before_and_after_get_styles() {
    let (document, styles) = dressed("b::before{content:'x';color:red}", X);
    let found = document
        .descendants(Document::ROOT)
        .find_map(|id| styles.pseudo(id, Pseudo::Before));
    assert_eq!(found.unwrap().text.color, Rgba::from_hex(0xFFFF_0000));
}

#[test]
fn relations_are_matched() {
    let page = "<div class=a><i></i><b id=x>x</b><u></u></div>";
    for selector in [
        ".a:has(> u) b",
        "i + b",
        "i ~ b",
        "b:nth-child(2)",
        "b:nth-last-child(2n)",
        "b:nth-child(1 of b)",
        "b:only-of-type",
        "b:not(.z, :empty)",
        "div > :is(b, s)",
        "[class~=a] [id^='X' i]",
        "b:has(+ u)",
        "*|b",
    ] {
        assert_eq!(color(&[selector, "{color:red}"].concat(), page), 0xFF_0000);
    }
    for selector in ["u + b", ".a > .a b", "b:empty", "b:first-child", "b:has(i)"] {
        assert_eq!(color(&[selector, "{color:red}"].concat(), page), 0);
    }
}
