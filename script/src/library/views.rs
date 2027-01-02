use super::array::{Subject, shared};
use super::global::{Decoded, Ending, from_base64};
use super::{class, method};
use crate::big::Big;
use crate::heap::{ObjectRef, Value};
use crate::names;
use crate::numbers;
use crate::object::{Kind, Number, View};
use crate::run::{Call, Done, Engine, Found, Known, Native};
use crate::shape::Flags;
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Ordering;

const NUMBERS: [(Number, Known, &Native); 12] = [
    (Number::I8, Known::I8, &INT_8),
    (Number::U8, Known::U8, &UINT_8),
    (Number::Clamped, Known::Clamped, &CLAMPED),
    (Number::I16, Known::I16, &INT_16),
    (Number::U16, Known::U16, &UINT_16),
    (Number::I32, Known::I32, &INT_32),
    (Number::U32, Known::U32, &UINT_32),
    (Number::F16, Known::F16, &FLOAT_16),
    (Number::F32, Known::F32, &FLOAT_32),
    (Number::F64, Known::F64, &FLOAT_64),
    (Number::I64, Known::I64, &BIG_INT_64),
    (Number::U64, Known::U64, &BIG_UINT_64),
];

macro_rules! views {
    ($($place:ident $name:literal $number:ident,)*) => {
        $(static $place: Native = class($name, 3, |engine, call| {
            engine.new_view(call, Number::$number)
        });)*
    };
}

views! {
    INT_8 "Int8Array" I8,
    UINT_8 "Uint8Array" U8,
    CLAMPED "Uint8ClampedArray" Clamped,
    INT_16 "Int16Array" I16,
    UINT_16 "Uint16Array" U16,
    INT_32 "Int32Array" I32,
    UINT_32 "Uint32Array" U32,
    FLOAT_16 "Float16Array" F16,
    FLOAT_32 "Float32Array" F32,
    FLOAT_64 "Float64Array" F64,
    BIG_INT_64 "BigInt64Array" I64,
    BIG_UINT_64 "BigUint64Array" U64,
}

static TYPED_ARRAY: Native = class("TypedArray", 0, |engine, _| {
    Err(engine.wrong("Abstract class TypedArray not directly constructable"))
});

static BUFFER: Native = class("ArrayBuffer", 1, |engine, call| {
    let class = engine.only_new(call)?;
    let length = engine.argument(call, 0);
    let length = engine.to_index(length)?;
    let options = engine.argument(call, 1);
    let mut most = None;
    if let Value::Object(_) = options {
        let name = engine.heap.atoms.intern("maxByteLength");
        let value = engine.get(options, name)?;
        if value != Value::Undefined {
            most = Some(engine.to_index(value)?);
        }
    }
    let prototype = engine.prototype_of(class, Known::Buffer)?;
    if most.is_some_and(|most| length > most) {
        return Err(engine.out_of_range("Invalid array buffer max length"));
    }
    engine.room_for(most.unwrap_or(length))?;
    let buffer = engine.buffer(vec![0; length]);
    engine.set_prototype(buffer, Some(prototype))?;
    engine.heap.object_mut(buffer).elements = match most {
        Some(most) => Vec::from([Value::Number(numbers::from_usize(most))]),
        None => Vec::new(),
    };
    Ok(Value::Object(buffer))
});

static DATA_VIEW: Native = class("DataView", 1, |engine, call| {
    let class = engine.only_new(call)?;
    let buffer = engine.argument(call, 0);
    let buffer = engine.buffer_in(buffer)?;
    let start = engine.argument(call, 1);
    let start = engine.to_index(start)?;
    engine.still_there(buffer)?;
    let size = engine.bytes_in(buffer);
    if start > size {
        return Err(engine.out_of_range("Start offset is outside the bounds of the buffer"));
    }
    let length = engine.argument(call, 2);
    let length = if length == Value::Undefined {
        (!engine.may_grow(buffer)).then(|| size - start)
    } else {
        let length = engine.to_index(length)?;
        if length > size - start {
            return Err(engine.out_of_range("Invalid DataView length"));
        }
        Some(length)
    };
    let prototype = engine.prototype_of(class, Known::View)?;
    engine.still_there(buffer)?;
    let size = engine.bytes_in(buffer);
    if start > size || length.is_some_and(|length| length > size - start) {
        return Err(engine.out_of_range("Invalid DataView length"));
    }
    let view = View {
        buffer,
        number: Number::U8,
        start,
        length,
    };
    let object = engine
        .heap
        .plain(Some(prototype), Kind::Data(Box::new(view)));
    Ok(Value::Object(object))
});

static BUFFER_STATICS: &[Native] = &[method("isView", 1, |engine, call| {
    let is_view = match engine.argument(call, 0) {
        Value::Object(object) => {
            matches!(
                engine.heap.object(object).kind,
                Kind::View(_) | Kind::Data(_)
            )
        }
        _ => false,
    };
    Ok(Value::Bool(is_view))
})];

static BUFFER_METHODS: &[Native] = &[
    method("get byteLength", 0, |engine, call| {
        let buffer = engine.buffer_in(call.this)?;
        let length = engine.bytes_in(buffer);
        Ok(Value::Number(numbers::from_usize(length)))
    }),
    method("get maxByteLength", 0, |engine, call| {
        let buffer = engine.buffer_in(call.this)?;
        let here = engine.heap.object(buffer);
        if here.is_fixed {
            return Ok(Value::Number(0.0));
        }
        let length = engine.bytes_in(buffer);
        let most = here.elements.first().copied();
        Ok(most.unwrap_or(Value::Number(numbers::from_usize(length))))
    }),
    method("get resizable", 0, |engine, call| {
        let buffer = engine.buffer_in(call.this)?;
        Ok(Value::Bool(engine.may_grow(buffer)))
    }),
    method("get detached", 0, |engine, call| {
        let buffer = engine.buffer_in(call.this)?;
        Ok(Value::Bool(engine.heap.object(buffer).is_fixed))
    }),
    method("resize", 1, |engine, call| {
        let buffer = engine.buffer_in(call.this)?;
        let most = engine.heap.object(buffer).elements.first().copied();
        let Some(Value::Number(most)) = most else {
            return Err(engine.wrong("This buffer cannot be resized"));
        };
        let length = engine.argument(call, 0);
        let length = engine.to_index(length)?;
        engine.still_there(buffer)?;
        if length > numbers::to_usize(most) {
            return Err(engine.out_of_range("Invalid length"));
        }
        if let Some(bytes) = engine.bytes_mut(buffer) {
            bytes.resize(length, 0);
        }
        Ok(Value::Undefined)
    }),
    method("slice", 2, |engine, call| {
        let buffer = engine.buffer_in(call.this)?;
        engine.still_there(buffer)?;
        let length = numbers::from_usize(engine.bytes_in(buffer));
        let (start, end) = (engine.argument(call, 0), engine.argument(call, 1));
        let start = numbers::to_usize(engine.place_in(start, length, 0.0)?);
        let end = numbers::to_usize(engine.place_in(end, length, length)?);
        let count = end.saturating_sub(start);
        let prototype = engine.known(Known::Buffer);
        let other = engine.own_data(prototype, names::CONSTRUCTOR);
        let class = engine.species(buffer, other.unwrap_or_default())?;
        let result = engine.make(class, &[Value::Number(numbers::from_usize(count))])?;
        let target = engine.buffer_in(result)?;
        engine.still_there(target)?;
        if target == buffer || engine.bytes_in(target) < count {
            return Err(engine.wrong("The new buffer does not fit"));
        }
        engine.still_there(buffer)?;
        let bytes = engine.bytes(buffer);
        let end = end.min(bytes.len());
        let part = bytes.get(start..end).unwrap_or_default().to_vec();
        if let Some(bytes) = engine.bytes_mut(target) {
            bytes[..part.len()].copy_from_slice(&part);
        }
        Ok(result)
    }),
    method("transfer", 0, |engine, call| engine.move_buffer(call, true)),
    method("transferToFixedLength", 0, |engine, call| {
        engine.move_buffer(call, false)
    }),
];

static SHARED: &[Native] = shared!(Engine::view_subject, Engine::view_subject);

static VIEW_STATICS: &[Native] = &[
    method("from", 1, |engine, call| {
        if !engine.is_constructor(call.this) {
            return Err(engine.not_a_constructor(call.this));
        }
        let (values, work) = (engine.argument(call, 0), engine.argument(call, 1));
        let this = engine.argument(call, 2);
        if work != Value::Undefined {
            engine.callable(work)?;
        }
        let values = engine.list_or_iterable(values)?;
        let length = Value::Number(numbers::from_usize(values.len()));
        let result = engine.make_view(call.this, &[length], values.len())?;
        for (place, mut value) in values.into_iter().enumerate() {
            let number = numbers::from_usize(place);
            if work != Value::Undefined {
                value = engine.call(work, this, &[value, Value::Number(number)])?;
            }
            engine.set_at(result, number, value)?;
        }
        Ok(Value::Object(result))
    }),
    method("of", 0, |engine, call| {
        if !engine.is_constructor(call.this) {
            return Err(engine.not_a_constructor(call.this));
        }
        let values = engine.arguments(call, 0);
        let length = Value::Number(numbers::from_usize(values.len()));
        let result = engine.make_view(call.this, &[length], values.len())?;
        for (place, value) in values.into_iter().enumerate() {
            engine.set_at(result, numbers::from_usize(place), value)?;
        }
        Ok(Value::Object(result))
    }),
];

static VIEW_METHODS: &[Native] = &[
    method("get buffer", 0, |engine, call| {
        let view = engine.view_in(call.this)?;
        Ok(Value::Object(view.buffer))
    }),
    method("get byteLength", 0, |engine, call| {
        let view = engine.view_in(call.this)?;
        let length = engine.view_count(&view).unwrap_or(0) * size_of(view.number);
        Ok(Value::Number(numbers::from_usize(length)))
    }),
    method("get byteOffset", 0, |engine, call| {
        let view = engine.view_in(call.this)?;
        let start = engine.view_count(&view).map_or(0, |_| view.start);
        Ok(Value::Number(numbers::from_usize(start)))
    }),
    method("get length", 0, |engine, call| {
        let view = engine.view_in(call.this)?;
        let length = engine.view_count(&view).unwrap_or(0);
        Ok(Value::Number(numbers::from_usize(length)))
    }),
    method("get [Symbol.toStringTag]", 0, |engine, call| {
        let Ok(view) = engine.view_in(call.this) else {
            return Ok(Value::Undefined);
        };
        let found = NUMBERS.iter().find(|(number, ..)| *number == view.number);
        let name = found.map_or("", |(_, _, native)| native.name);
        Ok(engine.heap.str(name))
    }),
    method("fill", 1, |engine, call| {
        let (object, length) = engine.view_subject(call)?;
        let view = engine.view_in(call.this)?;
        let value = engine.argument(call, 0);
        let value = engine.element_of(view.number, value)?;
        let (start, end) = (engine.argument(call, 1), engine.argument(call, 2));
        let start = numbers::to_usize(engine.place_in(start, length, 0.0)?);
        let end = numbers::to_usize(engine.place_in(end, length, length)?);
        let Some(now) = engine.view_count(&view) else {
            return Err(engine.wrong("The buffer of this typed array is gone"));
        };
        for place in start..end.min(now) {
            engine.put_element(&view, place, value);
        }
        Ok(Value::Object(object))
    }),
    method("filter", 1, |engine, call| {
        let subject = engine.view_subject(call)?;
        let mut kept = Vec::new();
        engine.each_item(subject, call, |engine, value, answer, _| {
            if engine.is_true(answer) {
                kept.push(value);
            }
            Ok(None)
        })?;
        let result = engine.view_like(subject.0, kept.len())?;
        for (place, value) in kept.into_iter().enumerate() {
            engine.set_at(result, numbers::from_usize(place), value)?;
        }
        Ok(Value::Object(result))
    }),
    method("map", 1, |engine, call| {
        let subject = engine.view_subject(call)?;
        let work = engine.argument(call, 0);
        engine.callable(work)?;
        let result = engine.view_like(subject.0, numbers::to_usize(subject.1))?;
        engine.each_item(subject, call, |engine, _, answer, place| {
            engine.set_at(result, place, answer)?;
            Ok(None)
        })?;
        Ok(Value::Object(result))
    }),
    method("set", 1, |engine, call| {
        let view = engine.view_in(call.this)?;
        let start = engine.argument(call, 1);
        let start = engine.to_whole(start)?;
        if start < 0.0 {
            return Err(engine.out_of_range("offset is out of bounds"));
        }
        let Some(length) = engine.view_count(&view) else {
            return Err(engine.wrong("The buffer of this typed array is gone"));
        };
        let source = engine.argument(call, 0);
        let source = engine.to_object(source)?;
        let is_view = matches!(engine.heap.object(source).kind, Kind::View(_));
        let count = if is_view {
            let other = engine.view_in(Value::Object(source))?;
            if is_big(other.number) != is_big(view.number) {
                return Err(engine.wrong("Cannot mix BigInt and other types"));
            }
            match engine.view_count(&other) {
                Some(count) => numbers::from_usize(count),
                None => return Err(engine.wrong("The buffer of this typed array is gone")),
            }
        } else {
            engine.length_of(source)?
        };
        if start + count > numbers::from_usize(length) {
            return Err(engine.out_of_range("offset is out of bounds"));
        }
        let start = numbers::to_usize(start);
        if is_view {
            let values = engine.all_items((source, count))?;
            for (place, value) in values.into_iter().enumerate() {
                let value = engine.element_of(view.number, value)?;
                engine.put_element(&view, start + place, value);
            }
            return Ok(Value::Undefined);
        }
        for place in 0..numbers::to_usize(count) {
            let value = engine.at(source, numbers::from_usize(place))?;
            let value = engine.element_of(view.number, value)?;
            if engine
                .view_count(&view)
                .is_some_and(|now| start + place < now)
            {
                engine.put_element(&view, start + place, value);
            }
            engine.count_step()?;
        }
        Ok(Value::Undefined)
    }),
    method("slice", 2, |engine, call| {
        let (object, length) = engine.view_subject(call)?;
        let (start, end) = (engine.argument(call, 0), engine.argument(call, 1));
        let start = engine.place_in(start, length, 0.0)?;
        let mut end = engine.place_in(end, length, length)?;
        let count = (end - start).max(0.0);
        let result = engine.view_like(object, numbers::to_usize(count))?;
        if count > 0.0 {
            let Some(now) = engine.view_length(object) else {
                return Err(engine.wrong("The buffer of this typed array is gone"));
            };
            end = end.min(numbers::from_usize(now));
            let (one, two) = (
                engine.view_in(call.this)?,
                engine.view_in(Value::Object(result))?,
            );
            if one.number == two.number {
                let size = size_of(one.number);
                let from = one.start + numbers::to_usize(start) * size;
                let bytes = numbers::to_usize((end - start).max(0.0)) * size;
                for step in 0..bytes {
                    let byte = engine.bytes(one.buffer).get(from + step).copied();
                    if let Some(bytes) = engine.bytes_mut(two.buffer)
                        && let Some(slot) = bytes.get_mut(two.start + step)
                    {
                        *slot = byte.unwrap_or(0);
                    }
                }
                return Ok(Value::Object(result));
            }
            let mut place = start;
            while place < end {
                let value = engine.at(object, place)?;
                engine.set_at(result, place - start, value)?;
                place += 1.0;
            }
        }
        Ok(Value::Object(result))
    }),
    method("sort", 1, |engine, call| {
        let compare = engine.comparer(call)?;
        let (object, length) = engine.view_subject(call)?;
        let values = engine.sorted_elements((object, length), compare)?;
        let view = engine.view_in(call.this)?;
        let now = engine.view_count(&view).unwrap_or(0);
        for (place, value) in values.into_iter().enumerate().take(now) {
            let value = engine.element_of(view.number, value)?;
            engine.put_element(&view, place, value);
        }
        Ok(Value::Object(object))
    }),
    method("subarray", 2, |engine, call| {
        let view = engine.view_in(call.this)?;
        let length = numbers::from_usize(engine.view_count(&view).unwrap_or(0));
        let (start, end) = (engine.argument(call, 0), engine.argument(call, 1));
        let start = engine.place_in(start, length, 0.0)?;
        let follows = end == Value::Undefined && view.length.is_none();
        let end = engine.place_in(end, length, length)?;
        let offset = view.start + numbers::to_usize(start) * size_of(view.number);
        let mut values = Vec::from([
            Value::Object(view.buffer),
            Value::Number(numbers::from_usize(offset)),
        ]);
        if !follows {
            values.push(Value::Number((end - start).max(0.0)));
        }
        let object = engine.object_argument(call.this)?;
        let class = engine.view_class(object, view.number)?;
        let result = engine.make(class, &values)?;
        engine.same_content(result, view.number)
    }),
    method("toReversed", 0, |engine, call| {
        let subject = engine.view_subject(call)?;
        let mut values = engine.all_items(subject)?;
        values.reverse();
        engine.view_from(subject.0, values)
    }),
    method("toSorted", 1, |engine, call| {
        let compare = engine.comparer(call)?;
        let subject = engine.view_subject(call)?;
        let values = engine.sorted_elements(subject, compare)?;
        engine.view_from(subject.0, values)
    }),
    method("with", 2, |engine, call| {
        let subject = engine.view_subject(call)?;
        let view = engine.view_in(call.this)?;
        let (place, value) = (engine.argument(call, 0), engine.argument(call, 1));
        let mut place = engine.to_whole(place)?;
        if place < 0.0 {
            place += subject.1;
        }
        let value = if is_big(view.number) {
            let big = engine.to_big(value)?;
            engine.heap.big((*big).clone())
        } else {
            Value::Number(engine.to_number(value)?)
        };
        let now = numbers::from_usize(engine.view_count(&view).unwrap_or(0));
        if place < 0.0 || place >= now {
            return Err(engine.out_of_range("Invalid typed array index"));
        }
        let mut values = engine.all_items(subject)?;
        if let Some(slot) = values.get_mut(numbers::to_usize(place)) {
            *slot = value;
        }
        engine.view_from(subject.0, values)
    }),
];

macro_rules! data {
    ($($get:literal $set:literal $number:ident,)*) => {
        &[
            $(
                method($get, 1, |engine, call| engine.read_data(call, Number::$number)),
                method($set, 2, |engine, call| engine.write_data(call, Number::$number)),
            )*
            method("get buffer", 0, |engine, call| {
                Ok(Value::Object(engine.data_in(call.this)?.buffer))
            }),
            method("get byteLength", 0, |engine, call| {
                let view = engine.data_in(call.this)?;
                let length = engine.view_count(&view).unwrap_or(0);
                Ok(Value::Number(numbers::from_usize(length)))
            }),
            method("get byteOffset", 0, |engine, call| {
                let view = engine.data_in(call.this)?;
                let start = engine.view_count(&view).map_or(0, |_| view.start);
                Ok(Value::Number(numbers::from_usize(start)))
            }),
        ]
    };
}

static DATA_METHODS: &[Native] = data! {
    "getInt8" "setInt8" I8,
    "getUint8" "setUint8" U8,
    "getInt16" "setInt16" I16,
    "getUint16" "setUint16" U16,
    "getInt32" "setInt32" I32,
    "getUint32" "setUint32" U32,
    "getFloat16" "setFloat16" F16,
    "getFloat32" "setFloat32" F32,
    "getFloat64" "setFloat64" F64,
    "getBigInt64" "setBigInt64" I64,
    "getBigUint64" "setBigUint64" U64,
};

const NO_NATIVES: &[Native] = &[];

static UINT_8_STATICS: &[Native] = &[
    method("fromBase64", 1, |engine, call| {
        let (text, is_url, ending) = engine.base64_input(call)?;
        let decoded = from_base64(&text, is_url, ending, usize::MAX);
        if !decoded.is_right {
            return Err(engine.wrong_text());
        }
        Ok(engine.byte_array(decoded.bytes))
    }),
    method("fromHex", 1, |engine, call| {
        let text = engine.only_text(call)?;
        let decoded = from_hex(&text, usize::MAX);
        if !decoded.is_right {
            return Err(engine.wrong_text());
        }
        Ok(engine.byte_array(decoded.bytes))
    }),
];

static UINT_8_METHODS: &[Native] = &[
    method("toBase64", 0, |engine, call| {
        engine.only_bytes(call)?;
        let options = engine.argument(call, 0);
        let is_url = engine.is_url_alphabet(options)?;
        let mut is_bare = false;
        if options != Value::Undefined {
            let name = engine.heap.atoms.intern("omitPadding");
            let value = engine.get(options, name)?;
            is_bare = engine.is_true(value);
        }
        let bytes = engine.view_bytes(call.this)?;
        let text = super::global::to_base64(&bytes, is_url);
        let text = if is_bare {
            text.trim_end_matches('=')
        } else {
            &text
        };
        Ok(engine.heap.str(text))
    }),
    method("toHex", 0, |engine, call| {
        use core::fmt::Write as _;
        engine.only_bytes(call)?;
        let bytes = engine.view_bytes(call.this)?;
        let mut text = String::new();
        for byte in bytes {
            write!(text, "{byte:02x}").ok();
        }
        Ok(engine.heap.str(&text))
    }),
    method("setFromBase64", 1, |engine, call| {
        engine.only_bytes(call)?;
        let (text, is_url, ending) = engine.base64_input(call)?;
        let (object, length) = engine.view_subject(call)?;
        let most = numbers::to_usize(length);
        engine.take_decoded(object, &from_base64(&text, is_url, ending, most))
    }),
    method("setFromHex", 1, |engine, call| {
        engine.only_bytes(call)?;
        let text = engine.only_text(call)?;
        let (object, length) = engine.view_subject(call)?;
        engine.take_decoded(object, &from_hex(&text, numbers::to_usize(length)))
    }),
];

fn from_hex(letters: &[char], most: usize) -> Decoded {
    let mut bytes = Vec::new();
    let mut is_right = letters.len().is_multiple_of(2);
    if is_right {
        for pair in letters.chunks(2).take(most) {
            let whole = pair
                .iter()
                .try_fold(0, |whole, letter| Some(whole * 16 + letter.to_digit(16)?));
            let Some(byte) = whole.and_then(|whole| u8::try_from(whole).ok()) else {
                is_right = false;
                break;
            };
            bytes.push(byte);
        }
    }
    Decoded {
        read: bytes.len() * 2,
        bytes,
        is_right,
    }
}

pub fn prepare(engine: &mut Engine) {
    let class = engine.add_global_class(&BUFFER, Known::Buffer, BUFFER_STATICS, BUFFER_METHODS);
    engine.add_species(class);
    engine.add_tag(engine.known(Known::Buffer), "ArrayBuffer");
    engine.add_global_class(&DATA_VIEW, Known::View, &[], DATA_METHODS);
    engine.add_tag(engine.known(Known::View), "DataView");
    let prototype = engine.fresh_prototype(Known::TypedArray, Known::Object);
    let base = engine.add_class(&TYPED_ARRAY, prototype, VIEW_STATICS, VIEW_METHODS);
    engine.add_species(base);
    engine.add_methods(prototype, SHARED);
    engine.set_known(Known::TypedArrayClass, base);
    let values = engine.heap.atoms.intern("values");
    let values = engine.own_data(prototype, values).unwrap_or_default();
    let hidden = Flags::HIDDEN;
    engine
        .heap
        .add_slot(prototype, names::ITERATOR, values, hidden);
    let list = engine.known(Known::Array);
    let text = engine.own_data(list, names::TO_STRING).unwrap_or_default();
    engine
        .heap
        .add_slot(prototype, names::TO_STRING, text, hidden);
    for (number, known, native) in NUMBERS {
        let prototype = engine.fresh_prototype(known, Known::TypedArray);
        let (statics, methods) = if number == Number::U8 {
            (UINT_8_STATICS, UINT_8_METHODS)
        } else {
            (NO_NATIVES, NO_NATIVES)
        };
        let class = engine.add_class(native, prototype, statics, methods);
        engine.set_prototype(class, Some(base)).ok();
        let size = Value::Number(numbers::from_usize(size_of(number)));
        for object in [class, prototype] {
            engine.add_value(object, "BYTES_PER_ELEMENT", size, Flags::NONE);
        }
        engine.add_global(native.name, Value::Object(class));
    }
}

const fn size_of(number: Number) -> usize {
    match number {
        Number::I8 | Number::U8 | Number::Clamped => 1,
        Number::I16 | Number::U16 | Number::F16 => 2,
        Number::I32 | Number::U32 | Number::F32 => 4,
        Number::F64 | Number::I64 | Number::U64 => 8,
    }
}

const fn is_big(number: Number) -> bool {
    matches!(number, Number::I64 | Number::U64)
}

pub fn from_half(bits: u16) -> f64 {
    let sign = if bits >> 15 == 1 { -1.0 } else { 1.0 };
    let (power, part) = (i32::from(bits >> 10 & 0x1F), f64::from(bits & 0x3FF));
    let scale = choscormobile_math::two_to;
    sign * match power {
        0 => part * scale(-24),
        31 if part == 0.0 => f64::INFINITY,
        31 => f64::NAN,
        _ => (1024.0 + part) * scale(power - 25),
    }
}

pub fn to_half(value: f64) -> u16 {
    let sign = if value.is_sign_negative() { 0x8000 } else { 0 };
    let size = value.abs();
    if size.is_nan() {
        return 0x7E00;
    }
    if size >= 65_520.0 {
        return sign | 0x7C00;
    }
    let power = choscormobile_math::split(size).1 - 1;
    let power = if size == 0.0 { -14 } else { power.max(-14) };
    let units = size * choscormobile_math::two_to(10 - power);
    let whole = numbers::to_u32(choscormobile_math::round_even(units));
    let base = u32::try_from(power + 14).unwrap_or(0) << 10;
    sign | u16::try_from(base + whole).unwrap_or(0x7C00)
}

impl Engine {
    fn wrong_text(&mut self) -> crate::run::Thrown {
        self.mistake(crate::run::Mistake::Syntax, "Invalid encoded text")
    }

    fn only_text(&mut self, call: &Call) -> Done<Vec<char>> {
        let Value::Text(text) = self.argument(call, 0) else {
            return Err(self.wrong("expected a string"));
        };
        Ok(self.plain_text(text).chars().collect())
    }

    fn only_bytes(&mut self, call: &Call) -> Done<()> {
        match self.view_in(call.this)?.number {
            Number::U8 => Ok(()),
            _ => Err(self.wrong("This is not a Uint8Array")),
        }
    }

    fn exact_option(&mut self, options: Value, name: &str) -> Done<Option<String>> {
        if options == Value::Undefined {
            return Ok(None);
        }
        self.object_argument(options)?;
        let name = self.heap.atoms.intern(name);
        match self.get(options, name)? {
            Value::Undefined => Ok(None),
            Value::Text(text) => Ok(Some(self.plain_text(text))),
            _ => Err(self.wrong("expected a string option")),
        }
    }

    fn is_url_alphabet(&mut self, options: Value) -> Done<bool> {
        match self.exact_option(options, "alphabet")?.as_deref() {
            None | Some("base64") => Ok(false),
            Some("base64url") => Ok(true),
            _ => Err(self.wrong("expected alphabet to be either base64 or base64url")),
        }
    }

    fn base64_input(&mut self, call: &Call) -> Done<(Vec<char>, bool, Ending)> {
        let text = self.only_text(call)?;
        let options = self.argument(call, 1);
        let is_url = self.is_url_alphabet(options)?;
        let ending = match self.exact_option(options, "lastChunkHandling")?.as_deref() {
            None | Some("loose") => Ending::Loose,
            Some("strict") => Ending::Strict,
            Some("stop-before-partial") => Ending::Partial,
            _ => return Err(self.wrong("unknown lastChunkHandling")),
        };
        Ok((text, is_url, ending))
    }

    fn take_decoded(&mut self, object: ObjectRef, decoded: &Decoded) -> Done<Value> {
        let view = self.view_in(Value::Object(object))?;
        let end = view.start + decoded.bytes.len();
        if let Some(bytes) = self.bytes_mut(view.buffer)
            && let Some(place) = bytes.get_mut(view.start..end)
        {
            place.copy_from_slice(&decoded.bytes);
        }
        if !decoded.is_right {
            return Err(self.wrong_text());
        }
        let prototype = self.known(Known::Object);
        let result = self.heap.plain(Some(prototype), Kind::Plain);
        for (name, count) in [("read", decoded.read), ("written", decoded.bytes.len())] {
            let name = self.heap.atoms.intern(name);
            let count = Value::Number(numbers::from_usize(count));
            self.heap.add_slot(result, name, count, Flags::ALL);
        }
        Ok(Value::Object(result))
    }

    pub fn buffer(&mut self, bytes: Vec<u8>) -> ObjectRef {
        let prototype = self.known(Known::Buffer);
        self.heap.count(bytes.len());
        self.heap.plain(Some(prototype), Kind::Buffer(bytes))
    }

    pub fn byte_array(&mut self, bytes: Vec<u8>) -> Value {
        self.array_of(bytes, Number::U8, Known::U8)
    }

    pub fn clamped_array(&mut self, bytes: Vec<u8>) -> Value {
        self.array_of(bytes, Number::Clamped, Known::Clamped)
    }

    fn array_of(&mut self, bytes: Vec<u8>, number: Number, known: Known) -> Value {
        let length = Some(bytes.len());
        let buffer = self.buffer(bytes);
        let view = View {
            buffer,
            number,
            start: 0,
            length,
        };
        let prototype = self.known(known);
        let view = self.heap.plain(Some(prototype), Kind::View(Box::new(view)));
        Value::Object(view)
    }

    pub fn view_bytes(&mut self, value: Value) -> Done<Vec<u8>> {
        let Value::Object(object) = value else {
            return Err(self.wrong("This is not a buffer"));
        };
        let view = match &self.heap.object(object).kind {
            Kind::Buffer(bytes) => return Ok(bytes.clone()),
            Kind::View(view) | Kind::Data(view) => **view,
            _ => return Err(self.wrong("This is not a buffer")),
        };
        let Some(count) = self.view_count(&view) else {
            return Err(self.wrong("The buffer is gone"));
        };
        let size = count * size_of(view.number);
        let bytes = self.bytes(view.buffer);
        Ok(bytes[view.start..view.start + size].to_vec())
    }

    pub fn write_bytes(&mut self, value: Value, bytes: &[u8]) -> Done<()> {
        let Value::Object(object) = value else {
            return Err(self.wrong("This is not a view"));
        };
        let view = match &self.heap.object(object).kind {
            Kind::View(view) | Kind::Data(view) => **view,
            _ => return Err(self.wrong("This is not a view")),
        };
        let end = view.start + bytes.len();
        let place = self.bytes_mut(view.buffer);
        match place.and_then(|all| all.get_mut(view.start..end)) {
            Some(place) => {
                place.copy_from_slice(bytes);
                Ok(())
            }
            None => Err(self.out_of_range("The bytes don't fit")),
        }
    }

    fn room_for(&mut self, length: usize) -> Done<()> {
        if !self.heap.has_room(length) {
            self.sweep();
            if !self.heap.has_room(length) {
                return Err(self.out_of_range("Array buffer allocation failed"));
            }
        }
        Ok(())
    }

    fn bytes(&self, buffer: ObjectRef) -> &[u8] {
        match &self.heap.object(buffer).kind {
            Kind::Buffer(bytes) => bytes,
            _ => &[],
        }
    }

    fn bytes_mut(&mut self, buffer: ObjectRef) -> Option<&mut Vec<u8>> {
        match &mut self.heap.object_mut(buffer).kind {
            Kind::Buffer(bytes) => Some(bytes),
            _ => None,
        }
    }

    fn bytes_in(&self, buffer: ObjectRef) -> usize {
        self.bytes(buffer).len()
    }

    fn may_grow(&self, buffer: ObjectRef) -> bool {
        !self.heap.object(buffer).elements.is_empty()
    }

    fn buffer_in(&mut self, value: Value) -> Done<ObjectRef> {
        if let Value::Object(object) = value
            && let Kind::Buffer(_) = self.heap.object(object).kind
        {
            return Ok(object);
        }
        Err(self.wrong("This is not an ArrayBuffer"))
    }

    fn still_there(&mut self, buffer: ObjectRef) -> Done<()> {
        if self.heap.object(buffer).is_fixed {
            return Err(self.wrong("The ArrayBuffer is detached"));
        }
        Ok(())
    }

    pub fn detach(&mut self, buffer: ObjectRef) -> Vec<u8> {
        let here = self.heap.object_mut(buffer);
        here.is_fixed = true;
        match &mut here.kind {
            Kind::Buffer(bytes) => core::mem::take(bytes),
            _ => Vec::new(),
        }
    }

    fn move_buffer(&mut self, call: &Call, stays_open: bool) -> Done<Value> {
        let buffer = self.buffer_in(call.this)?;
        let length = match self.argument(call, 0) {
            Value::Undefined => self.bytes_in(buffer),
            length => self.to_index(length)?,
        };
        self.still_there(buffer)?;
        self.room_for(length)?;
        let most = self.heap.object(buffer).elements.clone();
        let mut bytes = self.detach(buffer);
        bytes.resize(length, 0);
        let result = self.buffer(bytes);
        if stays_open {
            self.heap.object_mut(result).elements = most;
        }
        Ok(Value::Object(result))
    }

    fn view_in(&mut self, value: Value) -> Done<View> {
        if let Value::Object(object) = value
            && let Kind::View(view) = &self.heap.object(object).kind
        {
            return Ok(**view);
        }
        Err(self.wrong("This is not a typed array"))
    }

    fn data_in(&mut self, value: Value) -> Done<View> {
        if let Value::Object(object) = value
            && let Kind::Data(view) = &self.heap.object(object).kind
        {
            return Ok(**view);
        }
        Err(self.wrong("This is not a DataView"))
    }

    fn view_count(&self, view: &View) -> Option<usize> {
        if self.heap.object(view.buffer).is_fixed {
            return None;
        }
        let size = size_of(view.number);
        let left = self.bytes_in(view.buffer).checked_sub(view.start)?;
        match view.length {
            None => Some(left / size),
            Some(length) => (length * size <= left).then_some(length),
        }
    }

    pub(crate) fn view_length(&self, object: ObjectRef) -> Option<usize> {
        match &self.heap.object(object).kind {
            Kind::View(view) => self.view_count(view),
            _ => None,
        }
    }

    pub fn view_subject(&mut self, call: &Call) -> Done<Subject> {
        let view = self.view_in(call.this)?;
        let object = self.object_argument(call.this)?;
        match self.view_count(&view) {
            Some(length) => Ok((object, numbers::from_usize(length))),
            None => Err(self.wrong("The buffer of this typed array is gone")),
        }
    }

    pub(crate) fn view_value(&mut self, object: ObjectRef, place: Option<usize>) -> Option<Value> {
        let Kind::View(view) = &self.heap.object(object).kind else {
            return None;
        };
        let view = **view;
        let place = place?;
        if place >= self.view_count(&view)? {
            return None;
        }
        let size = size_of(view.number);
        let start = view.start + place * size;
        let mut bytes = [0; 8];
        bytes[..size].copy_from_slice(self.bytes(view.buffer).get(start..start + size)?);
        Some(self.element_from(view.number, bytes))
    }

    fn element_from(&mut self, number: Number, bytes: [u8; 8]) -> Value {
        let [one, two, three, four, ..] = bytes;
        let half = u16::from_le_bytes([one, two]);
        let word = u32::from_le_bytes([one, two, three, four]);
        Value::Number(match number {
            Number::I8 => i8::from_le_bytes([one]).into(),
            Number::U8 | Number::Clamped => one.into(),
            Number::I16 => half.cast_signed().into(),
            Number::U16 => half.into(),
            Number::I32 => word.cast_signed().into(),
            Number::U32 => word.into(),
            Number::F16 => from_half(half),
            Number::F32 => f32::from_bits(word).into(),
            Number::F64 => f64::from_le_bytes(bytes),
            Number::I64 => return self.heap.big(Big::from_i64(i64::from_le_bytes(bytes))),
            Number::U64 => return self.heap.big(Big::from_u64(u64::from_le_bytes(bytes))),
        })
    }

    fn element_of(&mut self, number: Number, value: Value) -> Done<[u8; 8]> {
        if is_big(number) {
            return Ok(self.to_big(value)?.wrapped().to_le_bytes());
        }
        let value = self.to_number(value)?;
        let whole = match number {
            Number::F64 => return Ok(value.to_le_bytes()),
            Number::F32 => super::mathematics::narrow(value).to_bits(),
            Number::F16 => to_half(value).into(),
            Number::Clamped => {
                numbers::to_u32(choscormobile_math::round_even(value.clamp(0.0, 255.0)))
            }
            _ => numbers::to_u32(value),
        };
        Ok(u64::from(whole).to_le_bytes())
    }

    fn put_element(&mut self, view: &View, place: usize, value: [u8; 8]) {
        let size = size_of(view.number);
        let start = view.start + place * size;
        if let Some(bytes) = self.bytes_mut(view.buffer)
            && let Some(slot) = bytes.get_mut(start..start + size)
        {
            slot.copy_from_slice(&value[..size]);
        }
    }

    pub(crate) fn set_view(
        &mut self,
        object: ObjectRef,
        place: Option<usize>,
        value: Value,
    ) -> Done<()> {
        let view = self.view_in(Value::Object(object))?;
        let value = self.element_of(view.number, value)?;
        if let Some(place) = place
            && self.view_count(&view).is_some_and(|count| place < count)
        {
            self.put_element(&view, place, value);
        }
        Ok(())
    }

    pub(crate) fn define_in_view(
        &mut self,
        object: ObjectRef,
        place: Option<usize>,
        found: &Found,
    ) -> Done<bool> {
        let is_there = place.is_some_and(|place| {
            self.view_length(object)
                .is_some_and(|length| place < length)
        });
        if !is_there
            || found.is_open == Some(false)
            || found.is_listed == Some(false)
            || found.is_writable == Some(false)
            || found.is_accessor()
        {
            return Ok(false);
        }
        if let Some(value) = found.value {
            self.set_view(object, place, value)?;
        }
        Ok(true)
    }

    fn list_or_iterable(&mut self, values: Value) -> Done<Vec<Value>> {
        let method = self.method_of(values, names::ITERATOR)?;
        let Some(method) = method else {
            let object = self.to_object(values)?;
            let length = self.length_of(object)?;
            return self.all_items((object, length));
        };
        let mut all = Vec::new();
        let (iterator, next) = self.iterator_by(values, method)?;
        while let Some(value) = self.step_of(iterator, next)? {
            self.keep(&[value]);
            all.push(value);
            self.room_to_hold(&all)?;
            self.count_step()?;
        }
        Ok(all)
    }

    fn known_of(number: Number) -> Known {
        let found = NUMBERS.iter().find(|(known, ..)| *known == number);
        found.map_or(Known::U8, |(_, known, _)| *known)
    }

    fn new_view(&mut self, call: &Call, number: Number) -> Done<Value> {
        let class = self.only_new(call)?;
        let size = size_of(number);
        let first = self.argument(call, 0);
        let prototype = self.prototype_of(class, Self::known_of(number))?;
        let mut view = View {
            buffer: self.global,
            number,
            start: 0,
            length: None,
        };
        let mut values = Vec::new();
        match first {
            Value::Object(object) => match &self.heap.object(object).kind {
                Kind::Buffer(_) => {
                    view.buffer = object;
                    self.place_view(call, &mut view)?;
                }
                Kind::View(other) => {
                    let other = other.number;
                    let Some(length) = self.view_length(object) else {
                        return Err(self.wrong("The buffer of this typed array is gone"));
                    };
                    if is_big(other) != is_big(number) {
                        return Err(self.wrong("Cannot mix BigInt and other types"));
                    }
                    values = self.all_items((object, numbers::from_usize(length)))?;
                    view.length = Some(length);
                }
                _ => {
                    values = self.list_or_iterable(first)?;
                    view.length = Some(values.len());
                }
            },
            _ => view.length = Some(self.to_index(first)?),
        }
        if view.buffer == self.global {
            let length = view.length.unwrap_or(0).saturating_mul(size);
            self.room_for(length)?;
            view.buffer = self.buffer(vec![0; length]);
        }
        let object = self.heap.plain(Some(prototype), Kind::View(Box::new(view)));
        for (place, value) in values.into_iter().enumerate() {
            self.set_view(object, Some(place), value)?;
        }
        Ok(Value::Object(object))
    }

    fn place_view(&mut self, call: &Call, view: &mut View) -> Done<()> {
        let size = size_of(view.number);
        let start = self.argument(call, 1);
        view.start = self.to_index(start)?;
        if !view.start.is_multiple_of(size) {
            return Err(self.out_of_range("start offset should be a multiple of the element size"));
        }
        let length = match self.argument(call, 2) {
            Value::Undefined => None,
            length => Some(self.to_index(length)?),
        };
        self.still_there(view.buffer)?;
        let bytes = self.bytes_in(view.buffer);
        if let Some(length) = length {
            let end = length.saturating_mul(size).saturating_add(view.start);
            if end > bytes {
                return Err(self.out_of_range("Invalid typed array length"));
            }
            view.length = Some(length);
            return Ok(());
        }
        if view.start > bytes {
            return Err(self.out_of_range("Start offset is outside the bounds of the buffer"));
        }
        if !self.may_grow(view.buffer) {
            if !bytes.is_multiple_of(size) {
                return Err(self.out_of_range(
                    "byte length of the array should be a multiple of the element size",
                ));
            }
            view.length = Some((bytes - view.start) / size);
        }
        Ok(())
    }

    fn view_class(&mut self, object: ObjectRef, number: Number) -> Done<Value> {
        let prototype = self.known(Self::known_of(number));
        let class = self.own_data(prototype, names::CONSTRUCTOR);
        self.species(object, class.unwrap_or_default())
    }

    fn same_content(&mut self, result: Value, number: Number) -> Done<Value> {
        let other = self.view_in(result)?;
        if is_big(other.number) != is_big(number) {
            return Err(self.wrong("Cannot mix BigInt and other types"));
        }
        Ok(result)
    }

    fn make_view(&mut self, class: Value, values: &[Value], least: usize) -> Done<ObjectRef> {
        let result = self.make(class, values)?;
        let view = self.view_in(result)?;
        match self.view_count(&view) {
            Some(count) if count >= least => self.object_argument(result),
            Some(_) => Err(self.wrong("The new typed array is too short")),
            None => Err(self.wrong("The buffer of this typed array is gone")),
        }
    }

    fn view_like(&mut self, object: ObjectRef, length: usize) -> Done<ObjectRef> {
        let view = self.view_in(Value::Object(object))?;
        let class = self.view_class(object, view.number)?;
        let count = Value::Number(numbers::from_usize(length));
        let result = self.make_view(class, &[count], length)?;
        self.same_content(Value::Object(result), view.number)?;
        Ok(result)
    }

    fn view_from(&mut self, like: ObjectRef, values: Vec<Value>) -> Done<Value> {
        let view = self.view_in(Value::Object(like))?;
        self.room_for(values.len() * size_of(view.number))?;
        let buffer = self.buffer(vec![0; values.len() * size_of(view.number)]);
        let view = View {
            buffer,
            number: view.number,
            start: 0,
            length: Some(values.len()),
        };
        let prototype = self.known(Self::known_of(view.number));
        let result = self.heap.plain(Some(prototype), Kind::View(Box::new(view)));
        for (place, value) in values.into_iter().enumerate() {
            self.set_view(result, Some(place), value)?;
        }
        Ok(Value::Object(result))
    }

    fn sorted_elements(&mut self, subject: Subject, compare: Value) -> Done<Vec<Value>> {
        let values = self.all_items(subject)?;
        if compare != Value::Undefined {
            return self.sorted(values, compare);
        }
        self.merge_sorted(values, &mut |engine, one, two| {
            Ok(match (one, two) {
                (Value::Number(one), Value::Number(two)) => match (one.is_nan(), two.is_nan()) {
                    (true, true) => Ordering::Equal,
                    (true, false) => Ordering::Greater,
                    (false, true) => Ordering::Less,
                    _ => one.total_cmp(&two),
                },
                (Value::Big(one), Value::Big(two)) => {
                    engine.heap.in_big(one).order(&engine.heap.in_big(two))
                }
                _ => Ordering::Equal,
            })
        })
    }

    fn data_place(&mut self, view: &View, place: usize, size: usize) -> Done<usize> {
        let Some(length) = self.view_count(view) else {
            return Err(self.wrong("The buffer of this DataView is gone"));
        };
        if place.saturating_add(size) > length {
            return Err(self.out_of_range("Offset is outside the bounds of the DataView"));
        }
        Ok(view.start + place)
    }

    fn read_data(&mut self, call: &Call, number: Number) -> Done<Value> {
        let view = self.data_in(call.this)?;
        let place = self.argument(call, 0);
        let place = self.to_index(place)?;
        let is_little = self.argument(call, 1);
        let is_little = self.is_true(is_little);
        let size = size_of(number);
        let start = self.data_place(&view, place, size)?;
        let mut bytes = [0; 8];
        bytes[..size].copy_from_slice(&self.bytes(view.buffer)[start..start + size]);
        if !is_little {
            bytes[..size].reverse();
        }
        Ok(self.element_from(number, bytes))
    }

    fn write_data(&mut self, call: &Call, number: Number) -> Done<Value> {
        let view = self.data_in(call.this)?;
        let place = self.argument(call, 0);
        let place = self.to_index(place)?;
        let value = self.argument(call, 1);
        let mut value = self.element_of(number, value)?;
        let is_little = self.argument(call, 2);
        let is_little = self.is_true(is_little);
        let size = size_of(number);
        let start = self.data_place(&view, place, size)?;
        if !is_little {
            value[..size].reverse();
        }
        if let Some(bytes) = self.bytes_mut(view.buffer) {
            bytes[start..start + size].copy_from_slice(&value[..size]);
        }
        Ok(Value::Undefined)
    }
}
