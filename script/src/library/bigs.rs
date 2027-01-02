use super::{class, method};
use crate::big::Big;
use crate::heap::Value;
use crate::numbers;
use crate::object::Kind;
use crate::run::{Call, Done, Engine, Hint, Known, Native};
use alloc::rc::Rc;

static BIGINT: Native = class("BigInt", 1, |engine, call| {
    if call.new_target.is_some() {
        return Err(engine.wrong("BigInt is not a constructor"));
    }
    let value = engine.argument(call, 0);
    let value = engine.to_primitive(value, Hint::Number)?;
    if let Value::Number(number) = value {
        return if let Some(big) = Big::from_f64(number) {
            Ok(engine.heap.big(big))
        } else {
            let number = numbers::text_of(number);
            let text = alloc::format!(
                "The number {number} cannot be converted to a BigInt because it is not an integer"
            );
            Err(engine.out_of_range(&text))
        };
    }
    let big = engine.to_big(value)?;
    Ok(engine.heap.big((*big).clone()))
});

static STATICS: &[Native] = &[
    method("asIntN", 2, |engine, call| engine.cut_big(call, true)),
    method("asUintN", 2, |engine, call| engine.cut_big(call, false)),
];

static METHODS: &[Native] = &[
    method("toLocaleString", 0, |engine, call| {
        let big = engine.this_big(call.this)?;
        let own = engine.heap.str(&big.in_radix(10));
        let (tags, options) = (engine.argument(call, 0), engine.argument(call, 1));
        engine.say_number(own, tags, options)
    }),
    method("toString", 0, |engine, call| {
        let big = engine.this_big(call.this)?;
        let radix = match engine.argument(call, 0) {
            Value::Undefined => 10.0,
            radix => engine.to_whole(radix)?,
        };
        if !(2.0..=36.0).contains(&radix) {
            return Err(engine.out_of_range("toString() radix must be between 2 and 36"));
        }
        let text = big.in_radix(numbers::to_u32(radix));
        Ok(engine.heap.str(&text))
    }),
    method("valueOf", 0, |engine, call| {
        let big = engine.this_big(call.this)?;
        Ok(engine.heap.big((*big).clone()))
    }),
];

pub fn prepare(engine: &mut Engine) {
    engine.add_global_class(&BIGINT, Known::Big, STATICS, METHODS);
    engine.add_tag(engine.known(Known::Big), "BigInt");
}

impl Engine {
    pub fn to_big(&mut self, value: Value) -> Done<Rc<Big>> {
        let value = self.to_primitive(value, Hint::Number)?;
        match value {
            Value::Big(big) => Ok(self.heap.in_big(big)),
            Value::Bool(value) => Ok(Rc::new(Big::from_i64(value.into()))),
            Value::Text(text) => {
                let letters = self.heap.letters(text);
                if let Some(big) = Big::parse(&letters) {
                    Ok(Rc::new(big))
                } else {
                    let text = alloc::format!("Cannot convert {} to a BigInt", letters.text());
                    Err(self.mistake(crate::run::Mistake::Syntax, &text))
                }
            }
            _ => {
                let what = self.describe(value);
                let text = alloc::format!("Cannot convert {what} to a BigInt");
                Err(self.wrong(&text))
            }
        }
    }

    fn this_big(&mut self, value: Value) -> Done<Rc<Big>> {
        match value {
            Value::Big(big) => return Ok(self.heap.in_big(big)),
            Value::Object(object) => {
                if let Kind::Big(big) = self.heap.object(object).kind {
                    return Ok(self.heap.in_big(big));
                }
            }
            _ => {}
        }
        Err(self.wrong("This is not a BigInt"))
    }

    fn cut_big(&mut self, call: &Call, is_signed: bool) -> Done<Value> {
        let bits = self.argument(call, 0);
        let bits = self.to_index(bits)?;
        let value = self.argument(call, 1);
        let big = self.to_big(value)?;
        if !is_signed && big.is_negative() && bits > 1 << 30 {
            return Err(self.out_of_range("Maximum BigInt size exceeded"));
        }
        Ok(self.heap.big(big.in_bits(bits, is_signed)))
    }
}
