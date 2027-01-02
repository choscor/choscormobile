use choscormobile_notice::{Failure, Notice, Text};
use std::collections::BTreeSet;

fn drawn(width: usize, height: usize, text: &str) -> BTreeSet<(usize, usize)> {
    let mut dots = BTreeSet::new();
    Notice::on_screen(width, height).write(text.as_bytes(), |x, y| {
        assert!(x < width && y < height);
        dots.insert((x, y));
    });
    dots
}

#[test]
fn every_letter_looks_different() {
    for letter in ' '..='~' {
        let looks_like =
            |other: &char| drawn(60, 40, &other.to_string()) == drawn(60, 40, &letter.to_string());
        let alike: Vec<char> = (' '..='~').filter(looks_like).collect();
        assert_eq!(alike, [letter]);
    }
}

#[test]
fn no_text_reaches_outside_a_screen_of_any_size() {
    let every_byte: String = (0..=255_u8).map(char::from).cycle().take(5000).collect();
    for (width, height) in [(0, 0), (1, 1), (7, 9), (41, 50), (360, 640), (1080, 2400)] {
        drawn(width, height, &every_byte);
    }
}

#[test]
fn letters_grow_with_the_screen() {
    let (small, large) = (drawn(360, 640, "i"), drawn(1080, 2400, "i"));
    assert!(!small.is_empty());
    assert_eq!(large.len(), 9 * small.len());
}

#[test]
fn a_word_that_does_not_fit_starts_the_next_line() {
    assert_eq!(
        drawn(100, 200, "kernel stopped"),
        drawn(100, 200, "kernel\nstopped")
    );
}

#[test]
fn a_word_wider_than_the_screen_goes_on_below() {
    let below = drawn(60, 200, "kernelkernelkernel")
        .into_iter()
        .filter(|(_, y)| *y > 60);
    assert!(below.count() > 0);
}

#[test]
fn a_reason_that_is_too_long_is_cut() {
    let short = Failure(format_args!("{}:{}", "kernel.rs", 42));
    assert_eq!(Text::of(&short).bytes(), short.to_string().as_bytes());
    let long = Failure("x".repeat(5000)).to_string();
    let text = Text::of(&long);
    assert!(text.bytes().len() > 1000 && long.as_bytes().starts_with(text.bytes()));
}
