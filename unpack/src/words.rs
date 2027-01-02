use alloc::vec::Vec;

use crate::deflate::zlib;

use Change::{RaiseAll, RaiseFirst, Same, SkipFirst, SkipLast};

const PACKED: &[u8] = include_bytes!("words.zlib");
const SIZE: usize = 122_784;
const COUNTS: [u8; 25] = [
    0, 0, 0, 0, 10, 10, 11, 11, 10, 10, 10, 10, 10, 9, 9, 8, 7, 7, 8, 7, 7, 6, 6, 5, 5,
];

#[derive(Clone, Copy)]
enum Change {
    Same,
    RaiseFirst,
    RaiseAll,
    SkipFirst(usize),
    SkipLast(usize),
}

const CHANGES: [(&str, Change, &str); 121] = [
    ("", Same, ""),
    ("", Same, " "),
    (" ", Same, " "),
    ("", SkipFirst(1), ""),
    ("", RaiseFirst, " "),
    ("", Same, " the "),
    (" ", Same, ""),
    ("s ", Same, " "),
    ("", Same, " of "),
    ("", RaiseFirst, ""),
    ("", Same, " and "),
    ("", SkipFirst(2), ""),
    ("", SkipLast(1), ""),
    (", ", Same, " "),
    ("", Same, ", "),
    (" ", RaiseFirst, " "),
    ("", Same, " in "),
    ("", Same, " to "),
    ("e ", Same, " "),
    ("", Same, "\""),
    ("", Same, "."),
    ("", Same, "\">"),
    ("", Same, "\n"),
    ("", SkipLast(3), ""),
    ("", Same, "]"),
    ("", Same, " for "),
    ("", SkipFirst(3), ""),
    ("", SkipLast(2), ""),
    ("", Same, " a "),
    ("", Same, " that "),
    (" ", RaiseFirst, ""),
    ("", Same, ". "),
    (".", Same, ""),
    (" ", Same, ", "),
    ("", SkipFirst(4), ""),
    ("", Same, " with "),
    ("", Same, "'"),
    ("", Same, " from "),
    ("", Same, " by "),
    ("", SkipFirst(5), ""),
    ("", SkipFirst(6), ""),
    (" the ", Same, ""),
    ("", SkipLast(4), ""),
    ("", Same, ". The "),
    ("", RaiseAll, ""),
    ("", Same, " on "),
    ("", Same, " as "),
    ("", Same, " is "),
    ("", SkipLast(7), ""),
    ("", SkipLast(1), "ing "),
    ("", Same, "\n\t"),
    ("", Same, ":"),
    (" ", Same, ". "),
    ("", Same, "ed "),
    ("", SkipFirst(9), ""),
    ("", SkipFirst(7), ""),
    ("", SkipLast(6), ""),
    ("", Same, "("),
    ("", RaiseFirst, ", "),
    ("", SkipLast(8), ""),
    ("", Same, " at "),
    ("", Same, "ly "),
    (" the ", Same, " of "),
    ("", SkipLast(5), ""),
    ("", SkipLast(9), ""),
    (" ", RaiseFirst, ", "),
    ("", RaiseFirst, "\""),
    (".", Same, "("),
    ("", RaiseAll, " "),
    ("", RaiseFirst, "\">"),
    ("", Same, "=\""),
    (" ", Same, "."),
    (".com/", Same, ""),
    (" the ", Same, " of the "),
    ("", RaiseFirst, "'"),
    ("", Same, ". This "),
    ("", Same, ","),
    (".", Same, " "),
    ("", RaiseFirst, "("),
    ("", RaiseFirst, "."),
    ("", Same, " not "),
    (" ", Same, "=\""),
    ("", Same, "er "),
    (" ", RaiseAll, " "),
    ("", Same, "al "),
    (" ", RaiseAll, ""),
    ("", Same, "='"),
    ("", RaiseAll, "\""),
    ("", RaiseFirst, ". "),
    (" ", Same, "("),
    ("", Same, "ful "),
    (" ", RaiseFirst, ". "),
    ("", Same, "ive "),
    ("", Same, "less "),
    ("", RaiseAll, "'"),
    ("", Same, "est "),
    (" ", RaiseFirst, "."),
    ("", RaiseAll, "\">"),
    (" ", Same, "='"),
    ("", RaiseFirst, ","),
    ("", Same, "ize "),
    ("", RaiseAll, "."),
    ("\u{a0}", Same, ""),
    (" ", Same, ","),
    ("", RaiseFirst, "=\""),
    ("", RaiseAll, "=\""),
    ("", Same, "ous "),
    ("", RaiseAll, ", "),
    ("", RaiseFirst, "='"),
    (" ", RaiseFirst, ","),
    (" ", RaiseAll, "=\""),
    (" ", RaiseAll, ", "),
    ("", RaiseAll, ","),
    ("", RaiseAll, "("),
    ("", RaiseAll, ". "),
    (" ", RaiseAll, "."),
    ("", RaiseAll, "='"),
    (" ", RaiseAll, ". "),
    (" ", RaiseFirst, "=\""),
    (" ", RaiseAll, "='"),
    (" ", RaiseFirst, "='"),
];

pub struct Words(Option<Vec<u8>>);

const fn raise(word: &mut [u8]) -> usize {
    match word {
        [first, ..] if *first < 0xC0 => {
            first.make_ascii_uppercase();
            1
        }
        [first, second, ..] if *first < 0xE0 => {
            *second ^= 32;
            2
        }
        [_, _, third, ..] => {
            *third ^= 5;
            3
        }
        _ => word.len(),
    }
}

impl Words {
    pub const fn new() -> Self {
        Self(None)
    }

    pub fn write(&mut self, length: usize, place: usize, out: &mut Vec<u8>) -> Option<()> {
        let bits = *COUNTS.get(length).filter(|bits| **bits > 0)?;
        if self.0.is_none() {
            self.0 = zlib(PACKED, SIZE);
        }
        let words = self.0.as_ref()?;
        let before: usize = (0..length)
            .zip(COUNTS)
            .filter(|(_, bits)| *bits > 0)
            .map(|(length, bits)| length << bits)
            .sum();
        let (before_word, change, after) = CHANGES.get(place >> bits)?;
        let start = before + (place & ((1 << bits) - 1)) * length;
        let word = words.get(start..start + length)?;
        out.extend_from_slice(before_word.as_bytes());
        let start = out.len();
        let kept = match *change {
            SkipFirst(count) => word.get(count..).unwrap_or_default(),
            SkipLast(count) => word.get(..length.saturating_sub(count)).unwrap_or_default(),
            _ => word,
        };
        out.extend_from_slice(kept);
        let mut raised = out.get_mut(start..)?;
        match change {
            RaiseFirst => {
                raise(raised);
            }
            RaiseAll => {
                while !raised.is_empty() {
                    let count = raise(raised);
                    raised = raised.get_mut(count..)?;
                }
            }
            _ => {}
        }
        out.extend_from_slice(after.as_bytes());
        Some(())
    }
}
