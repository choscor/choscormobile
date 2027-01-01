use core::cmp::Ordering;
use core::ffi::{CStr, c_char, c_int, c_void};
use core::{ptr, slice};

macro_rules! letter_tests {
    ($($name:ident: $test:expr;)*) => {
        $(
            #[cfg_attr(target_os = "none", unsafe(no_mangle))]
            pub extern "C" fn $name(letter: c_int) -> c_int {
                let test: fn(&u8) -> bool = $test;
                c_int::from(u8::try_from(letter).is_ok_and(|letter| test(&letter)))
            }
        )*
    };
}

letter_tests! {
    isalnum: u8::is_ascii_alphanumeric;
    isalpha: u8::is_ascii_alphabetic;
    iscntrl: u8::is_ascii_control;
    isdigit: u8::is_ascii_digit;
    isgraph: u8::is_ascii_graphic;
    islower: u8::is_ascii_lowercase;
    ispunct: u8::is_ascii_punctuation;
    isspace: |letter| is_space(*letter);
    isupper: u8::is_ascii_uppercase;
    isxdigit: u8::is_ascii_hexdigit;
}

pub const fn is_space(letter: u8) -> bool {
    letter == b' ' || (letter >= b'\t' && letter <= b'\r')
}

#[cfg_attr(target_os = "none", unsafe(no_mangle))]
pub extern "C" fn tolower(letter: c_int) -> c_int {
    u8::try_from(letter).map_or(letter, |byte| byte.to_ascii_lowercase().into())
}

#[cfg_attr(target_os = "none", unsafe(no_mangle))]
pub extern "C" fn toupper(letter: c_int) -> c_int {
    u8::try_from(letter).map_or(letter, |byte| byte.to_ascii_uppercase().into())
}

pub const unsafe fn bytes<'a>(text: *const c_char) -> &'a [u8] {
    unsafe { CStr::from_ptr(text) }.to_bytes()
}

pub const unsafe fn at_most<'a>(text: *const c_char, size: usize) -> &'a [u8] {
    let mut length = 0;
    while length < size && unsafe { *text.add(length) } != 0 {
        length += 1;
    }
    unsafe { slice::from_raw_parts(text.cast(), length) }
}

const fn as_byte(value: c_int) -> u8 {
    value.to_le_bytes()[0]
}

fn order(one: &[u8], other: &[u8]) -> c_int {
    match one.cmp(other) {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    }
}

unsafe fn put(to: *mut c_char, text: &[u8]) {
    unsafe {
        ptr::copy_nonoverlapping(text.as_ptr(), to.cast(), text.len());
        *to.add(text.len()) = 0;
    }
}

#[cfg_attr(target_os = "none", unsafe(no_mangle))]
pub unsafe extern "C" fn memchr(block: *const c_void, value: c_int, size: usize) -> *mut c_void {
    let bytes = unsafe { slice::from_raw_parts(block.cast::<u8>(), size) };
    bytes
        .iter()
        .position(|byte| *byte == as_byte(value))
        .map_or(ptr::null_mut(), |place| unsafe {
            block.add(place).cast_mut()
        })
}

unsafe fn place(text: *const c_char, place: Option<usize>) -> *mut c_char {
    place.map_or(ptr::null_mut(), |place| unsafe {
        text.add(place).cast_mut()
    })
}

#[cfg_attr(target_os = "none", unsafe(no_mangle))]
pub unsafe extern "C" fn strchr(text: *const c_char, letter: c_int) -> *mut c_char {
    let bytes = unsafe { CStr::from_ptr(text) }.to_bytes_with_nul();
    let found = bytes.iter().position(|byte| *byte == as_byte(letter));
    unsafe { place(text, found) }
}

#[cfg_attr(target_os = "none", unsafe(no_mangle))]
pub unsafe extern "C" fn strrchr(text: *const c_char, letter: c_int) -> *mut c_char {
    let bytes = unsafe { CStr::from_ptr(text) }.to_bytes_with_nul();
    let found = bytes.iter().rposition(|byte| *byte == as_byte(letter));
    unsafe { place(text, found) }
}

#[cfg_attr(target_os = "none", unsafe(no_mangle))]
pub unsafe extern "C" fn strpbrk(text: *const c_char, letters: *const c_char) -> *mut c_char {
    let (text_bytes, letters) = unsafe { (bytes(text), bytes(letters)) };
    let found = text_bytes.iter().position(|byte| letters.contains(byte));
    unsafe { place(text, found) }
}

#[cfg_attr(target_os = "none", unsafe(no_mangle))]
pub unsafe extern "C" fn strcspn(text: *const c_char, letters: *const c_char) -> usize {
    let (text, letters) = unsafe { (bytes(text), bytes(letters)) };
    text.iter()
        .take_while(|byte| !letters.contains(byte))
        .count()
}

#[cfg_attr(target_os = "none", unsafe(no_mangle))]
pub unsafe extern "C" fn strspn(text: *const c_char, letters: *const c_char) -> usize {
    let (text, letters) = unsafe { (bytes(text), bytes(letters)) };
    text.iter()
        .take_while(|byte| letters.contains(byte))
        .count()
}

#[cfg_attr(target_os = "none", unsafe(no_mangle))]
pub unsafe extern "C" fn strcmp(one: *const c_char, other: *const c_char) -> c_int {
    unsafe { order(bytes(one), bytes(other)) }
}

#[cfg_attr(target_os = "none", unsafe(no_mangle))]
pub unsafe extern "C" fn strncmp(one: *const c_char, other: *const c_char, size: usize) -> c_int {
    unsafe { order(at_most(one, size), at_most(other, size)) }
}

#[cfg_attr(target_os = "none", unsafe(no_mangle))]
pub unsafe extern "C" fn strcpy(to: *mut c_char, from: *const c_char) -> *mut c_char {
    unsafe { put(to, bytes(from)) };
    to
}

#[cfg_attr(target_os = "none", unsafe(no_mangle))]
pub const unsafe extern "C" fn strncpy(
    to: *mut c_char,
    from: *const c_char,
    size: usize,
) -> *mut c_char {
    let from = unsafe { at_most(from, size) };
    unsafe {
        ptr::copy_nonoverlapping(from.as_ptr(), to.cast(), from.len());
        ptr::write_bytes(to.add(from.len()), 0, size - from.len());
    }
    to
}

#[cfg_attr(target_os = "none", unsafe(no_mangle))]
pub unsafe extern "C" fn strcat(to: *mut c_char, from: *const c_char) -> *mut c_char {
    unsafe { put(to.add(bytes(to).len()), bytes(from)) };
    to
}

#[cfg_attr(target_os = "none", unsafe(no_mangle))]
pub unsafe extern "C" fn strncat(to: *mut c_char, from: *const c_char, size: usize) -> *mut c_char {
    unsafe { put(to.add(bytes(to).len()), at_most(from, size)) };
    to
}
