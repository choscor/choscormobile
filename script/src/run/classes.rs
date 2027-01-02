use super::steps::Here;
use super::{Done, Engine, Known, Mistake};
use crate::atoms::Atom;
use crate::heap::{ObjectRef, Value};
use crate::names;
use crate::object::Kind;
use crate::shape::Flags;

const GETTER: u8 = 1;
const SETTER: u8 = 2;
const IS_LISTED: u8 = 4;

impl Engine {
    pub(crate) fn set_home(&mut self, function: ObjectRef, home: Option<ObjectRef>) {
        if let Kind::Function(closure) = &mut self.heap.object_mut(function).kind {
            closure.home = home;
        }
    }

    pub(crate) fn class(&mut self, here: &Here, place: u32) -> Done<()> {
        let parent = self.below(1);
        let (class_parent, home_parent) = match parent {
            Value::Hole => (self.known(Known::Function), Some(self.known(Known::Object))),
            Value::Null => (self.known(Known::Function), None),
            _ => {
                if !self.is_constructor(parent) {
                    let text = "Class extends value is not a constructor or null";
                    return Err(self.mistake(Mistake::Type, text));
                }
                let prototype = match self.get(parent, names::PROTOTYPE)? {
                    Value::Object(prototype) => Some(prototype),
                    Value::Null => None,
                    _ => {
                        let text = "Class extends value does not have valid prototype property";
                        return Err(self.mistake(Mistake::Type, text));
                    }
                };
                let Value::Object(parent) = parent else {
                    return Ok(());
                };
                (parent, prototype)
            }
        };
        let home = self.heap.plain(home_parent, Kind::Plain);
        let Value::Object(class) = self.closure(here, place) else {
            return Ok(());
        };
        self.wake(class);
        self.set_home(class, Some(home));
        self.set_prototype(class, Some(class_parent))?;
        let (class_value, home_value) = (Value::Object(class), Value::Object(home));
        self.heap
            .add_slot(class, names::PROTOTYPE, home_value, Flags::NONE);
        self.heap
            .add_slot(home, names::CONSTRUCTOR, class_value, Flags::HIDDEN);
        self.heap.object_mut(home).is_prototype = true;
        self.replace(2, class_value);
        self.push(home_value);
        Ok(())
    }

    pub(crate) fn name_by(&mut self, flags: u8) -> Done<()> {
        let (key, function) = (self.below(1), self.top());
        let Value::Object(function) = function else {
            return Ok(());
        };
        let name = self.to_key(key)?;
        let text = self.name_text(name);
        let text = if flags & (GETTER | SETTER) == 0 {
            text
        } else {
            let prefix = if flags & GETTER != 0 { "get " } else { "set " };
            let Value::Text(text) = text else {
                return Ok(());
            };
            let text = self.heap.letters(text);
            let text = crate::letters::Letters::of(prefix).joined(&text);
            self.heap.text(text)
        };
        let has_own = self.own_data(function, names::NAME);
        if let Some(Value::Text(old)) = has_own
            && self.heap.length(old) > 0
        {
            return Ok(());
        }
        let is_known = self.own(function, names::NAME)?;
        if is_known.is_none_or(|own| own.flags == Flags::OPEN) {
            self.define_value(function, names::NAME, text, Flags::OPEN)?;
        }
        Ok(())
    }

    pub(crate) fn define_method(&mut self, flags: u8) -> Done<()> {
        let (holder, key, function) = (self.below(2), self.below(1), self.top());
        let (Value::Object(holder), Value::Object(method)) = (holder, function) else {
            return Ok(());
        };
        self.set_home(method, Some(holder));
        let key = self.to_key(key)?;
        let listed = Flags::OPEN.with(Flags::LISTED, flags & IS_LISTED != 0);
        if flags & (GETTER | SETTER) == 0 {
            self.define_or_throw(holder, key, function, listed.and(Flags::WRITABLE))?;
        } else {
            let (get, set) = if flags & GETTER == 0 {
                (None, Some(function))
            } else {
                (Some(function), None)
            };
            self.define_accessor(holder, key, get, set, listed)?;
        }
        self.pop();
        self.pop();
        Ok(())
    }

    pub(crate) fn private_slot(&self, object: ObjectRef, key: Value) -> Option<(u32, Flags)> {
        let Value::Symbol(key) = key else {
            return None;
        };
        let object = self.heap.object(object);
        self.heap.shapes.find(object.shape, key)
    }

    fn no_private(&mut self, key: Value, is_read: bool) -> super::Thrown {
        let name = match key {
            Value::Symbol(key) => self.heap.atoms.letters(key).text(),
            _ => alloc::string::String::new(),
        };
        let way = if is_read { "read" } else { "write" };
        let text = alloc::format!(
            "Cannot {way} private member {name} from an object whose class did not declare it"
        );
        self.mistake(Mistake::Type, &text)
    }

    pub(crate) fn private(&mut self, holder: Value, key: Value) -> Done<Value> {
        let found = match holder {
            Value::Object(object) => self.private_slot(object, key).map(|found| (object, found)),
            _ => None,
        };
        let Some((object, (slot, flags))) = found else {
            return Err(self.no_private(key, true));
        };
        let value = self.heap.object(object).slots[slot as usize];
        if !flags.has(Flags::ACCESSOR) {
            return Ok(value);
        }
        match self.accessor_parts(value).0 {
            Value::Undefined => {
                let text = "A private accessor was defined without a getter";
                Err(self.mistake(Mistake::Type, text))
            }
            getter => self.call(getter, holder, &[]),
        }
    }

    pub(crate) fn accessor_parts(&self, value: Value) -> (Value, Value) {
        if let Value::Object(pair) = value
            && let Kind::Accessor { get, set } = self.heap.object(pair).kind
        {
            return (get, set);
        }
        (Value::Undefined, Value::Undefined)
    }

    pub(crate) fn set_private(&mut self, holder: Value, key: Value, value: Value) -> Done<()> {
        let found = match holder {
            Value::Object(object) => self.private_slot(object, key).map(|found| (object, found)),
            _ => None,
        };
        let Some((object, (slot, flags))) = found else {
            return Err(self.no_private(key, false));
        };
        if flags.has(Flags::ACCESSOR) {
            let pair = self.heap.object(object).slots[slot as usize];
            let setter = self.accessor_parts(pair).1;
            if setter == Value::Undefined {
                let text = "A private accessor was defined without a setter";
                return Err(self.mistake(Mistake::Type, text));
            }
            self.call(setter, holder, &[value])?;
            return Ok(());
        }
        if !flags.has(Flags::WRITABLE) {
            return Err(self.mistake(Mistake::Type, "Private method is not writable"));
        }
        self.heap.object_mut(object).slots[slot as usize] = value;
        Ok(())
    }

    pub(crate) fn define_private(
        &mut self,
        holder: Value,
        key: Value,
        value: Value,
        method: Option<u8>,
    ) -> Done<()> {
        let (Value::Object(object), Value::Symbol(name)) = (holder, key) else {
            return Ok(());
        };
        let found = self.private_slot(object, key);
        let is_accessor = method.is_some_and(|flags| flags & (GETTER | SETTER) != 0);
        if let Some((slot, flags)) = found {
            if is_accessor && flags.has(Flags::ACCESSOR) {
                let pair = self.heap.object(object).slots[slot as usize];
                let (mut get, mut set) = self.accessor_parts(pair);
                let part = if method == Some(GETTER) {
                    &mut get
                } else {
                    &mut set
                };
                if *part == Value::Undefined {
                    *part = value;
                    let pair = self.accessor(get, set);
                    self.heap.object_mut(object).slots[slot as usize] = pair;
                    return Ok(());
                }
            }
            let text = "Cannot initialize a private member twice on the same object";
            return Err(self.mistake(Mistake::Type, text));
        }
        if self.heap.object(object).is_closed {
            let text = "Cannot define a private member on an object that is not extensible";
            return Err(self.mistake(Mistake::Type, text));
        }
        let (value, flags) = match method {
            None => (value, Flags::WRITABLE),
            Some(0) => (value, Flags::NONE),
            Some(GETTER) => (self.accessor(value, Value::Undefined), Flags::ACCESSOR),
            Some(_) => (self.accessor(Value::Undefined, value), Flags::ACCESSOR),
        };
        self.wake_if_lazy(object);
        self.heap.add_slot(object, name, value, flags);
        Ok(())
    }

    pub(crate) fn parent_value(&mut self, this: Value, home: Value, key: Atom) -> Done<Value> {
        let Value::Object(home) = home else {
            return Ok(Value::Undefined);
        };
        if let Some(parent) = self.prototype(home)? {
            self.get_for(parent, key, this)
        } else {
            let text = "Cannot read properties of null through super";
            Err(self.mistake(Mistake::Type, text))
        }
    }

    pub(crate) fn set_parent(
        &mut self,
        this: Value,
        home: Value,
        key: Value,
        value: Value,
    ) -> Done<()> {
        let Value::Object(home) = home else {
            return Ok(());
        };
        let parent = self.prototype(home)?;
        let key = self.to_key(key)?;
        let is_set = match parent {
            Some(parent) => self.set_for(parent, key, value, this)?,
            None => false,
        };
        if !is_set {
            return Err(self.mistake(Mistake::Type, "Cannot assign through super"));
        }
        Ok(())
    }
}
