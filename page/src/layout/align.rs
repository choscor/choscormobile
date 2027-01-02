use crate::css::kinds::Align;

pub fn spread(align: Align, free: f32, count: usize) -> (f32, f32) {
    let count = super::to_f32(count);
    match align {
        Align::SpaceBetween if free > 0.0 && count > 1.0 => (0.0, free / (count - 1.0)),
        Align::SpaceAround if free > 0.0 => (free / count / 2.0, free / count),
        Align::SpaceEvenly if free > 0.0 => (free / (count + 1.0), free / (count + 1.0)),
        Align::Center => (free / 2.0, 0.0),
        Align::End | Align::FlexEnd | Align::Right | Align::LastBaseline => (free, 0.0),
        _ => (0.0, 0.0),
    }
}

pub const fn lean(align: Align) -> f32 {
    match align {
        Align::Center | Align::SpaceAround | Align::SpaceEvenly => 0.5,
        Align::End | Align::FlexEnd | Align::Right | Align::LastBaseline => 1.0,
        _ => 0.0,
    }
}

pub const fn flipped(align: Align) -> Align {
    match align {
        Align::Start | Align::Left => Align::FlexEnd,
        Align::End | Align::Right => Align::FlexStart,
        other => other,
    }
}

pub fn chosen(own: Align, parent: Align) -> Align {
    let align = if own == Align::Auto { parent } else { own };
    if matches!(align, Align::Normal | Align::Auto) {
        Align::Stretch
    } else {
        align
    }
}
