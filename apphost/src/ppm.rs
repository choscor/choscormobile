use choscormobile_ui::Canvas;

#[must_use]
pub fn encode(canvas: &Canvas) -> Vec<u8> {
    let size = canvas.bounds();
    let mut file = format!("P6\n{} {}\n255\n", size.width(), size.height()).into_bytes();
    for pixel in canvas.pixels() {
        let [_, red, green, blue] = pixel.to_be_bytes();
        file.extend([red, green, blue]);
    }
    file
}
