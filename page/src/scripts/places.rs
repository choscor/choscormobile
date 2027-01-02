use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use choscormobile_script::heap::{ObjectRef, Value};
use choscormobile_script::{Call, Done, Engine, Native, method, numbers};

use super::classes::Sort;
use super::collections;
use super::{
    Action, World, document, drawn, events, held, inside, maybe_wrap, narrow, nodes, number,
    number_argument, option, page, set_inside, string, text_of, this_held, this_node, world,
    wrapped,
};
use crate::css::kinds::{Display, Position, SpaceCollapse, TextCase, Visibility};
use crate::css::properties::Style;
use crate::css::values::Length;
use crate::dom::{Content, Document, NodeId};
use crate::layout::{Fragment, Piece, Point, hides};
use crate::page::Drawn;
use crate::paint::{Area, forward, own_matrix, transforms};
use choscormobile_ui::{Matrix, Point as Dot, Rect, Size as Room};

#[derive(Clone)]
pub struct Place {
    id: NodeId,
    at: Point,
    size: Point,
    own_at: Point,
    own_size: Point,
    border: [f32; 4],
    padding: [f32; 4],
    is_inline: bool,
    reach: Point,
    within: Option<NodeId>,
    is_fixed: bool,
}

#[derive(Default)]
pub struct Places {
    all: Vec<Place>,
    by: BTreeMap<NodeId, Vec<usize>>,
}

#[derive(Clone)]
struct From {
    at: Point,
    matrix: Option<Matrix>,
    within: Option<NodeId>,
    is_fixed: bool,
}

impl Places {
    fn of(drawn: &Drawn) -> Self {
        let mut places = Self::default();
        let from = From {
            at: (0.0, 0.0),
            matrix: None,
            within: None,
            is_fixed: false,
        };
        places.add(drawn, &drawn.root, from);
        places
    }

    fn add(&mut self, drawn: &Drawn, fragment: &Fragment, mut from: From) {
        let held = &drawn.tree.boxes[fragment.id];
        let source = held.source.filter(|_| held.pseudo.is_none());
        let is_box = matches!(fragment.piece, Piece::Box);
        if is_box && held.style.shape.position == Position::Fixed {
            from.is_fixed = true;
            from.within = None;
        }
        if is_box && transforms(&held.style) {
            let own = forward(
                &held.style,
                &Area {
                    at: from.at,
                    size: fragment.size,
                },
            );
            from.matrix = Some(match &from.matrix {
                Some(outer) => outer.after(&own),
                None => own,
            });
        }
        if let Some(id) = source
            && !matches!(fragment.piece, Piece::Wrapper)
        {
            let (at, size) = match &from.matrix {
                Some(matrix) => bounds(matrix, from.at, fragment.size),
                None => (from.at, fragment.size),
            };
            self.by.entry(id).or_default().push(self.all.len());
            self.all.push(Place {
                id,
                at,
                size,
                own_at: from.at,
                own_size: fragment.size,
                border: fragment.border,
                padding: fragment.padding,
                is_inline: !is_box,
                reach: fragment.reach,
                within: from.within,
                is_fixed: from.is_fixed,
            });
            if is_box && hides(&held.style) {
                from.within = Some(id);
            }
        }
        for child in &fragment.children {
            let at = (from.at.0 + child.at.0, from.at.1 + child.at.1);
            self.add(drawn, &child.fragment, From { at, ..from.clone() });
        }
    }

    fn of_node(&self, id: NodeId) -> impl Iterator<Item = &Place> {
        let places = self.by.get(&id).into_iter().flatten();
        places.map(|place| &self.all[*place])
    }
}

fn bounds(matrix: &Matrix, at: Point, size: Point) -> (Point, Point) {
    let area = Rect {
        origin: Dot { x: at.0, y: at.1 },
        size: Room {
            width: size.0,
            height: size.1,
        },
    };
    matrix.bounds(area).map_or((at, size), |area| {
        let Rect { origin, size } = area;
        ((origin.x, origin.y), (size.width, size.height))
    })
}

pub fn places(engine: &mut Engine) -> Rc<Places> {
    let drawn = drawn(engine);
    let world = world(engine);
    let now = (world.page.document.changes(), world.page.choices());
    if let Some((at, known)) = &world.places
        && *at == now
    {
        return Rc::clone(known);
    }
    let places = Rc::new(Places::of(&drawn));
    world.places = Some((now, Rc::clone(&places)));
    places
}

fn in_view(engine: &mut Engine, places: &Places, place: &Place) -> Point {
    let world = world(engine);
    let mut at = place.at;
    if !place.is_fixed {
        at = (at.0 - world.scroll.0, at.1 - world.scroll.1);
    }
    let mut within = place.within;
    while let Some(id) = within {
        let by = world.scrolls.get(&id).copied().unwrap_or_default();
        at = (at.0 - by.0, at.1 - by.1);
        within = places.of_node(id).next().and_then(|place| place.within);
    }
    at
}

fn rects(engine: &mut Engine, id: NodeId) -> Vec<(Point, Point)> {
    if !nodes::is_connected(document(engine), id) {
        return Vec::new();
    }
    let places = places(engine);
    let all = places.of_node(id);
    all.map(|place| (in_view(engine, &places, place), place.size))
        .collect()
}

fn whole(rects: &[(Point, Point)]) -> Option<(Point, Point)> {
    let ends = |(at, size): &(Point, Point)| (*at, (at.0 + size.0, at.1 + size.1));
    let (from, to) = rects.iter().map(ends).reduce(|one, two| {
        (
            (one.0.0.min(two.0.0), one.0.1.min(two.0.1)),
            (one.1.0.max(two.1.0), one.1.1.max(two.1.1)),
        )
    })?;
    Some((from, (to.0 - from.0, to.1 - from.1)))
}

pub fn holders(engine: &mut Engine, id: NodeId) -> Vec<NodeId> {
    let places = places(engine);
    let above = |id: NodeId| places.of_node(id).next().and_then(|place| place.within);
    core::iter::successors(above(id), |id| above(*id)).collect()
}

pub fn rect(engine: &mut Engine, (at, size): (Point, Point)) -> Value {
    let values = [at.0, at.1, size.0, size.1].map(number);
    Value::Object(held(engine, Sort::DOMRect, Vec::from(values)))
}

pub fn view_rect(engine: &mut Engine, id: NodeId) -> Option<(Point, Point)> {
    whole(&rects(engine, id))
}

pub fn whole_of(engine: &mut Engine, id: NodeId) -> Value {
    let rects = rects(engine, id);
    rect(engine, whole(&rects).unwrap_or_default())
}

pub fn parts_of(engine: &mut Engine, id: NodeId) -> Value {
    let rects = rects(engine, id);
    let rects: Vec<Value> = rects.into_iter().map(|part| rect(engine, part)).collect();
    Value::Object(collections::simple(engine, Sort::DOMRectList, &rects))
}

fn place_of(engine: &mut Engine, id: NodeId) -> Option<Place> {
    if !nodes::is_connected(document(engine), id) {
        return None;
    }
    places(engine).of_node(id).next().cloned()
}

fn is_top(engine: &mut Engine, id: NodeId) -> bool {
    super::documents::top(document(engine), Document::ROOT) == Some(id)
}

fn is_body(engine: &mut Engine, id: NodeId) -> bool {
    super::documents::body(engine) == Some(id)
}

pub fn inner_size(engine: &mut Engine, id: NodeId) -> Option<(Point, Point)> {
    let place = place_of(engine, id)?;
    if place.is_inline {
        return None;
    }
    let (width, height) = place.own_size;
    let edge = |one: usize, two: usize| {
        place.border[one] + place.border[two] + place.padding[one] + place.padding[two]
    };
    Some(((width - edge(1, 3), height - edge(0, 2)), (width, height)))
}

pub fn transform_of(engine: &mut Engine, id: NodeId, style: &Style) -> String {
    if style.effects.transform.is_empty() {
        return "none".into();
    }
    let size = place_of(engine, id).map_or((0.0, 0.0), |place| place.own_size);
    let Matrix([across, down, _]) = own_matrix(style, size);
    let [first, third, fifth] = across;
    let [second, fourth, sixth] = down;
    alloc::format!("matrix({first}, {second}, {third}, {fourth}, {fifth}, {sixth})")
}

#[derive(Clone, Copy)]
enum Size {
    Offset,
    Client,
    Scroll,
}

fn size(engine: &mut Engine, id: NodeId, kind: Size) -> Point {
    let view = world(engine).page.view();
    let is_top = is_top(engine, id);
    if is_top && matches!(kind, Size::Client) {
        return view;
    }
    let Some(place) = place_of(engine, id) else {
        return (0.0, 0.0);
    };
    let (width, height) = place.own_size;
    let [top, right, bottom, left] = place.border;
    let inner = (width - left - right, height - top - bottom);
    match kind {
        Size::Offset => {
            let places = places(engine);
            let parts: Vec<(Point, Point)> = places
                .of_node(id)
                .map(|place| (place.at, place.own_size))
                .collect();
            whole(&parts).map_or((0.0, 0.0), |(_, size)| size)
        }
        Size::Client => inner,
        Size::Scroll => {
            let least = if is_top { view } else { inner };
            let reach = (place.reach.0 - left, place.reach.1 - top);
            (reach.0.max(least.0), reach.1.max(least.1))
        }
    }
}

fn sized(engine: &mut Engine, call: &Call, kind: Size, is_across: bool) -> Done<Value> {
    let id = this_node(engine, call)?;
    let (width, height) = size(engine, id, kind);
    let found = if is_across { width } else { height };
    Ok(rounded(found))
}

fn rounded(value: f32) -> Value {
    Value::Number(choscormobile_math::round(value.into()))
}

fn border(engine: &mut Engine, call: &Call, side: usize) -> Done<Value> {
    let id = this_node(engine, call)?;
    let place = place_of(engine, id);
    Ok(rounded(place.map_or(0.0, |place| place.border[side])))
}

fn offset_parent(engine: &mut Engine, id: NodeId) -> Option<NodeId> {
    if is_body(engine, id) || is_top(engine, id) || place_of(engine, id)?.is_fixed {
        return None;
    }
    let drawn = drawn(engine);
    let held = document(engine);
    let mut up = held.shown_up(id).skip(1);
    up.find(|at| {
        if held.told(*at, id) != *at {
            return false;
        }
        let element = held.element(*at);
        let is_cell = |name: &str| element.is_some_and(|element| element.is(name));
        is_cell("body")
            || ["td", "th", "table"].into_iter().any(is_cell)
            || drawn
                .styles
                .of(*at)
                .is_some_and(|style| style.shape.position != Position::Static)
    })
}

pub fn inset(engine: &mut Engine, id: NodeId, name: &str, style: &Style) -> Option<f32> {
    let place = place_of(engine, id)?;
    let holder = match style.shape.position {
        Position::Absolute => places_above(engine, id),
        Position::Fixed => None,
        _ => return None,
    };
    let (at, size) = match holder {
        Some(holder) => {
            let [top, right, bottom, left] = holder.border;
            let (width, height) = holder.own_size;
            (
                (holder.at.0 + left, holder.at.1 + top),
                (width - left - right, height - top - bottom),
            )
        }
        None => ((0.0, 0.0), page(engine).view()),
    };
    let shape = &style.shape;
    let margin = |margin: &Option<Length>| {
        let margin = margin
            .as_ref()
            .and_then(|margin| margin.at_known(Some(size.0)));
        margin.unwrap_or(0.0)
    };
    Some(match name {
        "top" => place.at.1 - at.1 - margin(&shape.margin_top),
        "left" => place.at.0 - at.0 - margin(&shape.margin_left),
        "right" => at.0 + size.0 - place.at.0 - place.own_size.0 - margin(&shape.margin_right),
        _ => at.1 + size.1 - place.at.1 - place.own_size.1 - margin(&shape.margin_bottom),
    })
}

fn places_above(engine: &mut Engine, id: NodeId) -> Option<Place> {
    let drawn = drawn(engine);
    let held = document(engine);
    let holder = held.shown_up(id).skip(1).find(|at| {
        drawn
            .styles
            .of(*at)
            .is_some_and(|style| style.shape.position != Position::Static || transforms(style))
    })?;
    place_of(engine, holder)
}

fn offset(engine: &mut Engine, call: &Call, is_across: bool) -> Done<Value> {
    let id = this_node(engine, call)?;
    let Some(place) = place_of(engine, id) else {
        return Ok(Value::Number(0.0));
    };
    let parent = offset_parent(engine, id);
    let is_in_body = parent.is_some_and(|parent| is_body(engine, parent));
    let from = match parent.filter(|_| !is_in_body) {
        Some(parent) => place_of(engine, parent).map_or((0.0, 0.0), |parent| {
            (
                parent.own_at.0 + parent.border[3],
                parent.own_at.1 + parent.border[0],
            )
        }),
        None => (0.0, 0.0),
    };
    Ok(rounded(if is_across {
        place.own_at.0 - from.0
    } else {
        place.own_at.1 - from.1
    }))
}

fn scrolled(engine: &mut Engine, id: NodeId) -> Point {
    if is_top(engine, id) {
        return world(engine).scroll;
    }
    world(engine).scrolls.get(&id).copied().unwrap_or_default()
}

pub fn scroll_to(engine: &mut Engine, id: Option<NodeId>, to: Point) {
    let holder = match id {
        Some(id) if is_top(engine, id) => None,
        holder => holder,
    };
    let (most, now) = match holder {
        None => {
            let drawn = drawn(engine);
            let view = page(engine).view();
            let reach = drawn.root.reach;
            let most = (reach.0 - view.0, reach.1 - view.1);
            (most, world(engine).scroll)
        }
        Some(id) => {
            let (all, inner) = (
                size(engine, id, Size::Scroll),
                size(engine, id, Size::Client),
            );
            ((all.0 - inner.0, all.1 - inner.1), scrolled(engine, id))
        }
    };
    let to = (
        to.0.clamp(0.0, most.0.max(0.0)),
        to.1.clamp(0.0, most.1.max(0.0)),
    );
    if to == now {
        return;
    }
    let World {
        scroll,
        scrolls,
        actions,
        ..
    } = world(engine);
    match holder {
        None => *scroll = to,
        Some(id) => {
            scrolls.insert(id, to);
        }
    }
    actions.push(Action::Scroll(holder, to));
    super::stage::has_scrolled(engine, holder);
}

pub fn scroll_arguments(engine: &mut Engine, call: &Call, now: Point) -> Done<Point> {
    let first = engine.argument(call, 0);
    if let Value::Object(_) = first {
        let mut to = now;
        for (name, part) in [("left", &mut to.0), ("top", &mut to.1)] {
            let value = option(engine, first, name)?;
            if value != Value::Undefined {
                *part = narrow(engine.to_number(value)?);
            }
        }
        return Ok(to);
    }
    if call.count == 0 {
        return Ok(now);
    }
    Ok((
        narrow(number_argument(engine, call, 0)?),
        narrow(number_argument(engine, call, 1)?),
    ))
}

fn scroll_by_call(engine: &mut Engine, call: &Call, adds: bool) -> Done<Value> {
    let id = this_node(engine, call)?;
    let now = scrolled(engine, id);
    let base = if adds { (0.0, 0.0) } else { now };
    let to = scroll_arguments(engine, call, base)?;
    let to = if adds {
        (now.0 + to.0, now.1 + to.1)
    } else {
        to
    };
    scroll_to(engine, Some(id), to);
    Ok(Value::Undefined)
}

pub static ELEMENT: &[Native] = &[
    method("getBoundingClientRect", 0, |e, c| {
        let id = this_node(e, c)?;
        Ok(whole_of(e, id))
    }),
    method("getClientRects", 0, |e, c| {
        let id = this_node(e, c)?;
        Ok(parts_of(e, id))
    }),
    method("get clientWidth", 0, |e, c| sized(e, c, Size::Client, true)),
    method("get clientHeight", 0, |e, c| {
        sized(e, c, Size::Client, false)
    }),
    method("get clientTop", 0, |e, c| border(e, c, 0)),
    method("get clientLeft", 0, |e, c| border(e, c, 3)),
    method("get scrollWidth", 0, |e, c| sized(e, c, Size::Scroll, true)),
    method("get scrollHeight", 0, |e, c| {
        sized(e, c, Size::Scroll, false)
    }),
    method("get scrollTop", 0, |e, c| {
        let id = this_node(e, c)?;
        Ok(number(scrolled(e, id).1))
    }),
    method("get scrollLeft", 0, |e, c| {
        let id = this_node(e, c)?;
        Ok(number(scrolled(e, id).0))
    }),
    method("set scrollTop", 1, |e, c| {
        let id = this_node(e, c)?;
        let to = narrow(number_argument(e, c, 0)?);
        let now = scrolled(e, id);
        scroll_to(e, Some(id), (now.0, to));
        Ok(Value::Undefined)
    }),
    method("set scrollLeft", 1, |e, c| {
        let id = this_node(e, c)?;
        let to = narrow(number_argument(e, c, 0)?);
        let now = scrolled(e, id);
        scroll_to(e, Some(id), (to, now.1));
        Ok(Value::Undefined)
    }),
    method("scroll", 0, |e, c| scroll_by_call(e, c, false)),
    method("scrollTo", 0, |e, c| scroll_by_call(e, c, false)),
    method("scrollBy", 0, |e, c| scroll_by_call(e, c, true)),
    method("scrollIntoView", 0, |e, c| {
        let id = this_node(e, c)?;
        let options = e.argument(c, 0);
        let block = option(e, options, "block")?;
        let block = if block == Value::Undefined {
            String::from(if options == Value::Bool(false) {
                "end"
            } else {
                "start"
            })
        } else {
            text_of(e, block)?
        };
        into_view(e, id, &block);
        Ok(Value::Undefined)
    }),
    method("checkVisibility", 0, |e, c| {
        let id = this_node(e, c)?;
        let drawn = drawn(e);
        let style = drawn.styles.of(id);
        let is_shown = style.is_some_and(|style| style.shape.display != Display::None);
        Ok(Value::Bool(
            is_shown && nodes::is_connected(document(e), id),
        ))
    }),
];

fn into_view(engine: &mut Engine, id: NodeId, block: &str) {
    let places = places(engine);
    let Some(place) = places.of_node(id).next() else {
        return;
    };
    let mut holder = place.within;
    while let Some(outer) = holder {
        let Some(held) = places.of_node(outer).next() else {
            break;
        };
        let at = (place.at.0 - held.at.0, place.at.1 - held.at.1);
        let now = scrolled(engine, outer);
        let room = held.own_size.1;
        scroll_to(
            engine,
            Some(outer),
            (now.0, lined(at.1, place.size.1, room, now.1, block)),
        );
        holder = held.within;
    }
    let at = in_view(engine, &places, place);
    let now = world(engine).scroll;
    let room = page(engine).view().1;
    let down = lined(at.1 + now.1, place.size.1, room, now.1, block);
    scroll_to(engine, None, (now.0, down));
}

fn lined(at: f32, size: f32, room: f32, now: f32, block: &str) -> f32 {
    match block {
        "center" => at - (room - size) / 2.0,
        "end" => at + size - room,
        "nearest" if at >= now && at + size <= now + room => now,
        "nearest" if at > now => at + size - room,
        _ => at,
    }
}

pub static HTML: &[Native] = &[
    method("get offsetWidth", 0, |e, c| sized(e, c, Size::Offset, true)),
    method("get offsetHeight", 0, |e, c| {
        sized(e, c, Size::Offset, false)
    }),
    method("get offsetTop", 0, |e, c| offset(e, c, false)),
    method("get offsetLeft", 0, |e, c| offset(e, c, true)),
    method("get offsetParent", 0, |e, c| {
        let id = this_node(e, c)?;
        let found = offset_parent(e, id);
        Ok(maybe_wrap(e, found))
    }),
];

fn picture_side(engine: &mut Engine, call: &Call, is_across: bool, is_own: bool) -> Done<Value> {
    let id = this_node(engine, call)?;
    if !is_own && let Some(place) = place_of(engine, id) {
        let (width, height) = place.own_size;
        return Ok(rounded(if is_across { width } else { height }));
    }
    if !is_own {
        let name = if is_across { "width" } else { "height" };
        let given = super::elements::attribute(engine, id, name);
        if let Some(given) = given.and_then(|text| text.trim().parse::<f64>().ok()) {
            return Ok(Value::Number(given));
        }
    }
    let (width, height) = page(engine).natural_size(id).unwrap_or_default();
    Ok(rounded(if is_across { width } else { height }))
}

fn corner(engine: &mut Engine, call: &Call, is_across: bool) -> Done<Value> {
    let id = this_node(engine, call)?;
    let (x, y) = place_of(engine, id).map_or((0.0, 0.0), |place| place.own_at);
    Ok(rounded(if is_across { x } else { y }))
}

pub static IMAGE: &[Native] = &[
    method("get x", 0, |e, c| corner(e, c, true)),
    method("get y", 0, |e, c| corner(e, c, false)),
    method("get width", 0, |e, c| picture_side(e, c, true, false)),
    method("get height", 0, |e, c| picture_side(e, c, false, false)),
    method("set width", 1, |e, c| set_side(e, c, "width")),
    method("set height", 1, |e, c| set_side(e, c, "height")),
    method("get naturalWidth", 0, |e, c| picture_side(e, c, true, true)),
    method("get naturalHeight", 0, |e, c| {
        picture_side(e, c, false, true)
    }),
    method("get complete", 0, |e, c| {
        let id = this_node(e, c)?;
        Ok(Value::Bool(page(e).is_settled(id)))
    }),
    method("get currentSrc", 0, |e, c| {
        let id = this_node(e, c)?;
        let source = page(e).source_of(id).unwrap_or_default();
        Ok(string(e, &source))
    }),
    method("decode", 0, |e, _| {
        let promise = e.new_promise();
        e.resolve(promise, Value::Undefined)?;
        Ok(Value::Object(promise))
    }),
];

fn set_side(engine: &mut Engine, call: &Call, name: &str) -> Done<Value> {
    let id = this_node(engine, call)?;
    let value = number_argument(engine, call, 0)?;
    let text = alloc::format!("{}", numbers::to_i32(value));
    super::elements::set(engine, id, name, Some(&text))?;
    Ok(Value::Undefined)
}

fn sides(engine: &mut Engine, call: &Call) -> Done<[f64; 4]> {
    let object = match this_held(engine, call, Sort::DOMRect) {
        Ok(object) => object,
        Err(_) => this_held(engine, call, Sort::DOMRectReadOnly)?,
    };
    Ok(
        [0, 1, 2, 3].map(|place| match inside(engine, object, place) {
            Value::Number(number) => number,
            _ => 0.0,
        }),
    )
}

pub static RECT: &[Native] = &[
    method("get left", 0, |e, c| {
        sides(e, c).map(|[x, _, width, _]| Value::Number(x.min(x + width)))
    }),
    method("get right", 0, |e, c| {
        sides(e, c).map(|[x, _, width, _]| Value::Number(x.max(x + width)))
    }),
    method("get top", 0, |e, c| {
        sides(e, c).map(|[_, y, _, height]| Value::Number(y.min(y + height)))
    }),
    method("get bottom", 0, |e, c| {
        sides(e, c).map(|[_, y, _, height]| Value::Number(y.max(y + height)))
    }),
    method("toJSON", 0, |e, c| {
        let made = e.new_object();
        for name in [
            "x", "y", "width", "height", "top", "right", "bottom", "left",
        ] {
            let atom = e.heap.atoms.intern(name);
            let value = e.get(c.this, atom)?;
            e.put(made, name, value)?;
        }
        Ok(Value::Object(made))
    }),
];

fn set_rect(engine: &mut Engine, call: &Call, place: usize) -> Done<Value> {
    let object = this_held(engine, call, Sort::DOMRect)?;
    let value = number_argument(engine, call, 0)?;
    set_inside(engine, object, place, Value::Number(value));
    Ok(Value::Undefined)
}

fn get_rect(engine: &mut Engine, call: &Call, place: usize) -> Done<Value> {
    let object = this_held(engine, call, Sort::DOMRect)?;
    Ok(inside(engine, object, place))
}

pub static OPEN_RECT: &[Native] = &[
    method("get x", 0, |e, c| get_rect(e, c, 0)),
    method("get y", 0, |e, c| get_rect(e, c, 1)),
    method("get width", 0, |e, c| get_rect(e, c, 2)),
    method("get height", 0, |e, c| get_rect(e, c, 3)),
    method("set x", 1, |e, c| set_rect(e, c, 0)),
    method("set y", 1, |e, c| set_rect(e, c, 1)),
    method("set width", 1, |e, c| set_rect(e, c, 2)),
    method("set height", 1, |e, c| set_rect(e, c, 3)),
];

pub static RECT_KINDS: &[Native] = &[method("fromRect", 0, |e, c| {
    let given = e.argument(c, 0);
    let mut values = Vec::new();
    for name in ["x", "y", "width", "height"] {
        let value = option(e, given, name)?;
        let value = if value == Value::Undefined {
            0.0
        } else {
            e.to_number(value)?
        };
        values.push(Value::Number(value));
    }
    Ok(Value::Object(held(e, Sort::DOMRect, values)))
})];

pub fn new_rect(engine: &mut Engine, call: &Call, sort: Sort) -> Done<Value> {
    let mut values = Vec::new();
    for place in 0..4 {
        values.push(Value::Number(number_argument_or_zero(engine, call, place)?));
    }
    Ok(Value::Object(held(engine, sort, values)))
}

fn number_argument_or_zero(engine: &mut Engine, call: &Call, place: usize) -> Done<f64> {
    if place >= call.count {
        return Ok(0.0);
    }
    number_argument(engine, call, place)
}

pub fn box_of(engine: &mut Engine, call: &Call) -> Done<Value> {
    let id = this_node(engine, call)?;
    Ok(whole_of(engine, id))
}

pub fn offset_in(engine: &mut Engine, call: &Call, is_across: bool) -> Done<Value> {
    let Value::Object(event) = call.this else {
        return Err(engine.wrong("Illegal invocation"));
    };
    let name = if is_across { "clientX" } else { "clientY" };
    let at = events::field(engine, event, name);
    let at = narrow(engine.to_number(at)?);
    let target = inside(engine, event, super::fields::TARGET);
    let from = match wrapped(engine, target) {
        Some(id) => view_rect(engine, id).map_or((0.0, 0.0), |(at, _)| at),
        None => (0.0, 0.0),
    };
    Ok(number(at - if is_across { from.0 } else { from.1 }))
}

pub fn elements_at(engine: &mut Engine, call: &Call) -> Done<Vec<NodeId>> {
    let point = (
        narrow(number_argument(engine, call, 0)?),
        narrow(number_argument(engine, call, 1)?),
    );
    Ok(under(engine, point))
}

pub fn under(engine: &mut Engine, point: Point) -> Vec<NodeId> {
    let view = page(engine).view();
    if point.0 < 0.0 || point.1 < 0.0 || point.0 > view.0 || point.1 > view.1 {
        return Vec::new();
    }
    let places = places(engine);
    let mut found: Vec<NodeId> = Vec::new();
    for place in places.all.iter().rev() {
        let at = in_view(engine, &places, place);
        let holds = (at.0..at.0 + place.size.0).contains(&point.0)
            && (at.1..at.1 + place.size.1).contains(&point.1);
        let held = document(engine);
        let id = if held.element(place.id).is_some() {
            Some(place.id)
        } else {
            held.outward(place.id)
        };
        if let Some(id) = id
            && holds
            && !found.contains(&id)
        {
            found.push(id);
        }
    }
    found
}

pub fn shown_text(engine: &mut Engine, id: NodeId) -> String {
    let drawn = drawn(engine);
    let held = document(engine);
    let style = drawn.styles.of(id);
    let is_shown = style.is_some_and(|style| style.shape.display != Display::None);
    if !nodes::is_connected(held, id) || !is_shown {
        return held.text(id);
    }
    let mut out = Shown::default();
    out.add(held, &drawn, id);
    String::from(out.text.trim_matches('\n'))
}

#[derive(Default)]
struct Shown {
    text: String,
    breaks: usize,
    has_space: bool,
}

impl Shown {
    fn push(&mut self, text: &str) {
        if self.breaks > 0 && !self.text.is_empty() {
            for _ in 0..self.breaks {
                self.text.push('\n');
            }
        } else if self.has_space && !self.text.is_empty() {
            self.text.push(' ');
        }
        self.breaks = 0;
        self.has_space = false;
        self.text.push_str(text);
    }

    fn add(&mut self, document: &Document, drawn: &Drawn, id: NodeId) {
        match &document.node(id).content {
            Content::Text(text) => {
                let parent = document.parent(id).and_then(|id| drawn.styles.of(id));
                let Some(style) = parent else {
                    return;
                };
                if style.text.visibility != Visibility::Visible {
                    return;
                }
                let text = match style.text.text_transform {
                    TextCase::Upper => text.to_uppercase(),
                    TextCase::Lower => text.to_lowercase(),
                    _ => text.clone(),
                };
                if style.text.space_collapse != SpaceCollapse::Collapse {
                    if !text.is_empty() {
                        self.push(&text);
                    }
                    return;
                }
                let is_space = |letter: char| letter.is_ascii_whitespace();
                let words: Vec<&str> = text.split_ascii_whitespace().collect();
                if text.starts_with(is_space) {
                    self.has_space = !self.text.ends_with([' ', '\n']) && self.breaks == 0;
                }
                if !words.is_empty() {
                    self.push(&words.join(" "));
                    self.has_space = text.ends_with(is_space);
                }
            }
            Content::Element(element) => {
                let Some(style) = drawn.styles.of(id) else {
                    return;
                };
                let display = style.shape.display;
                if display == Display::None {
                    return;
                }
                if element.is("br") {
                    self.text.push('\n');
                    self.has_space = false;
                    return;
                }
                let is_block = !display.is_inline_level()
                    && !matches!(display, Display::Contents | Display::Cell);
                let breaks = if element.is("p") { 2 } else { 1 };
                if is_block {
                    self.breaks = self.breaks.max(breaks);
                }
                for child in document.children(id) {
                    self.add(document, drawn, child);
                }
                if is_block {
                    self.breaks = self.breaks.max(breaks);
                }
                if display == Display::Cell
                    && document.node(id).next.is_some_and(|next| {
                        core::iter::successors(Some(next), |at| document.node(*at).next)
                            .any(|at| document.element(at).is_some())
                    })
                {
                    self.text.push('\t');
                    self.has_space = false;
                }
            }
            _ => {}
        }
    }
}

pub fn event_target(engine: &mut Engine, point: Point) -> Option<(NodeId, ObjectRef)> {
    let id = under(engine, point).first().copied()?;
    let Value::Object(target) = super::wrap(engine, id) else {
        return None;
    };
    Some((id, target))
}
