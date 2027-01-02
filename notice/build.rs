use choscormobile_ui::dots_of;
use core::fmt::Write as _;
use std::path::PathBuf;
use std::{env, fs};

const PIXELS_PER_EM: f32 = 17.0;
const ROWS: usize = 22;
const BASELINE: i32 = 16;
const LEAST_INK: u8 = 110;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let output = PathBuf::from(env::var_os("OUT_DIR").expect("cargo sets this"));
    let mut source = String::from("[\n");
    for letter in ' '..='~' {
        let dots = dots_of(letter, PIXELS_PER_EM, LEAST_INK).expect("the font can be read");
        let mut rows = [0_u32; ROWS];
        for (x, y) in dots.places {
            let row = usize::try_from(y + BASELINE).expect("a letter starts below the line above");
            let column = u32::try_from(x + 1).expect("a letter starts in its own place");
            rows[row] |= 1_u32.checked_shl(column).expect("no letter is that wide");
        }
        let advance = dots.advance.round();
        let rows = rows.map(|row| format!("{:#06x}_{:04x}", row >> 16, row & 0xFFFF));
        let rows = rows.join(", ");
        writeln!(
            source,
            "    Letter {{ advance: {advance}, rows: [{rows}] }},"
        )
        .expect("writing to a string works");
    }
    source.push(']');
    fs::write(output.join("letters.rs"), source).expect("the output folder is writable");
}
