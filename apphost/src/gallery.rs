use std::fmt::Write as _;

use choscormobile_ui::Screen;

use crate::app::{App, AppError, Bundle, Extent, HOME_KIT, KIT, Widget, build};

const PAUSE: u32 = 1000;
const MINUTE: u64 = 60_000;
const CARD: &str = "
local function card(title, name, width, height)
    return ui.Column({
        ui.Text(title):font('footnote'):color('secondary'),
        ui.Stack({ home.Widget(name) }):frame({ width = width, height = height })
            :background('surface'):corner(22):clip(),
    }):gap(6)
end
";

const fn size(extent: Extent) -> (u32, u32) {
    match extent {
        Extent::Small => (156, 156),
        Extent::Medium => (328, 156),
        Extent::Large => (328, 328),
        Extent::Compact => (200, 36),
        Extent::Expanded => (328, 110),
    }
}

pub fn open(app: &mut App, screen: Screen, milliseconds: u64) -> Result<App, AppError> {
    app.advance(PAUSE)?;
    let minute = u32::try_from(milliseconds / MINUTE).unwrap_or(u32::MAX);
    let mut frames = Vec::new();
    let mut cards = String::new();
    let requests = app.take_requests();
    let latest = |kind: &str| {
        let mut later = requests.iter().rev();
        later.find(|request| request.kind == kind)
    };
    let widgets = latest("widgets").and_then(|request| Widget::read_all(&request.data));
    let live = latest("live").and_then(|request| Widget::read_live(&request.data));
    for widgets in [widgets, live] {
        for widget in widgets.unwrap_or_default() {
            for face in &widget.faces {
                let now = if face.extent.is_live() {
                    u32::MAX
                } else {
                    minute
                };
                let Some(moment) = face.at(now) else {
                    continue;
                };
                let (width, height) = size(face.extent);
                let number = frames.len();
                let title = format!("{}, {}", widget.title, face.extent.name());
                let _ = writeln!(cards, "card({title:?}, '{number}', {width}, {height}),");
                frames.push(moment.view.clone());
            }
        }
    }
    if frames.is_empty() {
        cards.push_str("ui.Text('This app has no widgets')");
    }
    let bundle = Bundle {
        main: format!(
            "local ui = require('@choscormobile/ui')
            local home = require('@choscormobile/home')
            {CARD}
            return function() return function()
                return ui.Scroll('vertical', {{ ui.Column({{ {cards} }}):gap(18):padding(16)
                    :frame({{ maxWidth = 1000 }}) }})
            end end"
        ),
        ..Bundle::default()
    };
    let kit: Vec<_> = [HOME_KIT].into_iter().chain(KIT).collect();
    let mut gallery = App::open(&build(&bundle, &kit)?, screen)?;
    for (number, view) in frames.iter().enumerate() {
        gallery.add_frame(&number.to_string(), view)?;
    }
    Ok(gallery)
}
