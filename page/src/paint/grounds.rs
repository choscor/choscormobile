use alloc::vec::Vec;

use choscormobile_math as math;
use choscormobile_ui::{Blend, Pattern, PixelRect, Point as Dot, Rgba, Shape, Size, Spread};

use super::pen::{Area, Corners, Limit, Pen, to_f32, whole};
use super::shades::length;
use super::{Painter, Shown, View, borders};
use crate::css::kinds::{
    Attachment, BoxPart, Gradient, GradientShape, Image, ImageSize, ObjectFit, Reach, Repeating,
    Stop,
};
use crate::css::properties::Style;
use crate::css::values::Length;
use crate::layout::tree::Natural;

const MOST_TILES: i32 = 20_000;
const MOST_DRAWINGS: i32 = 500;
const MOST_STOPS: usize = 256;
const WHITE: Rgba = Rgba::from_hex(0xFFFF_FFFF);

enum Source<'s> {
    Shown(Shown),
    Gradient(&'s Gradient<Rgba, Length>),
}

pub fn fitted(fit: ObjectFit, natural: (f32, f32), room: (f32, f32)) -> (f32, f32) {
    if natural.0 <= 0.0 || natural.1 <= 0.0 {
        return room;
    }
    let (across, down) = (room.0 / natural.0, room.1 / natural.1);
    let by = |share: f32| (natural.0 * share, natural.1 * share);
    match fit {
        ObjectFit::Fill => room,
        ObjectFit::Contain => by(across.min(down)),
        ObjectFit::Cover => by(across.max(down)),
        ObjectFit::None => natural,
        ObjectFit::ScaleDown => by(across.min(down).min(1.0)),
    }
}

pub fn whole_size(natural: &Natural, room: (f32, f32)) -> (f32, f32) {
    match (natural.width, natural.height, natural.ratio) {
        (Some(width), Some(height), _) => (width, height),
        (Some(width), None, Some(ratio)) => (width, width / ratio),
        (None, Some(height), Some(ratio)) => (height * ratio, height),
        (None, None, Some(ratio)) => fitted(ObjectFit::Contain, (ratio, 1.0), room),
        (width, height, _) => (width.unwrap_or(room.0), height.unwrap_or(room.1)),
    }
}

fn picked<T>(list: &[T], index: usize) -> Option<&T> {
    list.get(index.checked_rem(list.len())?)
}

fn sized(
    size: Option<&ImageSize<Length>>,
    natural: Option<(f32, f32)>,
    room: (f32, f32),
) -> (f32, f32) {
    let plain = natural.unwrap_or(room);
    let ratio = natural
        .filter(|size| size.0 > 0.0 && size.1 > 0.0)
        .map(|size| size.0 / size.1);
    match size {
        None | Some(ImageSize::Fixed(None, None)) => plain,
        Some(ImageSize::Cover) => natural.map_or(room, |own| fitted(ObjectFit::Cover, own, room)),
        Some(ImageSize::Contain) => {
            natural.map_or(room, |own| fitted(ObjectFit::Contain, own, room))
        }
        Some(ImageSize::Fixed(width, height)) => {
            let width = width.as_ref().map(|width| width.at(room.0));
            let height = height.as_ref().map(|height| height.at(room.1));
            match (width, height) {
                (Some(width), Some(height)) => (width, height),
                (Some(width), None) => (width, ratio.map_or(plain.1, |ratio| width / ratio)),
                (None, Some(height)) => (ratio.map_or(plain.0, |ratio| height * ratio), height),
                (None, None) => plain,
            }
        }
    }
}

fn steps(
    kind: Repeating,
    room: f32,
    tile: &mut f32,
    at: &mut f32,
    from: f32,
    to: f32,
) -> (f32, i32) {
    if *tile <= 0.0 {
        return (1.0, 0);
    }
    let mut step = *tile;
    match kind {
        Repeating::None => return (step, 1),
        Repeating::Round => {
            let count = whole(room / *tile).max(1);
            *tile = room / to_f32(count);
            step = *tile;
        }
        Repeating::Space => {
            let count = floor(room / *tile);
            if count < 2 {
                return (step, 1);
            }
            step = (room - *tile) / to_f32(count - 1);
            *at = 0.0;
        }
        Repeating::Repeat => {}
    }
    let back = ceil((*at - from) / step);
    *at -= to_f32(back) * step;
    (step, ceil((to - *at) / step).max(0))
}

#[expect(clippy::cast_possible_truncation)]
fn floor(value: f32) -> i32 {
    math::floor(f64::from(value).clamp(-1e6, 1e6)) as i32
}

#[expect(clippy::cast_possible_truncation)]
fn ceil(value: f32) -> i32 {
    math::ceil(f64::from(value).clamp(-1e6, 1e6)) as i32
}

impl Painter<'_> {
    pub(super) fn grounds(
        &mut self,
        style: &Style,
        boxes: [Area; 3],
        corners: &Corners,
        view: &View,
        is_canvas: bool,
    ) {
        let paint = &style.paint;
        let border = [0, 1, 2, 3].map(|side| match side {
            0 => boxes[1].at.1 - boxes[0].at.1,
            3 => boxes[1].at.0 - boxes[0].at.0,
            1 => boxes[0].at.0 + boxes[0].size.0 - boxes[1].at.0 - boxes[1].size.0,
            _ => boxes[0].at.1 + boxes[0].size.1 - boxes[1].at.1 - boxes[1].size.1,
        });
        let of = |part: BoxPart| match part {
            _ if is_canvas => (boxes[0], *corners),
            BoxPart::Padding => (boxes[1], borders::inner(corners, border)),
            BoxPart::Content | BoxPart::Text => (boxes[2], borders::inner(corners, border)),
            BoxPart::Border | BoxPart::BorderArea => (boxes[0], *corners),
        };
        let count = paint.background_image.len();
        let last = count.saturating_sub(1);
        let clip = picked(&paint.background_clip, last).copied();
        let (area, rounds) = of(clip.unwrap_or(BoxPart::Border));
        if clip != Some(BoxPart::Text) {
            self.flood(&area, &rounds, paint.background_color, view.limit);
        }
        for index in (0..count).rev() {
            let clip = picked(&paint.background_clip, index).copied();
            if clip == Some(BoxPart::Text) {
                continue;
            }
            let (area, rounds) = of(clip.unwrap_or(BoxPart::Border));
            let limit = self.pen.limited(view.limit, &area, &rounds);
            let origin = picked(&paint.background_origin, index).copied();
            let is_fixed = picked(&paint.background_attachment, index) == Some(&Attachment::Fixed);
            let room = match origin.unwrap_or(BoxPart::Padding) {
                _ if is_fixed => self.window,
                BoxPart::Content | BoxPart::Text => boxes[2],
                BoxPart::Border | BoxPart::BorderArea if !is_canvas => boxes[0],
                _ => boxes[1],
            };
            let source = match &paint.background_image[index] {
                Image::None => continue,
                Image::Address(address) => match (self.pictures)(address) {
                    Some(picture) => Source::Shown(picture),
                    None => continue,
                },
                Image::Gradient(gradient) => Source::Gradient(gradient),
            };
            let natural = match &source {
                Source::Shown(Shown::Picture(picture)) => {
                    let size = picture.size();
                    Some((size.width, size.height))
                }
                Source::Shown(Shown::Drawing(drawing)) => {
                    let natural = &drawing.natural;
                    (natural.ratio.is_some() || natural.width.is_some())
                        .then(|| whole_size(natural, room.size))
                }
                Source::Gradient(_) => None,
            };
            let most = match &source {
                Source::Shown(Shown::Drawing(_)) => MOST_DRAWINGS,
                _ => MOST_TILES,
            };
            let mut size = sized(picked(&paint.background_size, index), natural, room.size);
            let (across, down) = picked(&paint.background_repeat, index)
                .copied()
                .unwrap_or((Repeating::Repeat, Repeating::Repeat));
            let place = |list: &[Length], free: f32| {
                picked(list, index).map_or(0.0, |length| length.at(free))
            };
            let mut x = place(&paint.background_x, room.size.0 - size.0);
            let mut y = place(&paint.background_y, room.size.1 - size.1);
            let shown = (
                (area.at.0 - room.at.0, area.at.0 - room.at.0 + area.size.0),
                (area.at.1 - room.at.1, area.at.1 - room.at.1 + area.size.1),
            );
            let (step_x, columns) = steps(
                across,
                room.size.0,
                &mut size.0,
                &mut x,
                shown.0.0,
                shown.0.1,
            );
            let (step_y, rows) =
                steps(down, room.size.1, &mut size.1, &mut y, shown.1.0, shown.1.1);
            if columns.saturating_mul(rows) > most {
                continue;
            }
            for row in 0..rows {
                for column in 0..columns {
                    let tile = Area {
                        at: (
                            room.at.0 + x + step_x * to_f32(column),
                            room.at.1 + y + step_y * to_f32(row),
                        ),
                        size,
                    };
                    self.tile(&source, &tile, limit);
                }
            }
        }
    }

    fn tile(&mut self, source: &Source<'_>, tile: &Area, limit: Limit) {
        match source {
            Source::Shown(shown) => self.shown(shown, tile, limit),
            Source::Gradient(gradient) => {
                let pixels = self.pen.snap(tile);
                if pixels.intersect(limit.area).is_empty() {
                    return;
                }
                let blend = blended(gradient, tile, &self.pen);
                let shape = Shape::Fill { corner: 0 };
                self.pen
                    .add(shape, pixels, WHITE, Some(Pattern::Blend(blend)), limit);
            }
        }
    }

    pub(super) fn flood(&mut self, area: &Area, corners: &Corners, color: Rgba, limit: Limit) {
        let first = corners[0];
        let is_even = corners.iter().all(|corner| *corner == first) && first.0 == first.1;
        if is_even {
            let pixels = self.pen.snap(area);
            let corner = self.pen.whole(first.0);
            self.pen
                .add(Shape::Fill { corner }, pixels, color, None, limit);
        } else {
            let path = self.pen.rounded(area, corners);
            self.pen.path(path, color, limit);
        }
    }
}

fn blended(gradient: &Gradient<Rgba, Length>, area: &Area, pen: &Pen) -> Blend {
    let (width, height) = area.size;
    let pixels: PixelRect = pen.snap(area);
    let (left, top) = (to_f32(pixels.left), to_f32(pixels.top));
    let scale = pen.scale;
    let center = |place: &(Length, Length)| (place.0.at(width), place.1.at(height));
    let dot = |x: f32, y: f32| Dot {
        x: left + x * scale,
        y: top + y * scale,
    };
    match &gradient.shape {
        GradientShape::Line(_) | GradientShape::ToCorner(..) => {
            let (x, y) = direction(&gradient.shape, width, height);
            let reach = (width * x).abs().midpoint((height * y).abs());
            let (middle_x, middle_y) = (width / 2.0, height / 2.0);
            Blend {
                spread: Spread::Linear {
                    from: dot(middle_x - x * reach, middle_y - y * reach),
                    to: dot(middle_x + x * reach, middle_y + y * reach),
                },
                stops: stops(gradient, reach * 2.0),
            }
        }
        GradientShape::Circle(radius, reach, place) => {
            let (x, y) = center(place);
            let radius = radius.as_ref().map_or_else(
                || circle_reach(*reach, (x, y), (width, height)),
                |radius| radius.at(0.0),
            );
            Blend {
                spread: Spread::Radial {
                    center: dot(x, y),
                    from: 0.0,
                    to: (radius * scale).max(0.01),
                },
                stops: stops(gradient, radius),
            }
        }
        GradientShape::Ellipse(radii, reach, place) => {
            let (x, y) = center(place);
            let radii = radii.as_ref().map_or_else(
                || oval_reach(*reach, (x, y), (width, height)),
                |radii| (radii.0.at(width), radii.1.at(height)),
            );
            Blend {
                spread: Spread::Oval {
                    center: dot(x, y),
                    radii: Size {
                        width: (radii.0 * scale).max(0.01),
                        height: (radii.1 * scale).max(0.01),
                    },
                },
                stops: stops(gradient, radii.0),
            }
        }
        GradientShape::Cone(start, place) => {
            let (x, y) = center(place);
            Blend {
                spread: Spread::Angular {
                    center: dot(x, y),
                    start: start - 90.0,
                },
                stops: stops(gradient, 1.0),
            }
        }
    }
}

#[expect(clippy::cast_possible_truncation)]
fn direction(shape: &GradientShape<Length>, width: f32, height: f32) -> (f32, f32) {
    match shape {
        GradientShape::ToCorner(across, down) => {
            let (x, y) = (f32::from(*across), f32::from(*down));
            if x == 0.0 || y == 0.0 {
                return (x, y);
            }
            let whole = length(width, height).max(0.001);
            (x * height / whole, y * width / whole)
        }
        GradientShape::Line(degrees) => {
            let radians = f64::from(*degrees).to_radians();
            (math::sine(radians) as f32, -math::cosine(radians) as f32)
        }
        _ => (0.0, 1.0),
    }
}

fn circle_reach(reach: Reach, (x, y): (f32, f32), (width, height): (f32, f32)) -> f32 {
    let sides = [x.abs(), y.abs(), (width - x).abs(), (height - y).abs()];
    let corners = [
        length(x, y),
        length(width - x, y),
        length(x, height - y),
        length(width - x, height - y),
    ];
    let least = |list: [f32; 4]| list.into_iter().fold(f32::INFINITY, f32::min);
    let most = |list: [f32; 4]| list.into_iter().fold(0.0, f32::max);
    match reach {
        Reach::ClosestSide => least(sides),
        Reach::FarthestSide => most(sides),
        Reach::ClosestCorner => least(corners),
        Reach::FarthestCorner => most(corners),
    }
}

fn oval_reach(reach: Reach, (x, y): (f32, f32), (width, height): (f32, f32)) -> (f32, f32) {
    let near = (
        x.abs().min((width - x).abs()),
        y.abs().min((height - y).abs()),
    );
    let far = (
        x.abs().max((width - x).abs()),
        y.abs().max((height - y).abs()),
    );
    let root = core::f32::consts::SQRT_2;
    match reach {
        Reach::ClosestSide => near,
        Reach::FarthestSide => far,
        Reach::ClosestCorner => (near.0 * root, near.1 * root),
        Reach::FarthestCorner => (far.0 * root, far.1 * root),
    }
}

fn stops(gradient: &Gradient<Rgba, Length>, whole: f32) -> Vec<(f32, Rgba)> {
    let share = |length: &Length| {
        if whole > 0.0 {
            length.at(whole) / whole
        } else {
            0.0
        }
    };
    let mut places: Vec<Option<f32>> = gradient
        .stops
        .iter()
        .map(|stop| stop.place.as_ref().map(share))
        .collect();
    if let Some(first) = places.first_mut() {
        first.get_or_insert(0.0);
    }
    if let Some(last) = places.last_mut() {
        last.get_or_insert(1.0);
    }
    let mut largest = f32::NEG_INFINITY;
    for place in places.iter_mut().flatten() {
        largest = largest.max(*place);
        *place = largest;
    }
    let mut index = 0;
    while index < places.len() {
        if places[index].is_some() {
            index += 1;
            continue;
        }
        let Some(next) = (index..places.len()).find(|next| places[*next].is_some()) else {
            break;
        };
        let before = places[index - 1].unwrap_or(0.0);
        let after = places[next].unwrap_or(1.0);
        let count = to_f32(i32::try_from(next - index + 1).unwrap_or(1));
        for (step, place) in (1_i32..).zip(&mut places[index..next]) {
            *place = Some(before + (after - before) * to_f32(step) / count);
        }
        index = next;
    }
    let places: Vec<f32> = places.into_iter().flatten().collect();
    let found = hinted(&gradient.stops, &places);
    clean(&if gradient.repeats {
        repeated(&found)
    } else {
        found
    })
}

fn hinted(stops: &[Stop<Rgba, Length>], places: &[f32]) -> Vec<(f32, Rgba)> {
    let mut found: Vec<(f32, Rgba)> = Vec::new();
    for (index, (stop, place)) in stops.iter().zip(places).enumerate() {
        if let Some(color) = stop.color {
            found.push((*place, color));
            continue;
        }
        let (Some(before), Some(after)) = (
            found.last().copied(),
            stops.get(index + 1).and_then(|stop| stop.color),
        ) else {
            continue;
        };
        found.push((*place, middle(before.1, after)));
    }
    found
}

const fn middle(one: Rgba, two: Rgba) -> Rgba {
    Rgba {
        red: one.red.midpoint(two.red),
        green: one.green.midpoint(two.green),
        blue: one.blue.midpoint(two.blue),
        alpha: one.alpha.midpoint(two.alpha),
    }
}

fn repeated(found: &[(f32, Rgba)]) -> Vec<(f32, Rgba)> {
    let (Some(first), Some(last)) = (found.first(), found.last()) else {
        return Vec::new();
    };
    let length = last.0 - first.0;
    if length <= 0.000_1 {
        return alloc::vec![*last];
    }
    let mut out = Vec::new();
    let mut shift = -to_f32(ceil(first.0 / length)) * length;
    while shift + first.0 < 1.5 && out.len() < MOST_STOPS {
        out.extend(found.iter().map(|(place, color)| (place + shift, *color)));
        shift += length;
    }
    out
}

fn clean(found: &[(f32, Rgba)]) -> Vec<(f32, Rgba)> {
    let mut out: Vec<(f32, Rgba)> = Vec::new();
    for (index, (place, color)) in found.iter().enumerate() {
        if color.alpha > 0 {
            out.push((*place, *color));
            continue;
        }
        let like =
            |other: Option<&(f32, Rgba)>| other.map(|(_, other)| Rgba { alpha: 0, ..*other });
        let before = index.checked_sub(1).and_then(|index| found.get(index));
        let (before, after) = (like(before), like(found.get(index + 1)));
        if let Some(before) = before {
            out.push((*place, before));
        }
        if let Some(after) = after {
            out.push((*place, after));
        }
    }
    out
}
