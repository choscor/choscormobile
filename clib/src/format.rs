use crate::text::{at_most, bytes};
use core::ffi::{VaList, c_char, c_double, c_int, c_longlong, c_uint, c_ulonglong};
use core::fmt::{self, Write};

const LONGEST: usize = 1500;
const MOST_DIGITS: usize = 1100;
const USUAL_DIGITS: usize = 6;

struct Output {
    room: *mut u8,
    size: usize,
    written: usize,
}

impl Output {
    fn put(&mut self, byte: u8) {
        if self.written + 1 < self.size {
            unsafe { *self.room.add(self.written) = byte };
        }
        self.written += 1;
    }

    fn put_all(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.put(*byte);
        }
    }

    fn repeat(&mut self, byte: u8, count: usize) {
        for _ in 0..count {
            self.put(byte);
        }
    }

    fn finish(self) -> c_int {
        if self.size > 0 {
            unsafe { *self.room.add(self.written.min(self.size - 1)) = 0 };
        }
        c_int::try_from(self.written).unwrap_or(-1)
    }
}

struct Digits {
    bytes: [u8; LONGEST],
    length: usize,
}

impl Digits {
    const fn new() -> Self {
        Self {
            bytes: [0; LONGEST],
            length: 0,
        }
    }

    fn of(text: fmt::Arguments) -> Self {
        let mut digits = Self::new();
        digits.add(text);
        digits
    }

    fn add(&mut self, text: fmt::Arguments) {
        let _ = self.write_fmt(text);
    }

    fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.length]
    }

    fn drop_zeros(&mut self) {
        if self.as_bytes().contains(&b'.') {
            while self.as_bytes().ends_with(b"0") {
                self.length -= 1;
            }
            if self.as_bytes().ends_with(b".") {
                self.length -= 1;
            }
        }
    }
}

impl Write for Digits {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let end = self.length + text.len();
        let room = self.bytes.get_mut(self.length..end).ok_or(fmt::Error)?;
        room.copy_from_slice(text.as_bytes());
        self.length = end;
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Fill {
    Before,
    After,
    Zeros,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Length {
    Usual,
    Long,
}

struct Item {
    fill: Fill,
    plus: &'static [u8],
    is_full: bool,
    width: usize,
    precision: Option<usize>,
    length: Length,
}

impl Item {
    fn write(&self, output: &mut Output, sign: &[u8], body: &[u8]) {
        let missing = self.width.saturating_sub(sign.len() + body.len());
        if self.fill == Fill::Before {
            output.repeat(b' ', missing);
        }
        output.put_all(sign);
        if self.fill == Fill::Zeros {
            output.repeat(b'0', missing);
        }
        output.put_all(body);
        if self.fill == Fill::After {
            output.repeat(b' ', missing);
        }
    }

    const fn sign(&self, is_negative: bool) -> &'static [u8] {
        if is_negative { b"-" } else { self.plus }
    }

    fn write_whole(mut self, output: &mut Output, sign: &[u8], digits: &Digits) {
        let Some(precision) = self.precision else {
            return self.write(output, sign, digits.as_bytes());
        };
        if self.fill == Fill::Zeros {
            self.fill = Fill::Before;
        }
        let digits = digits.as_bytes();
        let digits = if digits == b"0" && precision == 0 {
            &[]
        } else {
            digits
        };
        let mut padded = Digits::new();
        for _ in digits.len()..precision.min(MOST_DIGITS) {
            padded.add(format_args!("0"));
        }
        padded.add(format_args!("{}", str::from_utf8(digits).unwrap_or("")));
        self.write(output, sign, padded.as_bytes());
    }

    fn write_number(mut self, output: &mut Output, kind: u8, value: f64) {
        let sign = self.sign(value.is_sign_negative());
        let size = value.abs();
        if !size.is_finite() {
            if self.fill == Fill::Zeros {
                self.fill = Fill::Before;
            }
            let mut name = if size.is_nan() { *b"nan" } else { *b"inf" };
            if kind.is_ascii_uppercase() {
                name.make_ascii_uppercase();
            }
            return self.write(output, sign, &name);
        }
        let precision = self.precision.unwrap_or(USUAL_DIGITS).min(MOST_DIGITS);
        let mut digits = match kind.to_ascii_lowercase() {
            b'f' => Digits::of(format_args!("{size:.precision$}")),
            b'e' => with_power(size, precision, false, self.is_full),
            _ => shortest(size, precision.max(1), self.is_full),
        };
        if self.is_full && precision == 0 && kind.eq_ignore_ascii_case(&b'f') {
            digits.add(format_args!("."));
        }
        let length = digits.length;
        if kind.is_ascii_uppercase() {
            digits.bytes[..length].make_ascii_uppercase();
        }
        self.write(output, sign, digits.as_bytes());
    }
}

fn power_of_ten(digits: &Digits) -> (usize, i32) {
    let bytes = digits.as_bytes();
    let marker = bytes.iter().position(|byte| *byte == b'e').unwrap_or(0);
    let power = str::from_utf8(&bytes[marker + 1..])
        .ok()
        .and_then(|power| power.parse().ok());
    (marker, power.unwrap_or(0))
}

fn with_power(size: f64, precision: usize, drops_zeros: bool, is_full: bool) -> Digits {
    let mut digits = Digits::of(format_args!("{size:.precision$e}"));
    let (marker, power) = power_of_ten(&digits);
    digits.length = marker;
    if drops_zeros {
        digits.drop_zeros();
    }
    if is_full && precision == 0 {
        digits.add(format_args!("."));
    }
    let sign = if power < 0 { '-' } else { '+' };
    digits.add(format_args!("e{sign}{:02}", power.unsigned_abs()));
    digits
}

fn shortest(size: f64, precision: usize, is_full: bool) -> Digits {
    let most = i32::try_from(precision).unwrap_or(i32::MAX);
    let scientific = Digits::of(format_args!("{size:.*e}", precision - 1));
    let (_, power) = power_of_ten(&scientific);
    if power < -4 || power >= most {
        return with_power(size, precision - 1, !is_full, is_full);
    }
    let after = usize::try_from(most - 1 - power).unwrap_or(0);
    let mut digits = Digits::of(format_args!("{size:.after$}"));
    if !is_full {
        digits.drop_zeros();
    } else if after == 0 {
        digits.add(format_args!("."));
    }
    digits
}

struct Reader {
    next: *const u8,
}

impl Reader {
    const fn peek(&self) -> u8 {
        unsafe { *self.next }
    }

    const fn take(&mut self) -> u8 {
        let byte = self.peek();
        if byte != 0 {
            self.next = unsafe { self.next.add(1) };
        }
        byte
    }

    const fn take_if(&mut self, byte: u8) -> bool {
        let is_next = self.peek() == byte;
        if is_next {
            self.take();
        }
        is_next
    }

    fn count(&mut self, values: &mut VaList) -> c_int {
        if self.take_if(b'*') {
            return unsafe { values.next_arg() };
        }
        let mut total: c_int = 0;
        while self.peek().is_ascii_digit() {
            let digit = c_int::from(self.take() - b'0');
            total = total.saturating_mul(10).saturating_add(digit);
        }
        total
    }

    fn item(&mut self, values: &mut VaList) -> Item {
        let mut fill = Fill::Before;
        let mut plus: &[u8] = b"";
        let mut is_full = false;
        loop {
            match self.peek() {
                b'-' => fill = Fill::After,
                b'0' if fill == Fill::Before => fill = Fill::Zeros,
                b'+' => plus = b"+",
                b' ' if plus.is_empty() => plus = b" ",
                b'0' | b' ' => {}
                b'#' => is_full = true,
                _ => break,
            }
            self.take();
        }
        let width = self.count(values);
        if width < 0 {
            fill = Fill::After;
        }
        let precision = self.take_if(b'.').then(|| self.count(values));
        let mut length = Length::Usual;
        while matches!(self.peek(), b'h' | b'l' | b'j' | b'z' | b't') {
            if self.take() != b'h' {
                length = Length::Long;
            }
        }
        Item {
            fill,
            plus,
            is_full,
            width: usize::try_from(width.unsigned_abs()).unwrap_or(0),
            precision: precision.and_then(|precision| usize::try_from(precision).ok()),
            length,
        }
    }
}

unsafe fn write_item(output: &mut Output, kind: u8, item: Item, values: &mut VaList) {
    let is_long = item.length == Length::Long;
    match kind {
        b'd' | b'i' => {
            let value = if is_long {
                unsafe { values.next_arg::<c_longlong>() }
            } else {
                unsafe { values.next_arg::<c_int>() }.into()
            };
            let sign = item.sign(value < 0);
            let digits = Digits::of(format_args!("{}", value.unsigned_abs()));
            item.write_whole(output, sign, &digits);
        }
        b'u' | b'o' | b'x' | b'X' => {
            let value = if is_long {
                unsafe { values.next_arg::<c_ulonglong>() }
            } else {
                unsafe { values.next_arg::<c_uint>() }.into()
            };
            let (prefix, digits): (&[u8], _) = match kind {
                b'u' => (b"", Digits::of(format_args!("{value}"))),
                b'o' if item.is_full && value != 0 => (b"", Digits::of(format_args!("0{value:o}"))),
                b'o' => (b"", Digits::of(format_args!("{value:o}"))),
                b'x' => (b"0x", Digits::of(format_args!("{value:x}"))),
                _ => (b"0X", Digits::of(format_args!("{value:X}"))),
            };
            let prefix = if item.is_full && value != 0 {
                prefix
            } else {
                b""
            };
            item.write_whole(output, prefix, &digits);
        }
        b'p' => {
            let address = unsafe { values.next_arg::<*const u8>() }.addr();
            item.write(
                output,
                b"",
                Digits::of(format_args!("{address:#x}")).as_bytes(),
            );
        }
        b'c' => {
            let letter = unsafe { values.next_arg::<c_int>() };
            item.write(output, b"", &letter.to_le_bytes()[..1]);
        }
        b's' => {
            let text = unsafe { values.next_arg::<*const c_char>() };
            let text = match item.precision {
                Some(precision) => unsafe { at_most(text, precision) },
                None => unsafe { bytes(text) },
            };
            item.write(output, b"", text);
        }
        b'e' | b'E' | b'f' | b'F' | b'g' | b'G' => {
            let value = unsafe { values.next_arg::<c_double>() };
            item.write_number(output, kind, value);
        }
        other => output.put(other),
    }
}

#[cfg_attr(target_os = "none", unsafe(no_mangle))]
pub unsafe extern "C" fn vsnprintf(
    room: *mut c_char,
    size: usize,
    format: *const c_char,
    mut values: VaList,
) -> c_int {
    let mut output = Output {
        room: room.cast(),
        size,
        written: 0,
    };
    let mut reader = Reader {
        next: format.cast(),
    };
    loop {
        match reader.take() {
            0 => return output.finish(),
            b'%' => {
                let item = reader.item(&mut values);
                let kind = reader.take();
                if kind == 0 {
                    return output.finish();
                }
                unsafe { write_item(&mut output, kind, item, &mut values) };
            }
            byte => output.put(byte),
        }
    }
}

#[cfg_attr(target_os = "none", unsafe(no_mangle))]
pub unsafe extern "C" fn snprintf(
    room: *mut c_char,
    size: usize,
    format: *const c_char,
    values: ...
) -> c_int {
    unsafe { vsnprintf(room, size, format, values) }
}
