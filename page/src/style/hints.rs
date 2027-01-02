use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use choscormobile_ui::Matrix;

use crate::css::color;
use crate::css::selectors::input_kind;
use crate::css::sheet;
use crate::css::shorthands::Declaration;
use crate::dom::{Document, Element, NodeId, Space};
use crate::svg::steps::transform;

const SVG_PROPERTIES: &[&str] = &[
    "clip-path",
    "clip-rule",
    "color",
    "display",
    "fill",
    "fill-opacity",
    "fill-rule",
    "filter",
    "font-family",
    "font-size",
    "font-style",
    "font-weight",
    "letter-spacing",
    "mask",
    "opacity",
    "overflow",
    "stop-color",
    "stop-opacity",
    "stroke",
    "stroke-dasharray",
    "stroke-dashoffset",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-miterlimit",
    "stroke-opacity",
    "stroke-width",
    "text-anchor",
    "visibility",
];

fn size(value: &str) -> Option<String> {
    let value = value.trim_start();
    let end = value
        .find(|letter: char| !letter.is_ascii_digit() && letter != '.')
        .unwrap_or(value.len());
    let number: f32 = value.get(..end)?.parse().ok()?;
    let unit = if value.get(end..)?.starts_with('%') {
        "%"
    } else {
        "px"
    };
    Some(format!("{number}{unit}"))
}

struct Hints<'e> {
    element: &'e Element,
    css: String,
}

impl Hints<'_> {
    fn add(&mut self, name: &str, value: Option<String>) {
        if let Some(value) = value {
            self.css = format!("{}{name}:{value};", self.css);
        }
    }

    fn sized(&mut self, name: &str, attribute: &str) {
        let value = self.element.attribute(attribute).and_then(size);
        self.add(name, value);
    }

    fn painted(&mut self, name: &str, attribute: &str) {
        let color = self.element.attribute(attribute).and_then(color::legacy);
        let value = color.map(|color| {
            let (red, green, blue) = (color.red, color.green, color.blue);
            format!("rgb({red},{green},{blue})")
        });
        self.add(name, value);
    }

    fn drawing(&mut self) {
        for name in SVG_PROPERTIES {
            self.add(name, self.element.attribute(name).map(Into::into));
        }
        if *self.element.name == *"svg" {
            let turned = self.element.attribute("transform").map(|text| {
                let Matrix([x, y, _]) = transform(text);
                format!(
                    "matrix({},{},{},{},{},{})",
                    x[0], y[0], x[1], y[1], x[2], y[2]
                )
            });
            if turned.is_some() {
                self.add("transform", turned);
                self.add("transform-origin", Some(String::from("0 0")));
            }
            self.sized("width", "width");
            self.sized("height", "height");
        }
    }

    fn picture(&mut self) {
        self.sized("width", "width");
        self.sized("height", "height");
        let pixels = |name| {
            let size = size(self.element.attribute(name)?)?;
            size.strip_suffix("px").map(String::from)
        };
        if matches!(&*self.element.name, "img" | "video" | "canvas")
            && let (Some(width), Some(height)) = (pixels("width"), pixels("height"))
        {
            self.add("aspect-ratio", Some(format!("auto {width}/{height}")));
        }
        self.sized("margin-block", "vspace");
        self.sized("margin-inline", "hspace");
        let border = self.element.attribute("border").and_then(size);
        self.add("border", border.map(|width| format!("{width} solid")));
        self.add("float", floats(self.element));
        self.add("vertical-align", raised(self.element));
    }

    fn table(&mut self) {
        self.sized("width", "width");
        self.sized("height", "height");
        self.painted("background-color", "bgcolor");
        self.sized("border-spacing", "cellspacing");
        self.add("float", floats(self.element));
        if self.element.attribute("align") == Some("center") {
            self.add("margin-inline", Some(String::from("auto")));
        }
        if let Some(width) = self.element.attribute("border") {
            let width = size(width).unwrap_or_else(|| String::from("1px"));
            self.add("border", Some(format!("{width} outset gray")));
        }
    }

    fn cell(&mut self, document: &Document, id: NodeId) {
        self.painted("background-color", "bgcolor");
        for name in ["width", "height"] {
            let size = self.element.attribute(name).and_then(size);
            self.add(name, size.filter(|size| size != "0px"));
        }
        let raise = self.element.attribute("valign").map(Into::into);
        self.add("vertical-align", raise);
        self.add("text-align", aligned(self.element));
        if self.element.attribute("nowrap").is_some() {
            self.add("white-space", Some(String::from("nowrap")));
        }
        if matches!(&*self.element.name, "td" | "th")
            && let Some(table) = table_of(document, id)
        {
            self.add("padding", table.attribute("cellpadding").and_then(size));
            if table.attribute("border").is_some_and(|width| width != "0") {
                self.add("border", Some(String::from("1px inset gray")));
            }
        }
    }

    fn font(&mut self) {
        self.painted("color", "color");
        let family = self.element.attribute("face").map(Into::into);
        self.add("font-family", family);
        let size = self.element.attribute("size").and_then(|size| {
            let size = size.trim();
            let number: i32 = size.trim_start_matches('+').parse().ok()?;
            let is_change = size.starts_with(['+', '-']);
            let step = if is_change { number + 3 } else { number };
            let names = [
                "x-small",
                "small",
                "medium",
                "large",
                "x-large",
                "xx-large",
                "xxx-large",
            ];
            let index = usize::try_from(step.clamp(1, 7) - 1).ok()?;
            names.get(index).copied().map(String::from)
        });
        self.add("font-size", size);
    }

    fn body(&mut self) {
        self.painted("background-color", "bgcolor");
        self.painted("color", "text");
        let image = self.element.attribute("background");
        let image = image.map(|image| format!("url(\"{}\")", image.replace('"', "%22")));
        self.add("background-image", image);
        for (name, attribute) in [
            ("margin-block", "topmargin"),
            ("margin-block", "marginheight"),
            ("margin-inline", "leftmargin"),
            ("margin-inline", "marginwidth"),
        ] {
            self.sized(name, attribute);
        }
    }

    fn list(&mut self) {
        let kind = self.element.attribute("type").and_then(|kind| {
            Some(match kind {
                "1" => "decimal",
                "a" => "lower-alpha",
                "A" => "upper-alpha",
                "i" => "lower-roman",
                "I" => "upper-roman",
                kind if ["disc", "circle", "square", "none"]
                    .into_iter()
                    .any(|known| kind.eq_ignore_ascii_case(known)) =>
                {
                    kind
                }
                _ => return None,
            })
        });
        self.add("list-style-type", kind.map(Into::into));
    }

    fn field(&mut self) {
        let count = |name| self.element.attribute(name)?.trim().parse::<u16>().ok();
        let (columns, rows) = (count("cols"), count("rows"));
        let width = columns.map(|count| format!("calc({count} * 1ch + 4px)"));
        self.add("width", width);
        self.add("height", rows.map(|count| format!("{count}lh")));
    }
}

pub fn of(document: &Document, id: NodeId, element: &Element) -> Vec<Declaration> {
    let is_cell = matches!(&*element.name, "td" | "th");
    if element.attributes.is_empty() && !is_cell {
        return Vec::new();
    }
    let mut hints = Hints {
        element,
        css: String::new(),
    };
    match &*element.name {
        _ if element.space == Space::Svg => hints.drawing(),
        "img" | "video" | "canvas" | "iframe" | "embed" | "object" => hints.picture(),
        "input" if input_kind(element) == "image" => hints.picture(),
        "input" => {
            let count = element.attribute("size");
            let count = count.and_then(|count| count.trim().parse::<u16>().ok());
            hints.add("width", count.map(|count| format!("{count}ch")));
        }
        "table" => hints.table(),
        "tr" | "td" | "th" | "thead" | "tbody" | "tfoot" | "col" | "colgroup" => {
            hints.cell(document, id);
        }
        "font" => hints.font(),
        "body" => hints.body(),
        "hr" => {
            hints.sized("width", "width");
            hints.sized("height", "size");
            hints.painted("color", "color");
        }
        "ol" | "ul" | "li" => hints.list(),
        "p" | "div" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "caption" => {
            hints.add("text-align", aligned(element));
        }
        "br" => {
            let clear = element.attribute("clear");
            let clear = clear.map(|clear| if clear == "all" { "both" } else { clear });
            hints.add("clear", clear.map(Into::into));
        }
        "textarea" => hints.field(),
        "marquee" => hints.painted("background-color", "bgcolor"),
        _ => {}
    }
    if let Some(direction) = element.attribute("dir") {
        let direction = direction.to_ascii_lowercase();
        if matches!(direction.as_str(), "ltr" | "rtl") {
            hints.add("direction", Some(direction));
        }
    }
    sheet::declarations(&hints.css)
}

fn floats(element: &Element) -> Option<String> {
    let align = element.attribute("align")?.to_ascii_lowercase();
    matches!(align.as_str(), "left" | "right").then_some(align)
}

fn raised(element: &Element) -> Option<String> {
    let align = element.attribute("align")?.to_ascii_lowercase();
    Some(String::from(match align.as_str() {
        "top" => "text-top",
        "middle" | "absmiddle" | "center" => "middle",
        "bottom" => "baseline",
        _ => return None,
    }))
}

fn aligned(element: &Element) -> Option<String> {
    let align = element.attribute("align")?.to_ascii_lowercase();
    Some(String::from(match align.as_str() {
        "left" => "-webkit-left",
        "right" => "-webkit-right",
        "center" | "middle" => "-webkit-center",
        "justify" => "justify",
        _ => return None,
    }))
}

fn table_of(document: &Document, id: NodeId) -> Option<&Element> {
    core::iter::successors(document.parent(id), |at| document.parent(*at))
        .filter_map(|at| document.element(at))
        .find(|element| element.is("table"))
}
