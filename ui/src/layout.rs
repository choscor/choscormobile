use alloc::vec;
use alloc::vec::Vec;

use crate::color::{Color, Rgba, Theme};
use crate::geometry::{Insets, Point, Rect, Size};
use crate::num::{count_to_f32, round};
use crate::scene::{Mark, Scene, Target};
use crate::text::{TextBlock, Typesetter};
use crate::view::{Action, Align, ButtonLook, Font, Kind, Style, View};

const BUTTON_PADDING: Insets = Insets {
    top: 12.0,
    trailing: 20.0,
    bottom: 12.0,
    leading: 20.0,
};
const BUTTON_CORNER: f32 = 12.0;
const SMALLEST_TOUCH: f32 = 44.0;
const PRESSED_SHADE: Rgba = Rgba {
    red: 0,
    green: 0,
    blue: 0,
    alpha: 31,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Axis {
    Across,
    Down,
}

#[derive(Clone, Copy)]
struct Inherited {
    font: Font,
    color: Color,
    disabled: bool,
}

pub struct Layout<'a> {
    pub type_setter: &'a Typesetter,
    pub theme: Theme,
    pub scale: f32,
    pub pressed: Option<Action>,
}

impl Axis {
    const fn main(self, size: Size) -> f32 {
        match self {
            Self::Across => size.width,
            Self::Down => size.height,
        }
    }

    const fn cross(self, size: Size) -> f32 {
        match self {
            Self::Across => size.height,
            Self::Down => size.width,
        }
    }

    const fn size(self, main: f32, cross: f32) -> Size {
        match self {
            Self::Across => Size {
                width: main,
                height: cross,
            },
            Self::Down => Size {
                width: cross,
                height: main,
            },
        }
    }

    const fn cross_share(self, align: Align) -> f32 {
        match self {
            Self::Across => align.down(),
            Self::Down => align.across(),
        }
    }
}

impl Inherited {
    fn with(self, style: &Style) -> Self {
        Self {
            font: style.font.unwrap_or(self.font),
            color: style.color.unwrap_or(self.color),
            disabled: self.disabled || style.disabled,
        }
    }
}

fn growth(view: &View) -> Option<f32> {
    view.style
        .grow
        .or_else(|| (view.kind == Kind::Spacer).then_some(1.0))
}

impl Layout<'_> {
    pub fn scene(&self, view: &View, screen: Size) -> Scene {
        let mut scene = Scene::default();
        let whole = Rect {
            origin: Point::default(),
            size: screen,
        };
        scene.marks.push(Mark::Fill {
            area: whole.to_pixels(self.scale),
            corner: 0,
            color: Color::Background.resolve(self.theme),
        });
        let inherited = Inherited {
            font: Font::Body,
            color: Color::Text,
            disabled: false,
        };
        let size = self.measure(view, screen, inherited);
        self.place(
            view,
            aligned(size, whole, Align::Center),
            inherited,
            &mut scene,
        );
        scene
    }

    fn measure(&self, view: &View, offer: Size, inherited: Inherited) -> Size {
        let style = &view.style;
        let inherited = inherited.with(style);
        let fixed = Size {
            width: style.width.unwrap_or(offer.width),
            height: style.height.unwrap_or(offer.height),
        };
        let inner = fixed.shrink(style.padding);
        let content = match &view.kind {
            Kind::Column => self.measure_line(view, inner, Axis::Down, inherited).0,
            Kind::Row => self.measure_line(view, inner, Axis::Across, inherited).0,
            Kind::Stack => view
                .children
                .iter()
                .map(|child| self.measure(child, inner, inherited))
                .fold(Size::default(), |most, size| Size {
                    width: most.width.max(size.width),
                    height: most.height.max(size.height),
                }),
            Kind::Text(text) => self.set_text(text, inner.width, style, inherited).size,
            Kind::Button(label) => {
                let room = inner.shrink(BUTTON_PADDING).width;
                let size = self
                    .set_text(label, room, style, inherited)
                    .size
                    .expand(BUTTON_PADDING);
                Size {
                    width: size.width.max(SMALLEST_TOUCH),
                    height: size.height.max(SMALLEST_TOUCH),
                }
            }
            Kind::Spacer => Size::default(),
        };
        let natural = content.expand(style.padding);
        Size {
            width: style.width.unwrap_or(natural.width),
            height: style.height.unwrap_or(natural.height),
        }
    }

    fn measure_line(
        &self,
        view: &View,
        room: Size,
        axis: Axis,
        inherited: Inherited,
    ) -> (Size, Vec<Size>) {
        let gaps = view.style.gap * count_to_f32(view.children.len().saturating_sub(1));
        let mut left = (axis.main(room) - gaps).max(0.0);
        let mut sizes = vec![Size::default(); view.children.len()];
        for (child, size) in view.children.iter().zip(&mut sizes) {
            if growth(child).is_none() {
                *size = self.measure(child, axis.size(left, axis.cross(room)), inherited);
                left = (left - axis.main(*size)).max(0.0);
            }
        }
        let shares: f32 = view.children.iter().filter_map(growth).sum();
        for (child, size) in view.children.iter().zip(&mut sizes) {
            if let Some(share) = growth(child) {
                let main = if shares > 0.0 {
                    left * share / shares
                } else {
                    0.0
                };
                let natural = self.measure(child, axis.size(main, axis.cross(room)), inherited);
                *size = axis.size(main, axis.cross(natural));
            }
        }
        let main = gaps + sizes.iter().map(|&size| axis.main(size)).sum::<f32>();
        let cross = sizes
            .iter()
            .fold(0.0_f32, |most, &size| most.max(axis.cross(size)));
        (axis.size(main, cross), sizes)
    }

    fn place(&self, view: &View, area: Rect, inherited: Inherited, scene: &mut Scene) {
        let style = &view.style;
        let inherited = inherited.with(style);
        let pressed = style.action.is_some() && style.action == self.pressed;
        let (fill, corner) = self.backdrop(view, inherited);
        let pixels = area.to_pixels(self.scale);
        let corner = round(corner * self.scale);
        if let Some(color) = fill {
            scene.marks.push(Mark::Fill {
                area: pixels,
                corner,
                color,
            });
        }
        if pressed {
            scene.marks.push(Mark::Fill {
                area: pixels,
                corner,
                color: PRESSED_SHADE,
            });
        }
        if let (Some(action), false) = (style.action, inherited.disabled) {
            scene.targets.push(Target { area, action });
        }

        let inner = area.shrink(style.padding);
        match &view.kind {
            Kind::Column => self.place_line(view, inner, Axis::Down, inherited, scene),
            Kind::Row => self.place_line(view, inner, Axis::Across, inherited, scene),
            Kind::Stack => {
                for child in &view.children {
                    let size = self.measure(child, inner.size, inherited);
                    self.place(child, aligned(size, inner, style.align), inherited, scene);
                }
            }
            Kind::Text(text) => {
                let color = if inherited.disabled {
                    Color::Tertiary
                } else {
                    inherited.color
                };
                let block = self.set_text(text, inner.size.width, style, inherited);
                self.write(block, inner, style.align, color, scene);
            }
            Kind::Button(label) => {
                let inside = inner.shrink(BUTTON_PADDING);
                let color = button_text_color(style, inherited);
                let block = self.set_text(label, inside.size.width, style, inherited);
                self.write(block, inside, Align::Center, color, scene);
            }
            Kind::Spacer => {}
        }
    }

    fn place_line(
        &self,
        view: &View,
        room: Rect,
        axis: Axis,
        inherited: Inherited,
        scene: &mut Scene,
    ) {
        let (_, sizes) = self.measure_line(view, room.size, axis, inherited);
        let mut along = 0.0;
        for (child, &size) in view.children.iter().zip(&sizes) {
            let spare = (axis.cross(room.size) - axis.cross(size)).max(0.0);
            let shift = axis.size(along, spare * axis.cross_share(view.style.align));
            let origin = Point {
                x: room.origin.x + shift.width,
                y: room.origin.y + shift.height,
            };
            self.place(child, Rect { origin, size }, inherited, scene);
            along += axis.main(size) + view.style.gap;
        }
    }

    fn backdrop(&self, view: &View, inherited: Inherited) -> (Option<Rgba>, f32) {
        let style = &view.style;
        let chosen = style.background.map(|color| color.resolve(self.theme));
        if !matches!(view.kind, Kind::Button(_)) {
            return (chosen, style.corner);
        }
        let corner = if style.corner > 0.0 {
            style.corner
        } else {
            BUTTON_CORNER
        };
        let usual = match style.look {
            _ if inherited.disabled => Color::Surface,
            ButtonLook::Plain => Color::Surface,
            ButtonLook::Filled => Color::Accent,
            ButtonLook::Danger => Color::Danger,
        };
        (chosen.or_else(|| Some(usual.resolve(self.theme))), corner)
    }

    fn set_text(&self, text: &str, width: f32, style: &Style, inherited: Inherited) -> TextBlock {
        let tolerance = 0.01;
        self.type_setter.set(
            text,
            inherited.font,
            width + tolerance,
            style.align.across(),
        )
    }

    fn write(&self, block: TextBlock, room: Rect, align: Align, color: Color, scene: &mut Scene) {
        let area = aligned(block.size, room, align);
        let pixels = area.to_pixels(self.scale);
        let bleed = round(4.0 * self.scale);
        scene.marks.push(Mark::Text {
            area: crate::geometry::PixelRect {
                left: pixels.left - bleed,
                top: pixels.top - bleed,
                right: pixels.right + bleed,
                bottom: pixels.bottom + bleed,
            },
            origin: area.origin,
            glyphs: block.glyphs,
            color: color.resolve(self.theme),
        });
    }
}

fn button_text_color(style: &Style, inherited: Inherited) -> Color {
    match style.look {
        _ if inherited.disabled => Color::Tertiary,
        ButtonLook::Plain => style.color.unwrap_or(Color::Accent),
        ButtonLook::Filled | ButtonLook::Danger => style.color.unwrap_or(Color::Background),
    }
}

fn aligned(size: Size, room: Rect, align: Align) -> Rect {
    Rect {
        origin: Point {
            x: room.origin.x + (room.size.width - size.width) * align.across(),
            y: room.origin.y + (room.size.height - size.height) * align.down(),
        },
        size,
    }
}
