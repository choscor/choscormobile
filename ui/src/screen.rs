use crate::canvas::Canvas;
use crate::color::Theme;
use crate::geometry::{PixelRect, Point, Size};
use crate::layout::Layout;
use crate::num::round;
use crate::scene::Scene;
use crate::text::Typesetter;
use crate::view::{Action, Kind, View};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touch {
    Down(Point),
    Move(Point),
    Up(Point),
    Cancel,
}

pub struct Screen {
    size: Size,
    scale: f32,
    theme: Theme,
    view: View,
    scene: Scene,
    type_setter: Typesetter,
    canvas: Canvas,
    held: Option<Action>,
    pressed: Option<Action>,
    damage: PixelRect,
}

impl Screen {
    #[must_use]
    pub fn new(size: Size, scale: f32, theme: Theme) -> Self {
        let mut screen = Self {
            size,
            scale,
            theme,
            view: View::new(Kind::Spacer, alloc::vec::Vec::new()),
            scene: Scene::default(),
            type_setter: Typesetter::new(scale),
            canvas: Canvas::new(round(size.width * scale), round(size.height * scale)),
            held: None,
            pressed: None,
            damage: PixelRect::default(),
        };
        screen.refresh();
        screen
    }

    #[must_use]
    pub const fn canvas(&self) -> &Canvas {
        &self.canvas
    }

    pub fn show(&mut self, view: View) {
        self.view = view;
        self.held = None;
        self.pressed = None;
        self.refresh();
    }

    pub fn take_damage(&mut self) -> PixelRect {
        core::mem::take(&mut self.damage)
    }

    pub fn touch(&mut self, touch: Touch) -> Option<Action> {
        let activated = match touch {
            Touch::Down(point) => {
                self.held = self.scene.target_at(point);
                self.pressed = self.held;
                None
            }
            Touch::Move(point) => {
                self.pressed = self
                    .held
                    .filter(|_| self.scene.target_at(point) == self.held);
                None
            }
            Touch::Up(point) => {
                let held = self.held.take();
                self.pressed = None;
                held.filter(|_| self.scene.target_at(point) == held)
            }
            Touch::Cancel => {
                self.held = None;
                self.pressed = None;
                None
            }
        };
        self.refresh();
        activated
    }

    fn refresh(&mut self) {
        let layout = Layout {
            type_setter: &self.type_setter,
            theme: self.theme,
            scale: self.scale,
            pressed: self.pressed,
        };
        let scene = layout.scene(&self.view, self.size);
        let changed = self
            .scene
            .changed_area(&scene)
            .intersect(self.canvas.bounds());
        self.scene = scene;
        self.canvas
            .paint(&self.scene, &mut self.type_setter, self.scale, changed);
        self.damage = self.damage.union(changed);
    }
}
