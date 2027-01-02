use choscormobile_notice::{Failure, INK, Notice, PAPER, Text};
use std::io::{self, Read as _, Write as _};

const WIDTH: usize = 360;
const HEIGHT: usize = 640;

fn main() -> io::Result<()> {
    let mut details = String::new();
    io::stdin().read_to_string(&mut details)?;
    let mut pixels = vec![PAPER; WIDTH * HEIGHT];
    let text = Text::of(&Failure(details.trim_end()));
    Notice::on_screen(WIDTH, HEIGHT).write(text.bytes(), |x, y| {
        pixels[y * WIDTH + x] = INK;
    });
    let mut out = io::stdout().lock();
    write!(out, "P6\n{WIDTH} {HEIGHT}\n255\n")?;
    out.write_all(pixels.as_flattened())
}
