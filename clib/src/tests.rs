extern crate std;

use crate::number::{read_number, read_whole, split};
use crate::{format, number, text};
use core::ffi::{CStr, c_char, c_double, c_int, c_ulonglong};
use std::ffi::CString;
use std::format;
use std::string::String;
use std::vec::Vec;

unsafe extern "C" {
    fn snprintf(room: *mut c_char, size: usize, format: *const c_char, ...) -> c_int;
    fn strtod(text: *const c_char, end: *mut *mut c_char) -> c_double;
    fn strtoull(text: *const c_char, end: *mut *mut c_char, base: c_int) -> c_ulonglong;
    #[link_name = "frexp"]
    fn system_frexp(value: c_double, exponent: *mut c_int) -> c_double;
}

const NUMBERS: [f64; 26] = [
    0.0,
    -0.0,
    1.0,
    -1.5,
    0.1,
    0.5,
    2.5,
    9.5,
    99.95,
    100.0,
    123_456.0,
    1_234_567.0,
    999_999.5,
    1e15,
    1e16,
    123_456_789_012_345.67,
    0.0001,
    0.000_012_345,
    3.141_592_653_589_793,
    1e100,
    1e-100,
    f64::MAX,
    f64::MIN_POSITIVE,
    5e-324,
    f64::INFINITY,
    f64::NEG_INFINITY,
];

fn same<T: Copy>(pattern: &str, value: T, size: usize) {
    let pattern_text = CString::new(pattern).expect("a pattern");
    let mut ours = [1_u8; 600];
    let mut theirs = [1_u8; 600];
    let counts = unsafe {
        let value = core::ptr::from_ref(&value);
        let pattern = pattern_text.as_ptr();
        if pattern_text.to_bytes().ends_with(b"d") || pattern_text.to_bytes().ends_with(b"c") {
            let value = value.cast::<c_int>().read();
            (
                format::snprintf(ours.as_mut_ptr().cast(), size, pattern, value),
                snprintf(theirs.as_mut_ptr().cast(), size, pattern, value),
            )
        } else {
            let value = value.cast::<c_double>().read();
            (
                format::snprintf(ours.as_mut_ptr().cast(), size, pattern, value),
                snprintf(theirs.as_mut_ptr().cast(), size, pattern, value),
            )
        }
    };
    assert_eq!(counts.0, counts.1, "{pattern}");
    let shown = |room: &[u8]| String::from_utf8_lossy(room).into_owned();
    assert_eq!(shown(&ours), shown(&theirs), "{pattern}");
}

fn rounds_to_a_power_of_ten(value: f64) -> bool {
    [9.5, 99.95, 999_999.5].contains(&value)
}

#[test]
fn numbers_print_like_the_system_library() {
    for value in NUMBERS {
        for flags in ["", "-", "+", " ", "0", "#", "#0+", "-0"] {
            for size in ["", "12", ".0", ".1", ".3", "20.14", ".17", "30.40"] {
                for kind in ["e", "E", "f", "g", "G"] {
                    let is_glibc_wrong = flags.contains('#') && kind.eq_ignore_ascii_case("g");
                    if is_glibc_wrong && rounds_to_a_power_of_ten(value) {
                        continue;
                    }
                    same(
                        &format!("<%{flags}{size}{kind}").replace('<', "x"),
                        value,
                        600,
                    );
                }
            }
        }
    }
}

#[test]
fn rounding_up_to_a_power_of_ten_keeps_the_digits() {
    let mut room = [0_u8; 20];
    unsafe { format::snprintf(room.as_mut_ptr().cast(), 20, c"%#g".as_ptr(), 999_999.5) };
    assert!(room.starts_with(b"1.00000e+06\0"));
}

#[test]
fn whole_numbers_print_like_the_system_library() {
    for value in [0, 1, -1, 42, -12345, c_int::MAX, c_int::MIN] {
        for flags in ["", "-", "+", " ", "0", "+0", "-0"] {
            for size in ["", "3", "12", ".0", ".5", "9.4"] {
                same(&format!("x%{flags}{size}d"), value, 600);
            }
        }
    }
    same("%5c", 65, 600);
    same("%-5c", 65, 600);
    for size in [0, 1, 4, 20] {
        same("abcdef %d", 1234, size);
    }
}

#[test]
fn the_other_kinds_print() {
    let mut room = [0_u8; 200];
    let length = unsafe {
        format::snprintf(
            room.as_mut_ptr().cast(),
            room.len(),
            c"%s|%.2s|%5s|%-5s|%.*s|%llu|%lld|%x|%#X|%o|%#o|%zu|%%|%*d|%p".as_ptr(),
            c"one".as_ptr(),
            c"two".as_ptr(),
            c"abc".as_ptr(),
            c"abc".as_ptr(),
            1 as c_int,
            c"xyz".as_ptr(),
            u64::MAX,
            i64::MIN,
            48_879_u32,
            48_879_u32,
            8_u32,
            8_u32,
            7_usize,
            -4 as c_int,
            12 as c_int,
            core::ptr::without_provenance::<u8>(4096),
        )
    };
    let text = CStr::from_bytes_until_nul(&room).expect("an end");
    assert_eq!(
        text.to_str(),
        Ok(
            "one|tw|  abc|abc  |x|18446744073709551615|-9223372036854775808|beef|0XBEEF|10|010|7|%|12  |0x1000"
        )
    );
    assert_eq!(usize::try_from(length), Ok(text.to_bytes().len()));
}

#[test]
fn numbers_are_read_like_the_system_library() {
    let texts = [
        "",
        " ",
        "1",
        " 12.5x",
        "-3e4",
        "+.5",
        ".",
        "5.",
        "1e",
        "1e+",
        "1e5",
        "1E-5",
        "inf",
        "-Infinity",
        "nanx",
        "0x",
        "0x10",
        "0x1.8p3",
        "-0xA.Bp-2",
        "0xfffffffffffffffff",
        "0x1.fffffffffffff8p0",
        "0x1p-1080",
        "1e400",
        "1e-400",
        "4.9e-324",
        "0.1e1.5",
        "--1",
        "179769313486231580793728971405301",
        "0x.8",
        "0xg",
        "1e99999999999",
        "0x1p99999999",
    ];
    for source in texts {
        let source = CString::new(source).expect("no zero");
        let mut end = core::ptr::null_mut();
        let wanted = unsafe { strtod(source.as_ptr(), &raw mut end) };
        let wanted_length = unsafe { end.offset_from(source.as_ptr()) };
        let (value, length) = read_number(source.to_bytes());
        assert_eq!(isize::try_from(length), Ok(wanted_length), "{source:?}");
        let is_same = value.to_bits() == wanted.to_bits() || value.is_nan() && wanted.is_nan();
        assert!(is_same, "{source:?} {value} {wanted}");
        let mut end = core::ptr::null_mut();
        let ours = unsafe { number::strtod(source.as_ptr(), &raw mut end) };
        assert_eq!(ours.is_nan(), wanted.is_nan());
        assert_eq!(unsafe { end.offset_from(source.as_ptr()) }, wanted_length);
    }
}

#[test]
fn whole_numbers_are_read_like_the_system_library() {
    let texts = [
        "",
        "0",
        "12",
        " -1",
        "+7",
        "0x1F",
        "0x",
        "0xg",
        "077",
        "zz",
        "1010",
        "18446744073709551615",
        "18446744073709551616",
        "-18446744073709551616",
        "9z",
    ];
    for source in texts {
        for base in [0, 2, 8, 10, 16, 36] {
            let source = CString::new(source).expect("no zero");
            let mut end = core::ptr::null_mut();
            let wanted = unsafe { strtoull(source.as_ptr(), &raw mut end, base) };
            let length = unsafe { end.offset_from(source.as_ptr()) };
            let (value, ours) = read_whole(source.to_bytes(), base);
            let ours = isize::try_from(ours);
            assert_eq!((value, ours), (wanted, Ok(length)), "{source:?} {base}");
            let mut end = core::ptr::null_mut();
            let wide = unsafe { number::strtoull(source.as_ptr(), &raw mut end, base) };
            let long = unsafe { number::strtoul(source.as_ptr(), &raw mut end, base) };
            assert_eq!((wide, long), (wanted, wanted));
        }
    }
}

#[test]
fn numbers_split_like_the_system_library() {
    for value in NUMBERS.into_iter().filter(|value| value.is_finite()) {
        let mut power = 0;
        let fraction = unsafe { system_frexp(value, &raw mut power) };
        assert_eq!(split(value), (fraction, power));
        let mut ours = 0;
        assert_eq!(unsafe { number::frexp(value, &raw mut ours) }, fraction);
        assert_eq!(ours, power);
    }
    let parts = |value: f64| {
        let mut whole = 0.0;
        let rest = unsafe { number::modf(value, &raw mut whole) };
        [whole, rest].map(f64::to_bits)
    };
    assert_eq!(parts(-2.75), [-2.0, -0.75].map(f64::to_bits));
    for value in NUMBERS {
        assert_eq!(parts(value)[0], value.trunc().to_bits());
    }
    assert_eq!(parts(-3.0), [-3.0, -0.0].map(f64::to_bits));
    assert_eq!(parts(f64::INFINITY), [f64::INFINITY, 0.0].map(f64::to_bits));
}

#[test]
fn text_is_searched_compared_and_copied() {
    let source = c"hello";
    let offset = |found: *mut c_char| {
        (!found.is_null()).then(|| unsafe { found.offset_from(source.as_ptr()) })
    };
    unsafe {
        let start = source.as_ptr();
        assert_eq!(offset(text::strchr(start, b'l'.into())), Some(2));
        assert_eq!(offset(text::strchr(start, 0)), Some(5));
        assert_eq!(offset(text::strchr(start, b'z'.into())), None);
        assert_eq!(offset(text::strrchr(start, b'l'.into())), Some(3));
        assert_eq!(offset(text::strrchr(start, 0)), Some(5));
        assert_eq!(offset(text::strpbrk(start, c"xol".as_ptr())), Some(2));
        assert_eq!(offset(text::strpbrk(start, c"z".as_ptr())), None);
        assert_eq!(
            offset(text::memchr(start.cast(), b'o'.into(), 5).cast()),
            Some(4)
        );
        assert_eq!(
            offset(text::memchr(start.cast(), b'o'.into(), 4).cast()),
            None
        );
        assert_eq!(text::strcspn(start, c"lo".as_ptr()), 2);
        assert_eq!(text::strspn(start, c"eh".as_ptr()), 2);
        assert_eq!(text::strcmp(start, c"help".as_ptr()), -1);
        assert_eq!(text::strcmp(start, c"hell".as_ptr()), 1);
        assert_eq!(text::strcmp(start, start), 0);
        assert_eq!(text::strncmp(start, c"help".as_ptr(), 3), 0);
        let mut room = [7_u8; 16];
        let place = room.as_mut_ptr().cast();
        text::strcpy(place, c"ab".as_ptr());
        text::strcat(place, c"cd".as_ptr());
        text::strncat(place, c"efgh".as_ptr(), 2);
        assert_eq!(&room[..8], b"abcdef\0\x07");
        text::strncpy(room.as_mut_ptr().cast(), c"xy".as_ptr(), 4);
        assert_eq!(&room[..8], b"xy\0\0ef\0\x07");
        text::strncpy(room.as_mut_ptr().cast(), c"12345".as_ptr(), 3);
        assert_eq!(&room[..8], b"123\0ef\0\x07");
    }
}

#[test]
fn letters_are_sorted_into_kinds() {
    type Test = extern "C" fn(c_int) -> c_int;
    let kinds: [(Test, &str); 10] = [
        (text::isalnum, "Az5"),
        (text::isalpha, "Az"),
        (text::iscntrl, "\n"),
        (text::isdigit, "5"),
        (text::isgraph, "Az5_"),
        (text::islower, "z"),
        (text::ispunct, "_"),
        (text::isspace, " \n"),
        (text::isupper, "A"),
        (text::isxdigit, "A5"),
    ];
    for (test, members) in kinds {
        let found: Vec<u8> = b"Az5_ \n"
            .iter()
            .copied()
            .filter(|letter| test(c_int::from(*letter)) != 0)
            .collect();
        assert_eq!(found, members.as_bytes());
        assert_eq!(test(-1), 0);
        assert_eq!(test(200), 0);
    }
    assert_eq!(
        [b'A', b'z', b'5'].map(|letter| text::tolower(letter.into())),
        [97, 122, 53]
    );
    assert_eq!(
        [b'A', b'z', b'5'].map(|letter| text::toupper(letter.into())),
        [65, 90, 53]
    );
    assert_eq!([text::tolower(-1), text::toupper(300)], [-1, 300]);
}
