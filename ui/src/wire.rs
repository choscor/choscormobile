use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::fmt;

use crate::bend::{Bend, Matrix, Tilt};
use crate::color::{Color, Rgba, Theme};
use crate::drawing::{Cap, Drawing, Join, Outline, Step, Stroke};
use crate::effect::{Blending, Effects};
use crate::geometry::{Insets, Point, Rect, Size};
use crate::icon::Icon;
use crate::motion::{Curve, Pose, Timing, Transition};
use crate::paint::{Gradient, Spread};
use crate::screen::{Event, Press};
use crate::view::{
    Align, Aspect, Axis, Border, Capitals, Columns, Cut, Facing, Field, Fit, Font, Hit, Jump,
    JumpTo, Key, Keyboard, Kind, Layer, Letters, Look, Material, Meaning, Role, Shadow, Shown,
    Snap, Spills, Stick, Style, Submit, TouchUse, View, Weight, Writing,
};

const MOST_DASHES: u8 = 16;
const DEEPEST_VIEW: usize = 64;
const MOST_VIEWS: usize = 20_000;
const LARGEST_LENGTH: f32 = 10_000_000.0;
const LARGEST_FONT: f32 = 300.0;
const MOST_CONTRAST: f32 = 100.0;
const MOST_PERSPECTIVE: f32 = 10.0;
const LARGEST_BLUR: f32 = 200.0;
const MOST_STEPS: usize = 20_000;
const LARGEST_ZOOM: f32 = 10.0;
pub const FIRST_SYSTEM_KEY: u32 = 1 << 31;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WireError {
    CutShort,
    LeftOver,
    TooDeep,
    TooManyViews,
    TooMuchInFrame,
    UnknownKind(u8),
    UnknownIcon(String),
    UnknownProperty(u8),
    UnknownValue { property: u8, value: u8 },
    BadLength { property: u8 },
    BadText,
    NotInFrame,
}

impl fmt::Display for WireError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CutShort | Self::LeftOver | Self::UnknownKind(_) | Self::UnknownProperty(_) => {
                formatter.write_str("the screen's description is damaged")
            }
            Self::UnknownIcon(name) => write!(formatter, "there is no icon '{name}'"),
            Self::TooDeep => write!(formatter, "views are nested more than {DEEPEST_VIEW} deep"),
            Self::TooManyViews => write!(formatter, "a screen holds more than {MOST_VIEWS} views"),
            Self::TooMuchInFrame => formatter
                .write_str("a widget holds too many views, too much text or too many effects"),
            Self::UnknownValue { property, value } => {
                write!(formatter, "property {property} can't be {value}")
            }
            Self::BadLength { property } => {
                write!(
                    formatter,
                    "property {property} needs a length from 0 to {LARGEST_LENGTH}"
                )
            }
            Self::BadText => formatter.write_str("text must be valid UTF-8"),
            Self::NotInFrame => formatter.write_str(
                "a widget can't hold scroll views, text fields, pictures or other widgets",
            ),
        }
    }
}

impl core::error::Error for WireError {}

struct Reader<'a> {
    bytes: &'a [u8],
    left: usize,
    steps: usize,
}

pub fn decode(bytes: &[u8]) -> Result<View, WireError> {
    decode_few(bytes, MOST_VIEWS)
}

pub fn decode_few(bytes: &[u8], most: usize) -> Result<View, WireError> {
    let mut reader = Reader {
        bytes,
        left: most,
        steps: 0,
    };
    let view = reader.view(0)?;
    if reader.bytes.is_empty() {
        Ok(view)
    } else {
        Err(WireError::LeftOver)
    }
}

const fn phase_byte(phase: Press) -> u8 {
    match phase {
        Press::Began => 0,
        Press::Moved => 1,
        Press::Ended => 2,
        Press::Cancelled => 3,
    }
}

pub fn encode(event: &Event) -> Vec<u8> {
    let (kind, key) = match event {
        Event::Tap(key, ..) => (1, key),
        Event::Press(key, _) => (2, key),
        Event::Drag { key, .. } => (3, key),
        Event::Text(key, _) => (4, key),
        Event::Submit(key) => (5, key),
        Event::Focus(key, _) => (6, key),
        Event::Rows { key, .. } => (7, key),
        Event::Hold(key) => (8, key),
        Event::Refresh(key) => (10, key),
        Event::Measured(key, _) => (11, key),
        Event::Visible(key, _) => (14, key),
        Event::Heard(key, _) => (15, key),
        Event::Scrolled { key, .. } => (12, key),
        Event::Adjust(key, _) => (13, key),
        Event::Pinch { key, .. } => (9, key),
    };
    let mut bytes = vec![kind];
    bytes.extend(key.0.to_le_bytes());
    match event {
        Event::Submit(_) | Event::Hold(_) | Event::Refresh(_) => {}
        Event::Tap(_, count, Point { x, y }) => {
            bytes.push(*count);
            bytes.extend([x, y].into_iter().flat_map(|part| part.to_le_bytes()));
        }
        Event::Press(_, on)
        | Event::Focus(_, on)
        | Event::Adjust(_, on)
        | Event::Visible(_, on)
        | Event::Heard(_, on) => {
            bytes.push(u8::from(*on));
        }
        Event::Drag {
            phase,
            at,
            size,
            speed,
            ..
        } => {
            bytes.push(phase_byte(*phase));
            for length in [at.x, at.y, size.width, size.height, speed.x, speed.y] {
                bytes.extend(length.to_le_bytes());
            }
        }
        Event::Pinch {
            phase, from, to, ..
        } => {
            bytes.push(phase_byte(*phase));
            for point in from.iter().chain(to) {
                bytes.extend(point.x.to_le_bytes());
                bytes.extend(point.y.to_le_bytes());
            }
        }
        Event::Rows {
            offset,
            viewport,
            sizes,
            ..
        } => {
            for length in [offset, viewport].into_iter().chain(sizes) {
                bytes.extend(length.to_le_bytes());
            }
        }
        Event::Measured(_, Rect { origin, size }) => {
            for length in [origin.x, origin.y, size.width, size.height] {
                bytes.extend(length.to_le_bytes());
            }
        }
        Event::Scrolled {
            offset,
            furthest,
            pace,
            ..
        } => {
            bytes.extend(offset.to_le_bytes());
            bytes.extend(furthest.to_le_bytes());
            bytes.push(*pace as u8);
        }
        Event::Text(_, text) => bytes.extend(text.as_bytes()),
    }
    bytes
}

impl Reader<'_> {
    fn take<const LENGTH: usize>(&mut self) -> Result<[u8; LENGTH], WireError> {
        let (taken, rest) = self.bytes.split_first_chunk().ok_or(WireError::CutShort)?;
        self.bytes = rest;
        Ok(*taken)
    }

    fn byte(&mut self) -> Result<u8, WireError> {
        self.take().map(|[byte]| byte)
    }

    fn whole(&mut self) -> Result<u32, WireError> {
        self.take().map(u32::from_le_bytes)
    }

    fn length(&mut self, property: u8) -> Result<f32, WireError> {
        let value = self.take().map(f32::from_le_bytes)?;
        if (0.0..=LARGEST_LENGTH).contains(&value) {
            Ok(value)
        } else {
            Err(WireError::BadLength { property })
        }
    }

    fn signed(&mut self, property: u8) -> Result<f32, WireError> {
        let value = self.take().map(f32::from_le_bytes)?;
        if (-LARGEST_LENGTH..=LARGEST_LENGTH).contains(&value) {
            Ok(value)
        } else {
            Err(WireError::BadLength { property })
        }
    }

    fn timing(&mut self, property: u8) -> Result<Timing, WireError> {
        let curve = if self.choice(property, &[false, true])? {
            Curve::Spring {
                stiffness: self.length(property)?,
                damping: self.length(property)?,
            }
        } else {
            let mut points = [0.0; 4];
            for point in &mut points {
                *point = self.signed(property)?;
            }
            Curve::Bezier {
                points,
                milliseconds: self.whole()?,
            }
        };
        let timing = Timing {
            curve,
            delay: self.whole()?,
            repeats: self.whole()?,
            reverses: self.choice(property, &[false, true])?,
        };
        if timing.is_sound() {
            Ok(timing)
        } else {
            Err(WireError::BadLength { property })
        }
    }

    fn text(&mut self) -> Result<String, WireError> {
        let length = usize::try_from(self.whole()?).map_err(|_| WireError::CutShort)?;
        let (text, rest) = self
            .bytes
            .split_at_checked(length)
            .ok_or(WireError::CutShort)?;
        self.bytes = rest;
        str::from_utf8(text)
            .map(String::from)
            .map_err(|_| WireError::BadText)
    }

    fn view(&mut self, depth: usize) -> Result<View, WireError> {
        if depth >= DEEPEST_VIEW {
            return Err(WireError::TooDeep);
        }
        self.left = self.left.checked_sub(1).ok_or(WireError::TooManyViews)?;
        let kind = match self.byte()? {
            1 => Kind::Column,
            2 => Kind::Row,
            3 => Kind::Stack,
            4 => Kind::Text(self.text()?),
            5 => Kind::Spacer,
            6 => Kind::Scroll(self.choice(0, &[Axis::Down, Axis::Across])?),
            7 => Kind::Field(Field {
                text: self.text()?,
                placeholder: self.text()?,
                secure: self.choice(0, &[false, true])?,
                multiline: self.choice(0, &[false, true])?,
                keyboard: self.choice(0, &KEYBOARDS)?,
                submit: self.choice(0, &SUBMITS)?,
                capitals: self.choice(0, &CAPITALS)?,
                plain: self.choice(0, &[false, true])?,
            }),
            8 => {
                let name = self.text()?;
                Kind::Icon(Icon::named(&name).ok_or(WireError::UnknownIcon(name))?)
            }
            9 => Kind::Offstage,
            14 => Kind::Frame(self.text()?),
            13 => Kind::First(self.choice(0, &[None, Some(Axis::Across), Some(Axis::Down)])?),
            12 => Kind::Picture(Shown {
                name: self.text()?,
                fit: self.choice(0, &[Fit::Natural, Fit::Inside, Fit::Cover, Fit::Stretch])?,
                density: self.length(0)?.max(0.1),
            }),
            10 => Kind::Shape(self.drawing()?),
            11 => Kind::Grid(if self.choice(0, &[false, true])? {
                Columns::AtLeast(self.length(0)?)
            } else {
                Columns::Count(self.whole()?)
            }),
            kind => return Err(WireError::UnknownKind(kind)),
        };
        let mut style = Style::default();
        for _ in 0..self.byte()? {
            self.property(&mut style)?;
        }
        let children = (0..self.whole()?)
            .map(|_| self.view(depth + 1))
            .collect::<Result<Vec<_>, _>>()?;
        let (children, layers) = children
            .into_iter()
            .partition(|child| child.style.layer == Layer::Inside);
        let mut view = View::styled(kind, style, children);
        view.layers = layers;
        Ok(view)
    }

    fn property(&mut self, style: &mut Style) -> Result<(), WireError> {
        let property = self.byte()?;
        match property {
            1 => style.padding = self.insets(property)?,
            2 => style.gap = self.length(property)?,
            3 => style.width = Some(self.length(property)?),
            4 => style.height = Some(self.length(property)?),
            5 => style.grow = Some(self.length(property)?),
            6 => style.background = Some(self.color(property)?),
            7 => style.corner = self.length(property)?,
            8 => style.font = Some(self.font(property)?),
            9 => style.color = Some(self.color(property)?),
            10 => style.align = self.choice(property, &ALIGNS)?,
            11 => style.key = Some(self.key(property)?),
            12 => style.disabled = self.choice(property, &[false, true])?,
            13 => style.opacity = Some(self.length(property)?),
            14 => {
                let bits = self.whole()?;
                style.touch = TouchUse::from_bits(bits).ok_or(WireError::BadLength { property })?;
            }
            15 => {
                style.weight = Some(self.choice(property, &[Weight::Regular, Weight::Semibold])?);
            }
            16 => style.line_limit = Some(self.whole()?),
            17 => style.text_align = Some(self.choice(property, &ALIGNS)?),
            18 => {
                let color = self.color(property)?;
                style.border = Some(Border {
                    color,
                    width: self.length(property)?,
                });
            }
            19 => style.across.smallest = self.length(property)?,
            20 => style.across.largest = Some(self.length(property)?),
            21 => style.down.smallest = self.length(property)?,
            23 => style.name = Some(self.whole()?),
            59 => style.swap = Some(Box::new([self.pose(property)?, self.pose(property)?])),
            60 => style.near = Some(Box::new([self.pose(property)?, self.pose(property)?])),
            64 => {
                style.corners = Some(Box::new([
                    self.length(property)?,
                    self.length(property)?,
                    self.length(property)?,
                    self.length(property)?,
                ]));
            }
            68 => {
                let sizes = (self.length(property)?, self.length(property)?);
                style.text_sizes = Some((sizes.0.clamp(0.5, 4.0), sizes.1.clamp(0.5, 4.0)));
            }
            67 => style.spot = Some(self.point(property)?),
            65 => style.span = self.whole()?.max(1),
            66 => {
                style.hit = Hit {
                    reach: self.signed(property)?,
                    is_round: self.choice(property, &[false, true])?,
                };
            }
            61 => style.spills = Spills(self.byte()?),
            62 => style.margins = self.insets(property)?,
            58 => style.shared = Some(self.whole()?),
            29 => {
                style.layer = self.choice(property, &LAYERS)?;
            }
            30 => style.gradient = Some(self.gradient(property)?),
            31 => {
                style.shadow = Some(Shadow {
                    color: self.color(property)?,
                    blur: self.length(property)?.min(LARGEST_BLUR),
                    shift: self.point(property)?,
                });
            }
            32 => style.clip = self.choice(property, &[false, true])?,
            55 => style.effects = Some(Box::new(self.effects(property)?)),
            56 => style.material = Some(self.choice(property, &MATERIALS)?),
            33 => style.turn = self.signed(property)?,
            34 => style.theme = Some(self.choice(property, &[Theme::Light, Theme::Dark])?),
            35 => style.tint = Some(self.color(property)?),
            36..=43 | 69..=71 => self.placing(property, style)?,
            52 => {
                style.snap = self.choice(property, &[Snap::Free, Snap::Pages, Snap::Views])?;
            }
            53 => style.stick = self.choice(property, &[Stick::Moves, Stick::Stays])?,
            44..=51 | 54 | 57 | 63 => self.writing(property, &mut style.writing)?,
            28 => style.order = Some(self.whole()?),
            24 => {
                style.transition = Some(Transition {
                    enter: self.pose(property)?,
                    leave: self.pose(property)?,
                    timing: self.timing(property)?,
                });
            }
            25 => style.animate = Some(self.timing(property)?),
            26 => {
                style.shift = self.point(property)?;
            }
            27 => style.zoom = self.length(property)?.min(LARGEST_ZOOM),
            22 => style.down.largest = Some(self.length(property)?),
            property => return Err(WireError::UnknownProperty(property)),
        }
        Ok(())
    }

    fn effects(&mut self, property: u8) -> Result<Look, WireError> {
        let effects = Effects {
            blur: self.length(property)?.min(LARGEST_BLUR),
            brightness: self.signed(property)?.clamp(-1.0, 1.0),
            contrast: self.length(property)?.min(MOST_CONTRAST),
            saturation: self.length(property)?.min(MOST_CONTRAST),
            hue: self.signed(property)?,
            inverted: if self.choice(property, &[false, true])? {
                1.0
            } else {
                0.0
            },
            multiply: Effects::NONE.multiply,
        };
        let multiply = if self.choice(property, &[false, true])? {
            Some(self.color(property)?)
        } else {
            None
        };
        Ok(Look {
            effects,
            multiply,
            blending: self.choice(property, &BLENDINGS)?,
            bend: self.bend(property)?,
        })
    }

    fn bend(&mut self, property: u8) -> Result<Bend, WireError> {
        let mut bend = Bend::NONE;
        if self.choice(property, &[false, true])? {
            bend.tilt = Tilt {
                degrees: self.signed(property)?,
                axis: self.three(property)?,
                anchor: self.point(property)?,
                depth: self.signed(property)?,
                perspective: self.length(property)?.min(MOST_PERSPECTIVE),
            };
        }
        if self.choice(property, &[false, true])? {
            let rows = [
                self.three(property)?,
                self.three(property)?,
                self.three(property)?,
            ];
            bend.matrix = Matrix(rows);
        }
        Ok(bend)
    }

    fn three(&mut self, property: u8) -> Result<[f32; 3], WireError> {
        Ok([
            self.signed(property)?,
            self.signed(property)?,
            self.signed(property)?,
        ])
    }

    fn placing(&mut self, property: u8, style: &mut Style) -> Result<(), WireError> {
        match property {
            70 => style.is_mirrored = Some(self.choice(property, &[false, true])?),
            71 => style.facing = self.choice(property, &[Facing::Stays, Facing::Flips])?,
            69 => style.follows = Some(self.length(property)?),
            36 => style.hidden = self.choice(property, &[false, true])?,
            37 => {
                let ratio = self.length(property)?;
                if !(0.01..=100.0).contains(&ratio) {
                    return Err(WireError::BadLength { property });
                }
                let covers = self.choice(property, &[false, true])?;
                style.aspect = Some(Aspect { ratio, covers });
            }
            38 => {
                style.fixed = (
                    self.choice(property, &[false, true])?,
                    self.choice(property, &[false, true])?,
                );
            }
            42 => style.focus = Some(self.choice(property, &[false, true])?),
            43 => {
                style.meaning = Some(Box::new(Meaning {
                    label: self.text()?,
                    value: self.text()?,
                    hint: self.text()?,
                    language: self.text()?,
                    group: self.text()?,
                    role: self.choice(property, &ROLES)?,
                    chosen: self.choice(property, &[false, true])?,
                    hidden: self.choice(property, &[false, true])?,
                }));
            }
            39 => style.priority = self.signed(property)?,
            40 => style.depth = self.signed(property)?,
            41 => {
                let number = self.whole()?;
                let glides = self.choice(property, &[false, true])?;
                let to = if self.choice(property, &[false, true])? {
                    JumpTo::Child {
                        name: self.whole()?,
                        share: self.length(property)?.min(1.0),
                    }
                } else {
                    JumpTo::Offset(self.length(property)?)
                };
                style.jump = Some(Jump { number, to, glides });
            }
            property => return Err(WireError::UnknownProperty(property)),
        }
        Ok(())
    }

    fn writing(&mut self, property: u8, writing: &mut Writing) -> Result<(), WireError> {
        let switch = [false, true];
        match property {
            44 => writing.underline = Some(self.choice(property, &switch)?),
            45 => writing.strike = Some(self.choice(property, &switch)?),
            46 => writing.line_gap = Some(self.length(property)?),
            47 => writing.letter_gap = Some(self.signed(property)?),
            48 => {
                let cuts = [Cut::End, Cut::Start, Cut::Middle];
                writing.cut = Some(self.choice(property, &cuts)?);
            }
            49 => writing.least_size = Some(self.length(property)?.clamp(0.1, 1.0)),
            50 => {
                let letters = [Letters::AsWritten, Letters::Upper, Letters::Lower];
                writing.letters = Some(self.choice(property, &letters)?);
            }
            63 => writing.slanted = Some(self.choice(property, &switch)?),
            57 => writing.selectable = Some(self.choice(property, &switch)?),
            54 => writing.redacted = Some(self.choice(property, &switch)?),
            51 => writing.even_digits = Some(self.choice(property, &switch)?),
            property => return Err(WireError::UnknownProperty(property)),
        }
        Ok(())
    }

    fn choice<T: Copy>(&mut self, property: u8, choices: &[T]) -> Result<T, WireError> {
        let value = self.byte()?;
        choices
            .get(usize::from(value))
            .copied()
            .ok_or(WireError::UnknownValue { property, value })
    }

    fn key(&mut self, property: u8) -> Result<Key, WireError> {
        match self.whole()? {
            key if key < FIRST_SYSTEM_KEY => Ok(Key(key)),
            _ => Err(WireError::BadLength { property }),
        }
    }

    fn font(&mut self, property: u8) -> Result<Font, WireError> {
        if !self.choice(property, &[false, true])? {
            return self.choice(property, &FONTS);
        }
        let points = self.length(property)?;
        if (1.0..=LARGEST_FONT).contains(&points) {
            Ok(Font::Points(points))
        } else {
            Err(WireError::BadLength { property })
        }
    }

    fn color(&mut self, property: u8) -> Result<Color, WireError> {
        match self.byte()? {
            0 => self.choice(property, &COLORS),
            1 => self.whole().map(Rgba::from_hex).map(Color::Exact),
            2 => {
                let light = Rgba::from_hex(self.whole()?);
                Ok(Color::Pair(light, Rgba::from_hex(self.whole()?)))
            }
            3 => {
                let alpha = self.byte()?;
                Ok(self.choice(property, &COLORS)?.faded(alpha))
            }
            value => Err(WireError::UnknownValue { property, value }),
        }
    }

    fn insets(&mut self, property: u8) -> Result<Insets, WireError> {
        Ok(Insets {
            top: self.length(property)?,
            trailing: self.length(property)?,
            bottom: self.length(property)?,
            leading: self.length(property)?,
        })
    }

    fn pose(&mut self, property: u8) -> Result<Pose, WireError> {
        Ok(Pose {
            share: self.point(property)?,
            shift: self.point(property)?,
            zoom: self.length(property)?.min(LARGEST_ZOOM),
            opacity: self.length(property)?.min(1.0),
            blur: self.length(property)?.min(LARGEST_BLUR),
        })
    }

    fn point(&mut self, property: u8) -> Result<Point, WireError> {
        Ok(Point {
            x: self.signed(property)?,
            y: self.signed(property)?,
        })
    }

    fn gradient(&mut self, property: u8) -> Result<Gradient, WireError> {
        let spread = match self.byte()? {
            0 => Spread::Linear {
                from: self.point(property)?,
                to: self.point(property)?,
            },
            1 => Spread::Radial {
                center: self.point(property)?,
                from: self.length(property)?,
                to: self.length(property)?,
            },
            2 => Spread::Angular {
                center: self.point(property)?,
                start: self.signed(property)?,
            },
            value => return Err(WireError::UnknownValue { property, value }),
        };
        let stops = (0..self.byte()?)
            .map(|_| Ok((self.length(property)?, self.color(property)?)))
            .collect::<Result<_, _>>()?;
        Ok(Gradient { spread, stops })
    }

    fn drawing(&mut self) -> Result<Drawing, WireError> {
        let outline = match self.byte()? {
            0 => Outline::Rectangle,
            1 => Outline::Capsule,
            2 => Outline::Circle,
            3 => Outline::Ellipse,
            4 => Outline::Path {
                room: Size {
                    width: self.length(0)?,
                    height: self.length(0)?,
                },
                steps: (0..self.whole()?)
                    .map(|_| self.step())
                    .collect::<Result<_, _>>()?,
            },
            value => return Err(WireError::UnknownValue { property: 0, value }),
        };
        let stroke = self.stroke()?;
        let trim = (self.length(0)?.min(1.0), self.length(0)?.min(1.0));
        Ok(Drawing {
            outline,
            stroke,
            trim,
        })
    }

    fn stroke(&mut self) -> Result<Option<Stroke>, WireError> {
        let width = self.length(0)?;
        if width <= 0.0 {
            return Ok(None);
        }
        let cap = self.choice(0, &[Cap::Round, Cap::Butt, Cap::Square])?;
        let join = self.choice(0, &[Join::Round, Join::Miter, Join::Bevel])?;
        let count = self.byte()?.min(MOST_DASHES);
        let dashes = (0..count)
            .map(|_| self.length(0))
            .collect::<Result<_, _>>()?;
        Ok(Some(Stroke {
            width,
            cap,
            join,
            miter: Stroke::LONGEST_MITER,
            dashes,
            phase: self.signed(0)?,
        }))
    }

    fn step(&mut self) -> Result<Step, WireError> {
        self.steps += 1;
        if self.steps > MOST_STEPS {
            return Err(WireError::TooManyViews);
        }
        Ok(match self.byte()? {
            0 => Step::Move(self.point(0)?),
            1 => Step::Line(self.point(0)?),
            2 => Step::Quad(self.point(0)?, self.point(0)?),
            3 => Step::Curve(self.point(0)?, self.point(0)?, self.point(0)?),
            4 => Step::Close,
            value => return Err(WireError::UnknownValue { property: 0, value }),
        })
    }
}

const KEYBOARDS: [Keyboard; 6] = [
    Keyboard::Letters,
    Keyboard::Number,
    Keyboard::Digits,
    Keyboard::Phone,
    Keyboard::Email,
    Keyboard::Address,
];

const SUBMITS: [Submit; 6] = [
    Submit::Return,
    Submit::Done,
    Submit::Go,
    Submit::Next,
    Submit::Search,
    Submit::Send,
];

const CAPITALS: [Capitals; 4] = [
    Capitals::Never,
    Capitals::Words,
    Capitals::Sentences,
    Capitals::Always,
];

const ROLES: [Role; 9] = [
    Role::Plain,
    Role::Button,
    Role::Toggle,
    Role::Slider,
    Role::Heading,
    Role::Picture,
    Role::Field,
    Role::Link,
    Role::Tab,
];

const LAYERS: [Layer; 6] = [
    Layer::Inside,
    Layer::Behind,
    Layer::Over,
    Layer::Mask,
    Layer::TopBar,
    Layer::BottomBar,
];
const MATERIALS: [Material; 3] = [Material::Thin, Material::Regular, Material::Thick];
const BLENDINGS: [Blending; 21] = [
    Blending::Normal,
    Blending::Multiply,
    Blending::Screen,
    Blending::Overlay,
    Blending::Darken,
    Blending::Lighten,
    Blending::Dodge,
    Blending::Burn,
    Blending::SoftLight,
    Blending::HardLight,
    Blending::Difference,
    Blending::Exclusion,
    Blending::Hue,
    Blending::Saturation,
    Blending::Color,
    Blending::Luminosity,
    Blending::Atop,
    Blending::Under,
    Blending::Erase,
    Blending::Darker,
    Blending::Lighter,
];
const FONTS: [Font; 7] = [
    Font::LargeTitle,
    Font::Title,
    Font::Heading,
    Font::Body,
    Font::Callout,
    Font::Footnote,
    Font::Caption,
];

const ALIGNS: [Align; 9] = [
    Align::Center,
    Align::Top,
    Align::Bottom,
    Align::Leading,
    Align::Trailing,
    Align::TopLeading,
    Align::TopTrailing,
    Align::BottomLeading,
    Align::BottomTrailing,
];

const COLORS: [Color; 14] = [
    Color::Text,
    Color::Secondary,
    Color::Tertiary,
    Color::Accent,
    Color::Danger,
    Color::Warning,
    Color::Success,
    Color::Surface,
    Color::Background,
    Color::Separator,
    Color::Placeholder,
    Color::White,
    Color::Black,
    Color::Clear,
];
