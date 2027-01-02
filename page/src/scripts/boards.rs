use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::Write as _;

use choscormobile_script::heap::{ObjectRef, Value};
use choscormobile_script::{Call, Done, Engine, Native, Thrown, method, numbers};
use choscormobile_ui::{
    Blend, Cap, Join, Matrix, Path, Pattern, Picture, PixelRect, Point, Rgba, Size, Spread, Step,
};

use super::classes::Sort;
use super::window::{base64, parted};
use super::{
    Key, World, bool_argument, bytes, document, elements, fail, held, inside, narrow, number,
    number_argument, option, page, reflected, same_object, set_inside, sort_of, string,
    text_argument, text_of, this_held, this_node, timers, world, wrap, wrapped,
};
use crate::board::{self, Board, Ink, Tiles, Track, mix_named};
use crate::css::color::Palette;
use crate::css::kinds::{Capitals, Direction, FontStyle};
use crate::css::properties::Style;
use crate::css::shorthands;
use crate::dom::{NodeId, Space};
use crate::fonts::{Choice, Form, Letter};
use crate::paint::drawings::put;
use crate::style;
use crate::svg::steps::{self, flat, shift, stretch};

const FIRST_FONT: &str = "10px sans-serif";
const MOST_STOPS: usize = 256;
const MOST_LETTERS: usize = 10_000;
const LARGEST: i32 = 16_384;
const WORDS: [(&str, &[&str]); 9] = [
    ("textAlign", &["start", "end", "left", "right", "center"]),
    (
        "textBaseline",
        &[
            "alphabetic",
            "top",
            "hanging",
            "middle",
            "ideographic",
            "bottom",
        ],
    ),
    ("direction", &["inherit", "ltr", "rtl"]),
    ("letterSpacing", &[]),
    ("wordSpacing", &[]),
    ("fontKerning", &["auto", "normal", "none"]),
    ("fontStretch", &["normal"]),
    ("imageSmoothingQuality", &["low", "medium", "high"]),
    ("filter", &["none"]),
];

#[derive(Clone, Copy, Debug)]
pub enum Paint {
    Plain(Rgba),
    Other(ObjectRef),
}

pub type Canvas = Board<Paint>;

pub struct Dye {
    ink: Ink,
    way: Option<(Way, Vec<(f32, Rgba)>)>,
    is_open: bool,
}

#[derive(Clone, Copy)]
enum Way {
    Line(Point, Point),
    Round([f32; 6]),
    Turn(f32, Point),
}

fn sides(engine: &mut Engine, id: NodeId) -> (i32, i32) {
    let mut side = |name: &str, missing: i32| {
        let text = elements::attribute(engine, id, name);
        let side = text.and_then(|text| reflected::whole(&text));
        side.filter(|side| *side >= 0).unwrap_or(missing)
    };
    (side("width", 300), side("height", 150))
}

fn said_font(style: &Style) -> String {
    let text = &style.text;
    let mut said = String::new();
    if text.font_style != FontStyle::Normal {
        said.push_str("italic ");
    }
    if text.capitals == Capitals::Small {
        said.push_str("small-caps ");
    }
    if text.font_weight == 700.0 {
        said.push_str("bold ");
    } else if text.font_weight != 400.0 {
        _ = write!(said, "{} ", text.font_weight);
    }
    _ = write!(said, "{}px ", text.font_size);
    for (place, family) in text.font_family.iter().enumerate() {
        if place > 0 {
            said.push_str(", ");
        }
        let is_plain = |letter: char| letter.is_alphanumeric() || matches!(letter, '-' | '_');
        let common = [
            "serif",
            "sans-serif",
            "monospace",
            "cursive",
            "fantasy",
            "system-ui",
        ];
        if let Some(known) = common
            .iter()
            .find(|known| known.eq_ignore_ascii_case(family))
        {
            said.push_str(known);
        } else if !family.is_empty() && family.chars().all(is_plain) {
            said.push_str(family);
        } else {
            let safe = family.replace('\\', "\\\\").replace('"', "\\\"");
            _ = write!(said, "\"{safe}\"");
        }
    }
    said
}

fn font(text: &str, size: f32, view: (f32, f32)) -> Option<(Rc<str>, Rc<Style>)> {
    let found = style::lettered(text, size, view)?;
    Some((Rc::from(said_font(&found)), Rc::new(found)))
}

fn first_font() -> (Rc<str>, Rc<Style>) {
    font(FIRST_FONT, 10.0, (0.0, 0.0))
        .unwrap_or_else(|| (Rc::from(FIRST_FONT), Rc::new(Style::initial())))
}

fn renew(engine: &mut Engine, id: NodeId) {
    let (wide, high) = sides(engine, id);
    let bytes = usize::try_from(i64::from(wide) * i64::from(high) * 8).unwrap_or(usize::MAX);
    let fits = wide <= LARGEST && high <= LARGEST && engine.heap.has_room(bytes);
    let size = if fits { (wide, high) } else { (0, 0) };
    if fits {
        engine.heap.count(bytes);
        engine.spend(bytes as u64 / 64);
    }
    let fresh = Board::new(
        size,
        Paint::Plain(Rgba::from_hex(0xFF00_0000)),
        first_font(),
    );
    world(engine).boards.insert(id, fresh);
}

pub fn resized(engine: &mut Engine, id: NodeId, name: &str) {
    if matches!(name, "width" | "height") && world(engine).boards.contains_key(&id) {
        renew(engine, id);
    }
}

fn holds(engine: &mut Engine, id: NodeId) -> &mut Canvas {
    if !world(engine).boards.contains_key(&id) {
        renew(engine, id);
    }
    world(engine)
        .boards
        .get_mut(&id)
        .expect("the canvas was just made")
}

fn this_canvas(engine: &mut Engine, call: &Call) -> Done<NodeId> {
    let object = this_held(engine, call, Sort::CanvasRenderingContext2D)?;
    let own = inside(engine, object, 0);
    match wrapped(engine, own) {
        Some(id) => Ok(id),
        None => Err(engine.wrong("Illegal invocation")),
    }
}

fn this<'e>(engine: &'e mut Engine, call: &Call) -> Done<&'e mut Canvas> {
    let id = this_canvas(engine, call)?;
    Ok(holds(engine, id))
}

fn all<const COUNT: usize>(engine: &mut Engine, call: &Call) -> Done<Option<[f32; COUNT]>> {
    if call.count < COUNT {
        let text = format!(
            "{COUNT} arguments required, but only {} present",
            call.count
        );
        return Err(engine.wrong(&text));
    }
    some(engine, call, 0)
}

fn some<const COUNT: usize>(
    engine: &mut Engine,
    call: &Call,
    first: usize,
) -> Done<Option<[f32; COUNT]>> {
    let mut out = [0.0; COUNT];
    let mut is_finite = true;
    for (place, out) in out.iter_mut().enumerate() {
        let value = engine.argument(call, first + place);
        let value = engine.to_number(value)?;
        is_finite &= value.is_finite();
        *out = narrow(value.clamp(-1e9, 1e9));
    }
    Ok(is_finite.then_some(out))
}

const fn dot(x: f32, y: f32) -> Point {
    Point { x, y }
}

fn said(color: Rgba) -> String {
    let Rgba {
        red,
        green,
        blue,
        alpha,
    } = color;
    if alpha == 255 {
        format!("#{red:02x}{green:02x}{blue:02x}")
    } else {
        <crate::css::color::Color as crate::css::kinds::Resolve>::said(&color)
    }
}

fn worn(engine: &mut Engine, id: NodeId, text: &str) -> Option<Rgba> {
    if !text.to_ascii_lowercase().contains("currentcolor") {
        return color(text, Rgba::from_hex(0xFF00_0000));
    }
    let own = world(engine).page.drawn();
    let style = own.styles.of(id);
    color(
        text,
        style.map_or(Rgba::from_hex(0xFF00_0000), |style| style.text.color),
    )
}

fn color(text: &str, own: Rgba) -> Option<Rgba> {
    let palette = Palette::new(own, false);
    Some(shorthands::color(text)?.resolve(&palette))
}

fn pixels(text: &str, size: f32) -> Option<f32> {
    let text = text.trim();
    let units = [("px", 1.0), ("rem", 16.0), ("em", size), ("ex", size * 0.5)];
    let (number, share) = units
        .into_iter()
        .find_map(|(unit, share)| Some((text.strip_suffix(unit)?, share)))?;
    let number: f32 = number.parse().ok()?;
    number.is_finite().then_some(number * share)
}

fn look(engine: &mut Engine, call: &Call, name: &str) -> Done<Value> {
    let state = &this(engine, call)?.state;
    let (number, text) = match name {
        "fillStyle" | "strokeStyle" => match state.paints[usize::from(name == "strokeStyle")] {
            Paint::Plain(color) => (None, said(color)),
            Paint::Other(object) => return Ok(Value::Object(object)),
        },
        "lineWidth" => (Some(state.stroke.width), String::new()),
        "miterLimit" => (Some(state.stroke.miter), String::new()),
        "lineDashOffset" => (Some(state.stroke.phase), String::new()),
        "globalAlpha" => (Some(state.alpha), String::new()),
        "shadowBlur" => (Some(state.blur), String::new()),
        "shadowOffsetX" => (Some(state.offset.x), String::new()),
        "shadowOffsetY" => (Some(state.offset.y), String::new()),
        "imageSmoothingEnabled" => return Ok(Value::Bool(state.is_smooth)),
        "shadowColor" => (None, said(state.shade)),
        "globalCompositeOperation" => (None, state.mix.0.into()),
        "font" => (None, String::from(&*state.font.0)),
        "lineCap" => {
            let cap = match state.stroke.cap {
                Cap::Butt => "butt",
                Cap::Round => "round",
                Cap::Square => "square",
            };
            (None, cap.into())
        }
        "lineJoin" => {
            let join = match state.stroke.join {
                Join::Miter => "miter",
                Join::Round => "round",
                Join::Bevel => "bevel",
            };
            (None, join.into())
        }
        _ => {
            let place = WORDS.iter().position(|(known, _)| *known == name);
            (None, state.words[place.unwrap_or(0)].clone())
        }
    };
    Ok(number.map_or_else(|| string(engine, &text), super::number))
}

fn put_part(engine: &mut Engine, call: &Call, name: &str) -> Done<Value> {
    let id = this_canvas(engine, call)?;
    let value = engine.argument(call, 0);
    match name {
        "lineWidth" | "miterLimit" | "lineDashOffset" | "globalAlpha" | "shadowBlur"
        | "shadowOffsetX" | "shadowOffsetY" => {
            let given = engine.to_number(value)?;
            if !given.is_finite() {
                return Ok(Value::Undefined);
            }
            let given = narrow(given.clamp(-1e9, 1e9));
            let state = &mut holds(engine, id).state;
            match name {
                "lineWidth" if given > 0.0 => state.stroke.width = given,
                "miterLimit" if given > 0.0 => state.stroke.miter = given,
                "lineDashOffset" => state.stroke.phase = given,
                "globalAlpha" if (0.0..=1.0).contains(&given) => state.alpha = given,
                "shadowBlur" if given >= 0.0 => state.blur = given,
                "shadowOffsetX" => state.offset.x = given,
                "shadowOffsetY" => state.offset.y = given,
                _ => {}
            }
            return Ok(Value::Undefined);
        }
        "imageSmoothingEnabled" => {
            let is_smooth = engine.is_true(value);
            holds(engine, id).state.is_smooth = is_smooth;
            return Ok(Value::Undefined);
        }
        _ => {}
    }
    let paint = usize::from(name == "strokeStyle");
    if let ("fillStyle" | "strokeStyle", Value::Object(object)) = (name, value)
        && matches!(
            sort_of(engine, object),
            Some(Sort::CanvasGradient | Sort::CanvasPattern)
        )
    {
        holds(engine, id).state.paints[paint] = Paint::Other(object);
        return Ok(Value::Undefined);
    }
    let text = text_of(engine, value)?;
    if name == "font" {
        let view = page(engine).view();
        let is_same = *holds(engine, id).state.font.0 == *text.trim();
        let own = page(engine).last_style(id);
        let size = own.map_or(10.0, |own| own.text.font_size);
        if !is_same && let Some(found) = font(&text, size, view) {
            holds(engine, id).state.font = found;
        }
        return Ok(Value::Undefined);
    }
    if matches!(name, "fillStyle" | "strokeStyle" | "shadowColor") {
        let Some(color) = worn(engine, id, &text) else {
            return Ok(Value::Undefined);
        };
        let state = &mut holds(engine, id).state;
        if name == "shadowColor" {
            state.shade = color;
        } else {
            state.paints[paint] = Paint::Plain(color);
        }
        return Ok(Value::Undefined);
    }
    let state = &mut holds(engine, id).state;
    match name {
        "globalCompositeOperation" => {
            if let Some(mix) = mix_named(&text) {
                state.mix = mix;
            }
        }
        "lineCap" => {
            state.stroke.cap = match text.as_str() {
                "butt" => Cap::Butt,
                "round" => Cap::Round,
                "square" => Cap::Square,
                _ => state.stroke.cap,
            }
        }
        "lineJoin" => {
            state.stroke.join = match text.as_str() {
                "miter" => Join::Miter,
                "round" => Join::Round,
                "bevel" => Join::Bevel,
                _ => state.stroke.join,
            }
        }
        _ => {
            let place = WORDS.iter().position(|(known, _)| *known == name);
            let place = place.unwrap_or(0);
            let known = WORDS[place].1;
            let fits = known.contains(&text.as_str());
            if fits || known.is_empty() && pixels(&text, 10.0).is_some() {
                state.words[place] = text;
            }
        }
    }
    Ok(Value::Undefined)
}

pub static PARTS: &[Native] = parted!(look put_part: "fillStyle" "strokeStyle" "lineWidth" "miterLimit" "lineDashOffset" "globalAlpha" "shadowBlur" "shadowOffsetX" "shadowOffsetY" "imageSmoothingEnabled" "shadowColor" "globalCompositeOperation" "font" "lineCap" "lineJoin" "textAlign" "textBaseline" "direction" "letterSpacing" "wordSpacing" "fontKerning" "fontStretch" "imageSmoothingQuality" "filter");

fn trace(engine: &mut Engine, call: &Call, work: impl FnOnce(&mut Track, &Matrix)) -> Done<Value> {
    if let Value::Object(object) = call.this
        && sort_of(engine, object) == Some(Sort::Path2D)
    {
        let track = world(engine).tracks.entry(object).or_default();
        work(track, &Matrix::SAME);
    } else {
        let board = this(engine, call)?;
        let matrix = board.state.matrix;
        work(&mut board.track, &matrix);
    }
    engine.heap.count(size_of::<Step>());
    Ok(Value::Undefined)
}

fn radii(engine: &mut Engine, value: Value, size: (f32, f32)) -> Done<Option<[(f32, f32); 4]>> {
    let mut found: Vec<(f32, f32)> = Vec::new();
    let is_list = value.object().is_some() && engine.is_array(value)?;
    let mut add = |engine: &mut Engine, value: Value| {
        let (x, y) = if value.object().is_some() {
            (option(engine, value, "x")?, option(engine, value, "y")?)
        } else {
            (value, value)
        };
        let (x, y) = (engine.to_number(x)?, engine.to_number(y)?);
        if x.is_finite() && y.is_finite() && (x < 0.0 || y < 0.0) {
            return Err(engine.out_of_range("A corner can not be less than 0"));
        }
        found.push((narrow(x), narrow(y)));
        Ok(true)
    };
    if is_list {
        engine.each(value, add)?;
    } else if value == Value::Undefined {
        add(engine, Value::Number(0.0))?;
    } else {
        add(engine, value)?;
    }
    if found.iter().any(|(x, y)| !x.is_finite() || !y.is_finite()) {
        return Ok(None);
    }
    let mut four = match *found.as_slice() {
        [all] => [all; 4],
        [one, two] => [one, two, one, two],
        [one, two, three] => [one, two, three, two],
        [one, two, three, four] => [one, two, three, four],
        _ => return Err(engine.out_of_range("This needs 1 to 4 corners")),
    };
    let (wide, high) = (size.0.abs(), size.1.abs());
    let share = [
        (four[0].0 + four[1].0, wide),
        (four[3].0 + four[2].0, wide),
        (four[0].1 + four[3].1, high),
        (four[1].1 + four[2].1, high),
    ]
    .into_iter()
    .filter(|(whole, room)| whole > room)
    .fold(1.0_f32, |share, (whole, room)| share.min(room / whole));
    for corner in &mut four {
        *corner = (corner.0 * share, corner.1 * share);
    }
    Ok(Some(four))
}

fn rounded(track: &mut Track, matrix: &Matrix, at: Point, size: (f32, f32), all: [(f32, f32); 4]) {
    let place = matrix.after(&shift(at.x, at.y)).after(&stretch(
        if size.0 < 0.0 { -1.0 } else { 1.0 },
        if size.1 < 0.0 { -1.0 } else { 1.0 },
    ));
    let (wide, high) = (size.0.abs(), size.1.abs());
    let quarter = core::f32::consts::FRAC_PI_2;
    track.move_to(&place, dot(all[0].0, 0.0));
    let corners = [
        (wide - all[1].0, all[1].1),
        (wide - all[2].0, high - all[2].1),
        (all[3].0, high - all[3].1),
        (all[0].0, all[0].1),
    ];
    for ((index, center), radii) in (0_i16..).zip(corners).zip([all[1], all[2], all[3], all[0]]) {
        let from = quarter * f32::from(index - 1);
        let center = dot(center.0, center.1);
        track.oval(&place, center, radii, 0.0, (from, from + quarter), false);
    }
    track.close();
}

pub static TRACK: &[Native] = &[
    method("moveTo", 2, |e, c| match all(e, c)? {
        Some([x, y]) => trace(e, c, |track, matrix| track.move_to(matrix, dot(x, y))),
        None => Ok(Value::Undefined),
    }),
    method("lineTo", 2, |e, c| match all(e, c)? {
        Some([x, y]) => trace(e, c, |track, matrix| track.line_to(matrix, dot(x, y))),
        None => Ok(Value::Undefined),
    }),
    method("quadraticCurveTo", 4, |e, c| match all(e, c)? {
        Some([a, b, x, y]) => trace(e, c, |track, matrix| {
            track.quad_to(matrix, dot(a, b), dot(x, y));
        }),
        None => Ok(Value::Undefined),
    }),
    method("bezierCurveTo", 6, |e, c| match all(e, c)? {
        Some([a, b, p, q, x, y]) => trace(e, c, |track, matrix| {
            track.curve_to(matrix, dot(a, b), dot(p, q), dot(x, y));
        }),
        None => Ok(Value::Undefined),
    }),
    method("arcTo", 5, |e, c| {
        let Some([a, b, x, y, radius]) = all(e, c)? else {
            return Ok(Value::Undefined);
        };
        if radius < 0.0 {
            return Err(fail(e, "IndexSizeError", "The radius is less than 0"));
        }
        trace(e, c, |track, matrix| {
            track.round_to(matrix, dot(a, b), dot(x, y), radius);
        })
    }),
    method("arc", 5, |e, c| {
        let Some([x, y, radius, from, to]) = all(e, c)? else {
            return Ok(Value::Undefined);
        };
        if radius < 0.0 {
            return Err(fail(e, "IndexSizeError", "The radius is less than 0"));
        }
        let is_back = bool_argument(e, c, 5);
        trace(e, c, |track, matrix| {
            let radii = (radius, radius);
            track.oval(matrix, dot(x, y), radii, 0.0, (from, to), is_back);
        })
    }),
    method("ellipse", 7, |e, c| {
        let Some([x, y, across, down, turn, from, to]) = all(e, c)? else {
            return Ok(Value::Undefined);
        };
        if across < 0.0 || down < 0.0 {
            return Err(fail(e, "IndexSizeError", "The radius is less than 0"));
        }
        let is_back = bool_argument(e, c, 7);
        trace(e, c, |track, matrix| {
            let radii = (across, down);
            track.oval(matrix, dot(x, y), radii, turn, (from, to), is_back);
        })
    }),
    method("rect", 4, |e, c| match all(e, c)? {
        Some([x, y, wide, high]) => trace(e, c, |track, matrix| {
            track.extend(matrix, &boxed(x, y, wide, high));
            track.move_to(matrix, dot(x, y));
        }),
        None => Ok(Value::Undefined),
    }),
    method("roundRect", 4, |e, c| {
        let Some([x, y, wide, high]) = all(e, c)? else {
            return Ok(Value::Undefined);
        };
        let corners = e.argument(c, 4);
        let Some(corners) = radii(e, corners, (wide, high))? else {
            return Ok(Value::Undefined);
        };
        trace(e, c, |track, matrix| {
            rounded(track, matrix, dot(x, y), (wide, high), corners);
            track.move_to(matrix, dot(x, y));
        })
    }),
    method("closePath", 0, |e, c| trace(e, c, |track, _| track.close())),
];

fn boxed(x: f32, y: f32, wide: f32, high: f32) -> [Step; 5] {
    [
        Step::Move(dot(x, y)),
        Step::Line(dot(x + wide, y)),
        Step::Line(dot(x + wide, y + high)),
        Step::Line(dot(x, y + high)),
        Step::Close,
    ]
}

fn given_track(engine: &mut Engine, value: Value) -> Option<Vec<Step>> {
    let object = value.object()?;
    if sort_of(engine, object) != Some(Sort::Path2D) {
        return None;
    }
    let track = world(engine).tracks.get(&object);
    Some(track.map_or_default(|track| track.steps.clone()))
}

pub static MORE_TRACK: &[Native] = &[method("addPath", 1, |e, c| {
    let own = this_held(e, c, Sort::Path2D)?;
    let more = e.argument(c, 0);
    let Some(more) = given_track(e, more) else {
        return Err(e.wrong("The argument is not a Path2D"));
    };
    let matrix = e.argument(c, 1);
    let matrix = matrix_of(e, matrix)?.unwrap_or(Matrix::SAME);
    e.heap.count(more.len() * size_of::<Step>());
    let track = world(e).tracks.entry(own).or_default();
    track.extend(&matrix, &more);
    Ok(Value::Undefined)
})];

pub fn new_track(engine: &mut Engine, call: &Call) -> Done<Value> {
    let from = engine.argument(call, 0);
    let steps = match given_track(engine, from) {
        Some(steps) => steps,
        None if from == Value::Undefined => Vec::new(),
        None => steps::path(&text_of(engine, from)?),
    };
    engine.heap.count(steps.len() * size_of::<Step>());
    let object = held(engine, Sort::Path2D, Vec::new());
    let mut track = Track::default();
    track.extend(&Matrix::SAME, &steps);
    world(engine).tracks.insert(object, track);
    Ok(Value::Object(object))
}

fn matrix_of(engine: &mut Engine, value: Value) -> Done<Option<Matrix>> {
    if value.object().is_none() {
        return Ok(None);
    }
    let mut parts = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    for (part, (name, other)) in parts.iter_mut().zip([
        ("a", "m11"),
        ("b", "m12"),
        ("c", "m21"),
        ("d", "m22"),
        ("e", "m41"),
        ("f", "m42"),
    ]) {
        let (one, two) = (option(engine, value, name)?, option(engine, value, other)?);
        let found = if one == Value::Undefined { two } else { one };
        if one != Value::Undefined
            && two != Value::Undefined
            && engine.to_number(one)? != engine.to_number(two)?
        {
            return Err(engine.wrong("The matrix has two values for one place"));
        }
        if found != Value::Undefined {
            *part = narrow(engine.to_number(found)?);
        }
    }
    Ok(Some(flat(parts)))
}

pub fn new_matrix(engine: &mut Engine, matrix: &Matrix, sort: Sort) -> Value {
    let Matrix([across, down, _]) = *matrix;
    let parts = [across[0], down[0], across[1], down[1], across[2], down[2]];
    let mut values: Vec<Value> = parts.into_iter().map(number).collect();
    values.push(Value::Bool(true));
    Value::Object(held(engine, sort, values))
}

pub fn construct_matrix(engine: &mut Engine, call: &Call, sort: Sort) -> Done<Value> {
    let from = engine.argument(call, 0);
    let is_list = from.object().is_some() && engine.is_array(from)?;
    let matrix = if is_list {
        let mut parts = Vec::new();
        engine.each(from, |engine, part| {
            parts.push(narrow(engine.to_number(part)?));
            Ok(parts.len() < 16)
        })?;
        match *parts.as_slice() {
            [..] if parts.len() == 6 => flat(core::array::from_fn(|place| parts[place])),
            [..] if parts.len() == 16 => flat([0, 1, 4, 5, 12, 13].map(|place| parts[place])),
            _ => return Err(engine.wrong("A matrix has 6 or 16 parts")),
        }
    } else if let Some(matrix) = matrix_of(engine, from)? {
        matrix
    } else if from == Value::Undefined {
        Matrix::SAME
    } else {
        steps::transform(&text_of(engine, from)?)
    };
    Ok(new_matrix(engine, &matrix, sort))
}

fn turned(
    engine: &mut Engine,
    call: &Call,
    work: impl FnOnce(&Matrix) -> Option<Matrix>,
) -> Done<Value> {
    let sort = call
        .this
        .object()
        .and_then(|object| sort_of(engine, object));
    let (Some(sort), Some(matrix)) = (sort, matrix_of(engine, call.this)?) else {
        return Err(engine.wrong("Illegal invocation"));
    };
    let found = work(&matrix).unwrap_or(Matrix([[f32::NAN; 3]; 3]));
    Ok(new_matrix(engine, &found, sort))
}

fn is_same(engine: &mut Engine, call: &Call) -> Done<Value> {
    let found = matrix_of(engine, call.this)?;
    Ok(Value::Bool(
        found.is_some_and(|matrix| matrix == Matrix::SAME),
    ))
}

fn multiply(e: &mut Engine, c: &Call) -> Done<Value> {
    let other = e.argument(c, 0);
    let other = matrix_of(e, other)?.unwrap_or(Matrix::SAME);
    turned(e, c, |matrix| Some(matrix.after(&other)))
}

fn translate(e: &mut Engine, c: &Call) -> Done<Value> {
    let (x, y) = (number_or(e, c, 0, 0.0)?, number_or(e, c, 1, 0.0)?);
    turned(e, c, |matrix| Some(matrix.after(&shift(x, y))))
}

fn scale(e: &mut Engine, c: &Call) -> Done<Value> {
    let x = number_or(e, c, 0, 1.0)?;
    let y = number_or(e, c, 1, x)?;
    turned(e, c, |matrix| Some(matrix.after(&stretch(x, y))))
}

fn rotate(e: &mut Engine, c: &Call) -> Done<Value> {
    let turn = number_or(e, c, 0, 0.0)?.to_radians();
    turned(e, c, |matrix| Some(matrix.after(&board::rotation(turn))))
}

fn invert(e: &mut Engine, c: &Call) -> Done<Value> {
    turned(e, c, Matrix::inverse)
}

fn member(engine: &mut Engine, call: &Call, place: usize) -> Done<Value> {
    let Value::Object(matrix) = call.this else {
        return Err(engine.wrong("Illegal invocation"));
    };
    Ok(inside(engine, matrix, place))
}

fn set_part(engine: &mut Engine, call: &Call, place: usize) -> Done<Value> {
    let value = engine.argument(call, 0);
    let value = Value::Number(engine.to_number(value)?);
    if let Value::Object(matrix) = call.this {
        set_inside(engine, matrix, place, value);
    }
    Ok(Value::Undefined)
}

fn turn(
    engine: &mut Engine,
    call: &Call,
    work: fn(&mut Engine, &Call) -> Done<Value>,
) -> Done<Value> {
    let Value::Object(own) = call.this else {
        return Err(engine.wrong("Illegal invocation"));
    };
    if let Value::Object(new) = work(engine, call)? {
        for place in 0..6 {
            let value = inside(engine, new, place);
            set_inside(engine, own, place, value);
        }
    }
    Ok(call.this)
}

macro_rules! members {
    ($($name:literal $place:literal)*) => {
        &[$(
            method(concat!("get ", $name), 0, |e, c| member(e, c, $place)),
            method(concat!("set ", $name), 1, |e, c| set_part(e, c, $place)),
        )*]
    };
}

pub static OPEN_MEMBERS: &[Native] = members!(
    "a" 0 "b" 1 "c" 2 "d" 3 "e" 4 "f" 5 "m11" 0 "m12" 1 "m21" 2 "m22" 3 "m41" 4 "m42" 5
);

pub static MEMBERS: &[Native] = &[
    method("get m11", 0, |e, c| member(e, c, 0)),
    method("get m12", 0, |e, c| member(e, c, 1)),
    method("get m21", 0, |e, c| member(e, c, 2)),
    method("get m22", 0, |e, c| member(e, c, 3)),
    method("get m41", 0, |e, c| member(e, c, 4)),
    method("get m42", 0, |e, c| member(e, c, 5)),
];

pub static MATRIX_SELF: &[Native] = &[
    method("invertSelf", 0, |e, c| turn(e, c, invert)),
    method("multiplySelf", 0, |e, c| turn(e, c, multiply)),
    method("preMultiplySelf", 0, |e, c| {
        turn(e, c, |e, c| {
            let other = e.argument(c, 0);
            let other = matrix_of(e, other)?.unwrap_or(Matrix::SAME);
            turned(e, c, |matrix| Some(other.after(matrix)))
        })
    }),
    method("translateSelf", 0, |e, c| turn(e, c, translate)),
    method("scaleSelf", 0, |e, c| turn(e, c, scale)),
    method("rotateSelf", 0, |e, c| turn(e, c, rotate)),
];

pub static MATRIX: &[Native] = &[
    method("get isIdentity", 0, is_same),
    method("inverse", 0, invert),
    method("multiply", 0, multiply),
    method("translate", 0, translate),
    method("scale", 0, scale),
    method("rotate", 0, rotate),
    method("transformPoint", 0, |e, c| {
        let given = e.argument(c, 0);
        let (x, y) = (option(e, given, "x")?, option(e, given, "y")?);
        let mut plain = |value: Value| match value {
            Value::Undefined => Ok(0.0),
            value => e.to_number(value),
        };
        let at = dot(narrow(plain(x)?), narrow(plain(y)?));
        let matrix = matrix_of(e, c.this)?.unwrap_or(Matrix::SAME);
        let at = put(&matrix, at);
        let values = [at.x, at.y, 0.0, 1.0].map(number);
        Ok(Value::Object(held(e, Sort::DOMPoint, values.into())))
    }),
    method("toString", 0, |e, c| {
        let Matrix([x, y, _]) = matrix_of(e, c.this)?.unwrap_or(Matrix::SAME);
        let text = format!(
            "matrix({}, {}, {}, {}, {}, {})",
            x[0], y[0], x[1], y[1], x[2], y[2]
        );
        Ok(string(e, &text))
    }),
];

pub fn new_point(engine: &mut Engine, call: &Call, sort: Sort) -> Done<Value> {
    let mut values = Vec::new();
    for (place, missing) in [0.0, 0.0, 0.0, 1.0].into_iter().enumerate() {
        values.push(number(number_or(engine, call, place, missing)?));
    }
    Ok(Value::Object(held(engine, sort, values)))
}

fn number_or(engine: &mut Engine, call: &Call, place: usize, missing: f32) -> Done<f32> {
    match engine.argument(call, place) {
        Value::Undefined => Ok(missing),
        value => Ok(narrow(engine.to_number(value)?)),
    }
}

fn bend(engine: &mut Engine, call: &Call, by: &Matrix) -> Done<Value> {
    let state = &mut this(engine, call)?.state;
    state.matrix = state.matrix.after(by);
    Ok(Value::Undefined)
}

fn set_matrix(engine: &mut Engine, call: &Call) -> Done<Value> {
    let first = engine.argument(call, 0);
    let matrix = if first == Value::Undefined {
        Some(Matrix::SAME)
    } else if let Some(matrix) = matrix_of(engine, first)? {
        Some(matrix)
    } else {
        all::<6>(engine, call)?.map(flat)
    };
    if let Some(matrix) = matrix {
        this(engine, call)?.state.matrix = matrix;
    }
    Ok(Value::Undefined)
}

type Steps = (Vec<Step>, bool);

fn chosen_track(engine: &mut Engine, call: &Call, numbers: usize) -> Done<(Steps, usize)> {
    let first = engine.argument(call, 0);
    let id = this_canvas(engine, call)?;
    let (steps, place) = if let Some(track) = given_track(engine, first) {
        let matrix = holds(engine, id).state.matrix;
        let mut moved = Track::default();
        moved.extend(&matrix, &track);
        (moved.steps, 1)
    } else {
        (holds(engine, id).track.steps.clone(), 0)
    };
    let is_even = match engine.argument(call, place + numbers) {
        Value::Undefined => false,
        rule => match text_of(engine, rule)?.as_str() {
            "evenodd" => true,
            "nonzero" => false,
            _ => return Err(engine.wrong("This is not a way to fill")),
        },
    };
    engine.spend(steps.len() as u64 * 8);
    Ok(((steps, is_even), place))
}

fn with_board<T>(
    engine: &mut Engine,
    id: NodeId,
    work: impl FnOnce(&mut Canvas, &mut choscormobile_ui::Typesetter) -> T,
) -> T {
    holds(engine, id);
    let World { boards, page, .. } = world(engine);
    let board = boards.get_mut(&id).expect("the canvas was just made");
    let result = work(board, page.fonts.setter());
    let limit = board.size;
    engine.spend((i64::from(limit.0) * i64::from(limit.1)).unsigned_abs() / 16);
    result
}

fn ink_of(engine: &mut Engine, id: NodeId, place: usize) -> Ink {
    let state = &holds(engine, id).state;
    let matrix = state.matrix;
    let object = match state.paints[place] {
        Paint::Plain(color) => return Ink::Plain(color),
        Paint::Other(object) => object,
    };
    let Some(dye) = world(engine).dyes.get(&object) else {
        return Ink::Plain(Rgba::CLEAR);
    };
    let is_open = dye.is_open;
    let ink = match (&dye.ink, &dye.way) {
        (_, Some((way, stops))) => blended(*way, stops, &matrix),
        (Ink::Tiles(tiles), _) => Ink::Tiles(Tiles {
            place: matrix.after(&tiles.place),
            ..tiles.clone()
        }),
        (ink, _) => ink.clone(),
    };
    holds(engine, id).is_open &= is_open;
    ink
}

fn blended(way: Way, stops: &[(f32, Rgba)], matrix: &Matrix) -> Ink {
    let nothing = Ink::Plain(Rgba::CLEAR);
    let mut stops = stops.to_vec();
    if stops.is_empty() {
        return nothing;
    }
    let spread = match way {
        Way::Line(from, to) => {
            let way = crate::svg::Spread::Line(from, to);
            crate::paint::drawings::spread_of(&way, matrix)
        }
        Way::Round([x, y, from, other_x, other_y, to]) => {
            let (start, end) = (dot(x, y), dot(other_x, other_y));
            if start == end && from == to {
                return nothing;
            }
            if start == end && to > from {
                for stop in &mut stops {
                    stop.0 = (from + (to - from) * stop.0) / to;
                }
                let way = crate::svg::Spread::Round(end, to);
                crate::paint::drawings::spread_of(&way, matrix)
            } else {
                let zoom = crate::paint::drawings::growth(matrix);
                Some(Spread::Cone {
                    from: put(matrix, start),
                    to: put(matrix, end),
                    radii: (from * zoom, to * zoom),
                })
            }
        }
        Way::Turn(from, center) => {
            let along = put(matrix, dot(1.0, 0.0)).minus(put(matrix, dot(0.0, 0.0)));
            let turn = choscormobile_math::arc_tangent_of(along.y.into(), along.x.into());
            Some(Spread::Angular {
                center: put(matrix, center),
                start: from.to_degrees() + narrow(turn).to_degrees(),
            })
        }
    };
    spread.map_or(nothing, |spread| {
        Ink::Pattern(Pattern::Blend(Blend { spread, stops }))
    })
}

struct Source {
    picture: Picture,
    is_open: bool,
}

fn source(engine: &mut Engine, value: Value) -> Done<Option<Source>> {
    let mut value = value;
    if let Value::Object(object) = value
        && sort_of(engine, object) == Some(Sort::ImageBitmap)
    {
        value = inside(engine, object, 2);
        if value == Value::Null {
            return Err(fail(engine, "InvalidStateError", "The picture was closed"));
        }
    }
    let Some(id) = wrapped(engine, value) else {
        return Err(engine.wrong("This is not a picture"));
    };
    let is = |engine: &mut Engine, name: &str| {
        document(engine)
            .element(id)
            .is_some_and(|element| &*element.name == name)
    };
    if is(engine, "canvas") {
        let board = holds(engine, id);
        if board.size.0 == 0 || board.size.1 == 0 {
            return Err(fail(engine, "InvalidStateError", "The canvas is empty"));
        }
        let found = Source {
            picture: board.picture(),
            is_open: board.is_open,
        };
        let size = board.size;
        engine.spend((i64::from(size.0) * i64::from(size.1)).unsigned_abs() / 16);
        return Ok(Some(found));
    }
    if is(engine, "img") || is(engine, "image") {
        let page = page(engine);
        let found = page.picture_of(id);
        if found.is_none() && page.is_lost(id) {
            return Err(fail(engine, "InvalidStateError", "The picture is broken"));
        }
        return Ok(found.map(|(picture, is_open)| Source { picture, is_open }));
    }
    if is(engine, "video") {
        return Ok(None);
    }
    Err(engine.wrong("This is not a picture"))
}

fn draw_picture(engine: &mut Engine, call: &Call) -> Done<Value> {
    let id = this_canvas(engine, call)?;
    if !matches!(call.count, 3 | 5 | 9) {
        return Err(engine.wrong("drawImage needs 3, 5 or 9 arguments"));
    }
    let given = engine.argument(call, 0);
    let found = source(engine, given)?;
    let parts = match call.count {
        3 => some::<2>(engine, call, 1)?.map(|[x, y]| [x, y, f32::NAN, 0.0, 0.0, 0.0, 0.0, 0.0]),
        5 => some::<4>(engine, call, 1)?
            .map(|[x, y, wide, high]| [0.0, 0.0, f32::NAN, 0.0, x, y, wide, high]),
        _ => some::<8>(engine, call, 1)?,
    };
    let (Some(Source { picture, is_open }), Some(parts)) = (found, parts) else {
        return Ok(Value::Undefined);
    };
    let Size { width, height } = picture.size();
    let whole = [0.0, 0.0, width, height];
    let (first, last) = ([0, 1, 2, 3], [4, 5, 6, 7]);
    let (first, last) = (
        first.map(|place| parts[place]),
        last.map(|place| parts[place]),
    );
    let (from, to) = match call.count {
        3 => (whole, [first[0], first[1], width, height]),
        5 => (whole, last),
        _ => (first, last),
    };
    with_board(engine, id, |board, setter| {
        board.image(setter, &picture, from, to);
        board.is_open &= is_open;
    });
    Ok(Value::Undefined)
}

struct Line {
    letters: Vec<Letter>,
    choice: Choice,
    wide: f32,
}

fn lined(engine: &mut Engine, id: NodeId, text: &str) -> Line {
    let state = &holds(engine, id).state;
    let style = Rc::clone(&state.font.1);
    let space = pixels(&state.words[3], style.text.font_size).unwrap_or(0.0);
    let gap = pixels(&state.words[4], style.text.font_size).unwrap_or(0.0);
    let fonts = &page(engine).fonts;
    let choice = fonts.choose(&style);
    let letters: Vec<Letter> = text
        .chars()
        .take(MOST_LETTERS)
        .map(|letter| {
            let is_gap = matches!(letter, '\t' | '\n' | '\r' | '\u{C}');
            let letter = if is_gap { ' ' } else { letter };
            let mut found = fonts.letter(&choice, letter);
            found.advance += space + if letter == ' ' { gap } else { 0.0 };
            found
        })
        .collect();
    let wide = letters.iter().map(|letter| letter.advance).sum();
    engine.spend(letters.len() as u64 * 20);
    Line {
        letters,
        choice,
        wide,
    }
}

fn is_back(engine: &mut Engine, id: NodeId) -> bool {
    match &*holds(engine, id).state.words[2] {
        "rtl" => true,
        "ltr" => false,
        _ => {
            let style = page(engine).last_style(id);
            style.is_some_and(|style| style.text.direction == Direction::RightToLeft)
        }
    }
}

fn em(line: &Line) -> (f32, f32) {
    let Choice {
        size,
        ascent,
        descent,
        ..
    } = line.choice;
    let share = size / (ascent + descent).max(0.01);
    (ascent * share, descent * share)
}

fn rise(line: &Line, baseline: &str) -> f32 {
    let (above, below) = em(line);
    match baseline {
        "top" => above,
        "hanging" => line.choice.ascent * 0.8,
        "middle" => (above - below) / 2.0,
        "bottom" => -below,
        "ideographic" => -line.choice.descent,
        _ => 0.0,
    }
}

fn lead(align: &str, is_back: bool) -> f32 {
    match align {
        "center" => 0.5,
        "right" => 1.0,
        "end" if !is_back => 1.0,
        "start" if is_back => 1.0,
        _ => 0.0,
    }
}

fn outline(engine: &mut Engine, line: &Line, place: impl Fn(Point) -> Point) -> Path {
    let scale = page(engine).around().density;
    let mut at = 0.0;
    let mut path = Path::default();
    let setter = page(engine).fonts.setter();
    for letter in &line.letters {
        if let Form::Glyph(glyph) = letter.form {
            let by = at + letter.nudge;
            setter.trace(&glyph, &mut path, |point| {
                place(dot(point.x / scale + by, point.y / scale))
            });
        }
        at += letter.advance;
    }
    path
}

fn write(engine: &mut Engine, call: &Call, is_filled: bool) -> Done<Value> {
    let id = this_canvas(engine, call)?;
    let text = text_argument(engine, call, 0)?;
    let Some([x, y]) = some::<2>(engine, call, 1)? else {
        return Ok(Value::Undefined);
    };
    let most = match engine.argument(call, 3) {
        Value::Undefined => None,
        most => Some(narrow(engine.to_number(most)?)),
    };
    if most.is_some_and(|most| most.is_nan() || most <= 0.0) {
        return Ok(Value::Undefined);
    }
    let line = lined(engine, id, &text);
    let is_back = is_back(engine, id);
    let state = &holds(engine, id).state;
    let matrix = state.matrix;
    let share = most.map_or(1.0, |most| (most / line.wide.max(0.01)).min(1.0));
    let left = x - line.wide * share * lead(&state.words[0], is_back);
    let base = y + rise(&line, &state.words[1]);
    let place = |point: Point| dot(left + point.x * share, base + point.y);
    let ink = ink_of(engine, id, usize::from(!is_filled));
    if is_filled {
        let path = outline(engine, &line, |point| put(&matrix, place(point)));
        with_board(engine, id, |board, setter| board.cover(setter, path, &ink));
    } else {
        let path = outline(engine, &line, place);
        with_board(engine, id, |board, setter| {
            board.stroke_path(setter, &path, &ink);
        });
    }
    Ok(Value::Undefined)
}

fn measure(engine: &mut Engine, call: &Call) -> Done<Value> {
    let id = this_canvas(engine, call)?;
    let text = text_argument(engine, call, 0)?;
    let line = lined(engine, id, &text);
    let is_back = is_back(engine, id);
    let state = &holds(engine, id).state;
    let left = line.wide * lead(&state.words[0], is_back);
    let base = rise(&line, &state.words[1]);
    let path = outline(engine, &line, |point| dot(point.x * 16.0, point.y * 16.0));
    let bounds = path.bounds();
    let side = |side: i32| narrow(f64::from(side)) / 16.0;
    let (ascent, descent) = (line.choice.ascent, line.choice.descent);
    let values = [
        line.wide,
        left - side(bounds.left),
        side(bounds.right) - left,
        ascent - base,
        descent + base,
        -side(bounds.top) - base,
        side(bounds.bottom) + base,
        em(&line).0 - base,
        em(&line).1 + base,
        ascent * 0.8 - base,
        -base,
        -descent - base,
    ];
    let values = values.into_iter().map(number).collect();
    Ok(Value::Object(held(engine, Sort::TextMetrics, values)))
}

fn new_dye(engine: &mut Engine, sort: Sort, dye: Dye) -> Value {
    let object = held(engine, sort, Vec::new());
    world(engine).dyes.insert(object, dye);
    Value::Object(object)
}

fn new_blend(engine: &mut Engine, way: Way) -> Value {
    let dye = Dye {
        ink: Ink::Plain(Rgba::CLEAR),
        way: Some((way, Vec::new())),
        is_open: true,
    };
    new_dye(engine, Sort::CanvasGradient, dye)
}

pub static GRADIENT: &[Native] = &[method("addColorStop", 2, |e, c| {
    let own = this_held(e, c, Sort::CanvasGradient)?;
    let given = e.argument(c, 0);
    let at = e.to_number(given)?;
    if !at.is_finite() {
        return Err(e.wrong("The place is not a number"));
    }
    let text = text_argument(e, c, 1)?;
    if !(0.0..=1.0).contains(&at) {
        return Err(fail(
            e,
            "IndexSizeError",
            "The place is not between 0 and 1",
        ));
    }
    let Some(color) = color(&text, Rgba::from_hex(0xFF00_0000)) else {
        return Err(fail(e, "SyntaxError", "This is not a color"));
    };
    let at = narrow(at);
    if let Some(Dye {
        way: Some((_, stops)),
        ..
    }) = world(e).dyes.get_mut(&own)
        && stops.len() < MOST_STOPS
    {
        let place = stops.partition_point(|stop| stop.0 <= at);
        stops.insert(place, (at, color));
    }
    Ok(Value::Undefined)
})];

pub static PATTERN: &[Native] = &[method("setTransform", 0, |e, c| {
    let own = this_held(e, c, Sort::CanvasPattern)?;
    let given = e.argument(c, 0);
    let place = matrix_of(e, given)?.unwrap_or(Matrix::SAME);
    if let Some(Dye {
        ink: Ink::Tiles(tiles),
        ..
    }) = world(e).dyes.get_mut(&own)
    {
        tiles.place = place;
    }
    Ok(Value::Undefined)
})];

fn whole_argument(engine: &mut Engine, call: &Call, place: usize) -> Done<i32> {
    let value = engine.argument(call, place);
    let value = engine.to_number(value)?;
    if !value.is_finite() || value.abs() >= 2_147_483_648.0 {
        return Err(engine.wrong("The number is not finite or too large"));
    }
    Ok(numbers::to_i32(value))
}

fn part(engine: &mut Engine, call: &Call, first: usize) -> Done<PixelRect> {
    let mut sides = [0; 4];
    for (place, side) in sides.iter_mut().enumerate() {
        *side = whole_argument(engine, call, first + place)?.clamp(-1_000_000, 1_000_000);
    }
    let [x, y, wide, high] = sides;
    if wide == 0 || high == 0 {
        return Err(fail(engine, "IndexSizeError", "The size is 0"));
    }
    Ok(PixelRect {
        left: x.min(x + wide),
        top: y.min(y + high),
        right: x.max(x + wide),
        bottom: y.max(y + high),
    })
}

fn new_data(engine: &mut Engine, size: (i32, i32), data: Value) -> Value {
    let values = [
        Value::Number(size.0.into()),
        Value::Number(size.1.into()),
        data,
        string(engine, "srgb"),
    ];
    Value::Object(held(engine, Sort::ImageData, values.into()))
}

fn blank_data(engine: &mut Engine, size: (i32, i32)) -> Done<Value> {
    let bytes = usize::try_from(i64::from(size.0) * i64::from(size.1) * 4).unwrap_or(0);
    if bytes == 0 {
        return Err(fail(engine, "IndexSizeError", "The size is 0"));
    }
    if !engine.heap.has_room(bytes) {
        return Err(engine.out_of_range("The picture is too large"));
    }
    let data = engine.clamped_array(alloc::vec![0; bytes]);
    Ok(new_data(engine, size, data))
}

pub fn construct_data(engine: &mut Engine, call: &Call) -> Done<Value> {
    let first = engine.argument(call, 0);
    if first.object().is_none() {
        if call.count < 2 {
            return Err(engine.wrong("This needs two sizes"));
        }
        let sides = [
            whole_argument(engine, call, 0)?,
            whole_argument(engine, call, 1)?,
        ];
        let [wide, high] = sides.map(|side| side.clamp(0, 1_000_000));
        return blank_data(engine, (wide, high));
    }
    let length = engine.view_bytes(first)?.len();
    let wide = numbers::to_i32(number_argument(engine, call, 1)?);
    let row = usize::try_from(wide).unwrap_or(0) * 4;
    if length == 0 || !length.is_multiple_of(4) {
        return Err(fail(engine, "InvalidStateError", "The sizes do not fit"));
    }
    if row == 0 || !length.is_multiple_of(row) {
        return Err(fail(engine, "IndexSizeError", "The sizes do not fit"));
    }
    let high = i32::try_from(length / row).unwrap_or(0);
    if call.count > 2
        && engine.argument(call, 2) != Value::Undefined
        && numbers::to_i32(number_argument(engine, call, 2)?) != high
    {
        return Err(fail(engine, "IndexSizeError", "The sizes do not fit"));
    }
    Ok(new_data(engine, (wide, high), first))
}

fn must_be_open(engine: &mut Engine, id: NodeId) -> Done<()> {
    if holds(engine, id).is_open {
        return Ok(());
    }
    let text = "The canvas holds a picture from another site";
    Err(fail(engine, "SecurityError", text))
}

fn whole_number(value: Value) -> i32 {
    match value {
        Value::Number(number) => numbers::to_i32(number),
        _ => 0,
    }
}

fn put_data(engine: &mut Engine, call: &Call) -> Done<Value> {
    let id = this_canvas(engine, call)?;
    let given = engine.argument(call, 0);
    let Some(data) = given
        .object()
        .filter(|object| sort_of(engine, *object) == Some(Sort::ImageData))
    else {
        return Err(engine.wrong("This is not an ImageData"));
    };
    let at = [
        whole_argument(engine, call, 1)?,
        whole_argument(engine, call, 2)?,
    ];
    let [x, y] = at.map(|side| side.clamp(-1_000_000, 1_000_000));
    let size = [inside(engine, data, 0), inside(engine, data, 1)].map(whole_number);
    let whole = PixelRect {
        left: 0,
        top: 0,
        right: size[0],
        bottom: size[1],
    };
    let dirty = if call.count >= 7 {
        for place in 3..7 {
            whole_argument(engine, call, place)?;
        }
        match part(engine, call, 3) {
            Ok(part) => part.intersect(whole),
            Err(Thrown::Stop(stop)) => return Err(Thrown::Stop(stop)),
            Err(_) => PixelRect::default(),
        }
    } else {
        whole
    };
    let pixels = inside(engine, data, 2);
    let pixels = engine.view_bytes(pixels)?;
    engine.spend(pixels.len() as u64 / 32);
    holds(engine, id).write(&pixels, size[0], (x, y), dirty);
    Ok(Value::Undefined)
}

pub static CONTEXT: &[Native] = &[
    method("get canvas", 0, |e, c| {
        let own = this_held(e, c, Sort::CanvasRenderingContext2D)?;
        Ok(inside(e, own, 0))
    }),
    method("save", 0, |e, c| {
        this(e, c)?.save();
        Ok(Value::Undefined)
    }),
    method("restore", 0, |e, c| {
        this(e, c)?.restore();
        Ok(Value::Undefined)
    }),
    method("reset", 0, |e, c| {
        let id = this_canvas(e, c)?;
        renew(e, id);
        Ok(Value::Undefined)
    }),
    method("isContextLost", 0, |_, _| Ok(Value::Bool(false))),
    method("getContextAttributes", 0, |e, _| {
        let found = Value::Object(e.new_object());
        for (name, value) in [
            ("alpha", true),
            ("desynchronized", false),
            ("willReadFrequently", false),
        ] {
            e.add_value(
                found.object().unwrap_or(e.global),
                name,
                Value::Bool(value),
                choscormobile_script::shape::Flags::ALL,
            );
        }
        Ok(found)
    }),
    method("scale", 2, |e, c| match all(e, c)? {
        Some([x, y]) => bend(e, c, &stretch(x, y)),
        None => Ok(Value::Undefined),
    }),
    method("rotate", 1, |e, c| match all(e, c)? {
        Some([turn]) => bend(e, c, &board::rotation(turn)),
        None => Ok(Value::Undefined),
    }),
    method("translate", 2, |e, c| match all(e, c)? {
        Some([x, y]) => bend(e, c, &shift(x, y)),
        None => Ok(Value::Undefined),
    }),
    method("transform", 6, |e, c| match all(e, c)? {
        Some(parts) => bend(e, c, &flat(parts)),
        None => Ok(Value::Undefined),
    }),
    method("setTransform", 0, set_matrix),
    method("resetTransform", 0, |e, c| {
        this(e, c)?.state.matrix = Matrix::SAME;
        Ok(Value::Undefined)
    }),
    method("getTransform", 0, |e, c| {
        let matrix = this(e, c)?.state.matrix;
        Ok(new_matrix(e, &matrix, Sort::DOMMatrix))
    }),
    method("beginPath", 0, |e, c| {
        this(e, c)?.track = Track::default();
        Ok(Value::Undefined)
    }),
    method("fill", 0, |e, c| {
        let ((steps, is_even), _) = chosen_track(e, c, 0)?;
        let id = this_canvas(e, c)?;
        let ink = ink_of(e, id, 0);
        with_board(e, id, |board, setter| {
            board.fill(setter, &steps, is_even, &ink);
        });
        Ok(Value::Undefined)
    }),
    method("stroke", 0, |e, c| {
        let ((steps, _), _) = chosen_track(e, c, 0)?;
        let id = this_canvas(e, c)?;
        let ink = ink_of(e, id, 1);
        with_board(e, id, |board, setter| board.stroke(setter, &steps, &ink));
        Ok(Value::Undefined)
    }),
    method("clip", 0, |e, c| {
        let ((steps, is_even), _) = chosen_track(e, c, 0)?;
        this(e, c)?.clip(&steps, is_even);
        Ok(Value::Undefined)
    }),
    method("isPointInPath", 2, |e, c| {
        let ((steps, is_even), place) = chosen_track(e, c, 2)?;
        let Some([x, y]) = some(e, c, place)? else {
            return Ok(Value::Bool(false));
        };
        this_canvas(e, c)?;
        Ok(Value::Bool(board::holds(&steps, is_even, dot(x, y))))
    }),
    method("isPointInStroke", 2, |e, c| {
        let ((steps, _), place) = chosen_track(e, c, 2)?;
        let Some([x, y]) = some(e, c, place)? else {
            return Ok(Value::Bool(false));
        };
        Ok(Value::Bool(this(e, c)?.holds_line(&steps, dot(x, y))))
    }),
    method("fillRect", 4, |e, c| {
        let Some([x, y, wide, high]) = all(e, c)? else {
            return Ok(Value::Undefined);
        };
        box_drawn(e, c, [x, y, wide, high], true)
    }),
    method("strokeRect", 4, |e, c| {
        let Some([x, y, wide, high]) = all(e, c)? else {
            return Ok(Value::Undefined);
        };
        box_drawn(e, c, [x, y, wide, high], false)
    }),
    method("clearRect", 4, |e, c| {
        let Some([x, y, wide, high]) = all(e, c)? else {
            return Ok(Value::Undefined);
        };
        let id = this_canvas(e, c)?;
        with_board(e, id, |board, setter| {
            board.clear(setter, dot(x, y), (wide, high));
        });
        Ok(Value::Undefined)
    }),
    method("fillText", 3, |e, c| write(e, c, true)),
    method("strokeText", 3, |e, c| write(e, c, false)),
    method("measureText", 1, measure),
    method("drawImage", 3, draw_picture),
    method("setLineDash", 1, |e, c| {
        let id = this_canvas(e, c)?;
        let mut dashes = Vec::new();
        let mut is_good = true;
        let given = e.argument(c, 0);
        e.each(given, |engine, value| {
            let value = engine.to_number(value)?;
            is_good &= value.is_finite() && value >= 0.0;
            dashes.push(narrow(value));
            Ok(dashes.len() < 256)
        })?;
        if is_good {
            if dashes.len() % 2 == 1 {
                dashes.extend_from_within(..);
            }
            holds(e, id).state.stroke.dashes = dashes;
        }
        Ok(Value::Undefined)
    }),
    method("getLineDash", 0, |e, c| {
        let dashes = this(e, c)?.state.stroke.dashes.clone();
        Ok(e.array(dashes.into_iter().map(number).collect()))
    }),
    method("createLinearGradient", 4, |e, c| match all(e, c)? {
        Some([x, y, to_x, to_y]) => Ok(new_blend(e, Way::Line(dot(x, y), dot(to_x, to_y)))),
        None => Err(e.wrong("The numbers must be finite")),
    }),
    method("createRadialGradient", 6, |e, c| {
        let Some(parts) = all::<6>(e, c)? else {
            return Err(e.wrong("The numbers must be finite"));
        };
        if parts[2] < 0.0 || parts[5] < 0.0 {
            return Err(fail(e, "IndexSizeError", "The radius is less than 0"));
        }
        Ok(new_blend(e, Way::Round(parts)))
    }),
    method("createConicGradient", 3, |e, c| match all(e, c)? {
        Some([from, x, y]) => Ok(new_blend(e, Way::Turn(from, dot(x, y)))),
        None => Err(e.wrong("The numbers must be finite")),
    }),
    method("createPattern", 2, |e, c| {
        let given = e.argument(c, 0);
        let found = source(e, given)?;
        let way = match e.argument(c, 1) {
            Value::Null => String::new(),
            _ => text_argument(e, c, 1)?,
        };
        let repeats = match way.as_str() {
            "" | "repeat" => (true, true),
            "repeat-x" => (true, false),
            "repeat-y" => (false, true),
            "no-repeat" => (false, false),
            _ => return Err(fail(e, "SyntaxError", "This is not a way to repeat")),
        };
        let Some(Source { picture, is_open }) = found else {
            return Ok(Value::Null);
        };
        let size = picture.size();
        if size.width <= 0.0 || size.height <= 0.0 {
            return Ok(Value::Null);
        }
        let setter = page(e).fonts.setter();
        let ink = Ink::Tiles(Tiles {
            picture: board::repeated(setter, &picture, repeats),
            place: Matrix::SAME,
            repeats,
        });
        let dye = Dye {
            ink,
            way: None,
            is_open,
        };
        Ok(new_dye(e, Sort::CanvasPattern, dye))
    }),
    method("createImageData", 1, |e, c| {
        this_canvas(e, c)?;
        let first = e.argument(c, 0);
        if let Value::Object(object) = first
            && sort_of(e, object) == Some(Sort::ImageData)
        {
            let size = [inside(e, object, 0), inside(e, object, 1)].map(whole_number);
            return blank_data(e, (size[0], size[1]));
        }
        if c.count < 2 {
            return Err(e.wrong("This needs an ImageData or two sizes"));
        }
        let sides = [whole_argument(e, c, 0)?, whole_argument(e, c, 1)?];
        let [wide, high] = sides.map(|side| side.saturating_abs().min(1_000_000));
        blank_data(e, (wide, high))
    }),
    method("getImageData", 4, |e, c| {
        let id = this_canvas(e, c)?;
        let area = part(e, c, 0)?;
        must_be_open(e, id)?;
        let size = (area.width(), area.height());
        let bytes = i64::from(size.0) * i64::from(size.1) * 4;
        if !e
            .heap
            .has_room(usize::try_from(bytes).unwrap_or(usize::MAX))
        {
            return Err(e.out_of_range("The picture is too large"));
        }
        let data = holds(e, id).read(area);
        e.spend(data.len() as u64 / 32);
        let data = e.clamped_array(data);
        Ok(new_data(e, size, data))
    }),
    method("putImageData", 3, put_data),
];

fn box_drawn(engine: &mut Engine, call: &Call, sides: [f32; 4], is_filled: bool) -> Done<Value> {
    let id = this_canvas(engine, call)?;
    let [x, y, wide, high] = sides;
    if is_filled && (wide == 0.0 || high == 0.0) || wide == 0.0 && high == 0.0 {
        return Ok(Value::Undefined);
    }
    let ink = ink_of(engine, id, usize::from(!is_filled));
    let mut track = Track::default();
    track.extend(&holds(engine, id).state.matrix, &boxed(x, y, wide, high));
    with_board(engine, id, |board, setter| {
        if is_filled {
            board.fill(setter, &track.steps, false, &ink);
        } else {
            board.stroke(setter, &track.steps, &ink);
        }
    });
    Ok(Value::Undefined)
}

fn context(engine: &mut Engine, call: &Call) -> Done<Value> {
    let id = this_node(engine, call)?;
    let kind = text_argument(engine, call, 0)?;
    if kind != "2d" {
        return Ok(Value::Null);
    }
    let Some(own) = call.this.object() else {
        return Ok(Value::Null);
    };
    holds(engine, id);
    let canvas = call.this;
    Ok(same_object(engine, own, Key::Extra, |engine| {
        let values = Vec::from([canvas]);
        held(engine, Sort::CanvasRenderingContext2D, values)
    }))
}

fn file(engine: &mut Engine, id: NodeId) -> Done<Option<Vec<u8>>> {
    must_be_open(engine, id)?;
    let board = holds(engine, id);
    let size = board.size;
    if size.0 == 0 || size.1 == 0 {
        return Ok(None);
    }
    let data = board.read(PixelRect {
        left: 0,
        top: 0,
        right: size.0,
        bottom: size.1,
    });
    engine.spend(data.len() as u64 / 4);
    Ok(Some(board::png(size, &data)))
}

pub static CANVAS: &[Native] = &[
    method("getContext", 1, context),
    method("toDataURL", 0, |e, c| {
        let id = this_node(e, c)?;
        let text = match file(e, id)? {
            Some(file) => format!("data:image/png;base64,{}", base64(&file)),
            None => "data:,".into(),
        };
        Ok(string(e, &text))
    }),
    method("toBlob", 1, |e, c| {
        let id = this_node(e, c)?;
        let work = e.argument(c, 0);
        if !e.is_callable(work) {
            return Err(e.wrong("toBlob needs a function"));
        }
        let blob = match file(e, id)? {
            Some(file) => bytes::new_blob(e, file, "image/png"),
            None => Value::Null,
        };
        timers::add(e, work, Vec::from([blob]), 0.0, false);
        Ok(Value::Undefined)
    }),
];

fn set_side(engine: &mut Engine, call: &Call, name: &str) -> Done<Value> {
    let id = this_node(engine, call)?;
    let missing = if name == "width" { 300 } else { 150 };
    let value = numbers::to_i32(number_argument(engine, call, 0)?);
    let value = if value < 0 { missing } else { value };
    elements::set(engine, id, name, Some(&format!("{value}")))?;
    Ok(Value::Undefined)
}

fn side(engine: &mut Engine, call: &Call, is_across: bool) -> Done<Value> {
    let id = this_node(engine, call)?;
    let (wide, high) = sides(engine, id);
    Ok(Value::Number(if is_across { wide } else { high }.into()))
}

pub static SIDES: &[Native] = &[
    method("get width", 0, |e, c| side(e, c, true)),
    method("get height", 0, |e, c| side(e, c, false)),
    method("set width", 1, |e, c| set_side(e, c, "width")),
    method("set height", 1, |e, c| set_side(e, c, "height")),
];

pub static LOOSE_CANVAS: &[Native] = &[
    method("convertToBlob", 0, |e, c| {
        let id = this_node(e, c)?;
        let blob = match file(e, id)? {
            Some(file) => bytes::new_blob(e, file, "image/png"),
            None => Value::Null,
        };
        bytes::promised(e, blob)
    }),
    method("transferToImageBitmap", 0, |e, c| {
        let id = this_node(e, c)?;
        let board = holds(e, id);
        let (size, picture, is_open) = (board.size, board.picture(), board.is_open);
        let found = new_bitmap(e, size, &picture, None, is_open)?;
        renew(e, id);
        Ok(found)
    }),
];

fn loose(engine: &mut Engine, size: (i32, i32)) -> Done<NodeId> {
    let id = elements::make(engine, "canvas", Space::Html);
    elements::set(engine, id, "width", Some(&format!("{}", size.0)))?;
    elements::set(engine, id, "height", Some(&format!("{}", size.1)))?;
    Ok(id)
}

pub fn construct_loose(engine: &mut Engine, call: &Call) -> Done<Value> {
    let sides = [
        number_argument(engine, call, 0)?,
        number_argument(engine, call, 1)?,
    ];
    let [wide, high] = sides.map(|side| numbers::to_i32(side).max(0));
    let id = loose(engine, (wide, high))?;
    let object = wrap(engine, id);
    let prototype = world(engine).prototype(Sort::OffscreenCanvas);
    if let Value::Object(object) = object {
        engine.set_prototype(object, Some(prototype))?;
    }
    Ok(object)
}

fn new_bitmap(
    engine: &mut Engine,
    size: (i32, i32),
    picture: &Picture,
    from: Option<[f32; 4]>,
    is_open: bool,
) -> Done<Value> {
    let id = loose(engine, size)?;
    let to = [0.0, 0.0, narrow(size.0.into()), narrow(size.1.into())];
    with_board(engine, id, |board, setter| {
        board.image(setter, picture, from.unwrap_or(to), to);
        board.is_open = is_open;
    });
    let canvas = wrap(engine, id);
    let values = [
        Value::Number(size.0.into()),
        Value::Number(size.1.into()),
        canvas,
    ];
    Ok(Value::Object(held(
        engine,
        Sort::ImageBitmap,
        values.into(),
    )))
}

pub static BITMAP: &[Native] = &[method("close", 0, |e, c| {
    let own = this_held(e, c, Sort::ImageBitmap)?;
    for (place, value) in [Value::Number(0.0), Value::Number(0.0), Value::Null]
        .into_iter()
        .enumerate()
    {
        set_inside(e, own, place, value);
    }
    Ok(Value::Undefined)
})];

fn bitmap(engine: &mut Engine, call: &Call) -> Done<Value> {
    let given = engine.argument(call, 0);
    let data = given
        .object()
        .filter(|object| sort_of(engine, *object) == Some(Sort::ImageData));
    let found = if let Some((file, _)) = bytes::of_blob(engine, given) {
        page(engine).picture_in(&file).map(|picture| Source {
            picture,
            is_open: true,
        })
    } else if let Some(data) = data {
        let size = [inside(engine, data, 0), inside(engine, data, 1)].map(whole_number);
        let id = loose(engine, (size[0], size[1]))?;
        let pixels = inside(engine, data, 2);
        let pixels = engine.view_bytes(pixels)?;
        let board = holds(engine, id);
        let whole = PixelRect {
            left: 0,
            top: 0,
            right: size[0],
            bottom: size[1],
        };
        board.write(&pixels, size[0], (0, 0), whole);
        Some(Source {
            picture: board.picture(),
            is_open: true,
        })
    } else {
        source(engine, given)?
    };
    let Some(Source { picture, is_open }) = found else {
        return Err(fail(
            engine,
            "InvalidStateError",
            "The picture can not be read",
        ));
    };
    if call.count >= 5 {
        let part = part(engine, call, 1)?;
        let from = [part.left, part.top, part.width(), part.height()];
        let from = from.map(|side| narrow(side.into()));
        let size = (part.width(), part.height());
        return new_bitmap(engine, size, &picture, Some(from), is_open);
    }
    let size = picture.size();
    let [wide, high] = [size.width, size.height].map(|side| numbers::to_i32(side.into()));
    let size = (wide, high);
    new_bitmap(engine, size, &picture, None, is_open)
}

pub static MAKERS: &[Native] = &[method("createImageBitmap", 1, |e, c| {
    let promise = e.new_promise();
    match bitmap(e, c) {
        Ok(found) => e.resolve(promise, found)?,
        Err(Thrown::Value(reason)) => e.reject(promise, reason),
        Err(thrown) => return Err(thrown),
    }
    Ok(Value::Object(promise))
})];

impl World {
    pub fn paints(&self) -> impl Iterator<Item = Value> {
        self.boards.values().flat_map(|board| {
            let states = board.saved.iter().chain([&board.state]);
            states.flat_map(|state| {
                state.paints.iter().filter_map(|paint| match paint {
                    Paint::Plain(_) => None,
                    Paint::Other(object) => Some(Value::Object(*object)),
                })
            })
        })
    }

    pub fn board_bytes(&self) -> usize {
        let boards = self.boards.values().map(|board| {
            board.bytes() + (board.track.steps.len() + board.saved.len() * 8) * size_of::<Step>()
        });
        let tracks = self
            .tracks
            .values()
            .map(|track| track.steps.len() * size_of::<Step>());
        boards.sum::<usize>() + tracks.sum::<usize>()
    }

    pub fn has_new_boards(&self) -> bool {
        self.boards.values().any(|board| board.is_changed)
    }

    pub fn show_boards(&mut self) {
        for (id, board) in &mut self.boards {
            if core::mem::take(&mut board.is_changed) {
                self.page.show_board(*id, board.picture());
            }
        }
    }
}
