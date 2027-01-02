use super::{Done, Engine, Outcome, Stop, Thrown};
use crate::code::{Cache, Code, Op};
use crate::heap::Value;
use crate::numbers;
use alloc::rc::Rc;

pub(crate) struct Here {
    pub code: Rc<Code>,
    pub at: usize,
    pub base: usize,
    pub kept: usize,
}

impl Engine {
    pub(crate) fn here(&self, kept: usize) -> Here {
        let frame = &self.frames[self.frames.len() - 1];
        Here {
            code: frame.code.clone(),
            at: frame.at,
            base: frame.base,
            kept,
        }
    }

    pub(crate) fn save(&mut self, here: &Here) {
        if let Some(frame) = self.frames.last_mut() {
            frame.at = here.at;
        }
    }

    pub(crate) fn push(&mut self, value: Value) {
        self.stack.push(value);
    }

    pub(crate) fn pop(&mut self) -> Value {
        self.stack.pop().unwrap_or_default()
    }

    pub(crate) fn top(&self) -> Value {
        self.stack.last().copied().unwrap_or_default()
    }

    pub(crate) fn below(&self, count: usize) -> Value {
        self.stack[self.stack.len() - 1 - count]
    }

    pub(crate) fn replace(&mut self, count: usize, value: Value) {
        self.stack.truncate(self.stack.len() - count);
        self.stack.push(value);
    }

    pub(crate) fn run(&mut self, floor: usize) -> Done<Outcome> {
        if self.depth >= super::DEEPEST {
            while self.frames.len() > floor {
                self.drop_frame();
            }
            return Err(self.too_deep());
        }
        self.depth += 1;
        let kept = self.heap.kept.len();
        let mut here = self.here(kept);
        let result = loop {
            match self.go(&mut here, floor) {
                Ok(outcome) => break Ok(outcome),
                Err(thrown) => {
                    self.save(&here);
                    if let Err(thrown) = self.unwind(thrown, floor) {
                        break Err(thrown);
                    }
                    here = self.here(kept);
                }
            }
        };
        self.depth -= 1;
        self.heap.kept.truncate(kept);
        match &result {
            Ok(Outcome::Finished(value) | Outcome::Yielded(value) | Outcome::Waiting(value))
            | Err(Thrown::Value(value) | Thrown::Return(value)) => self.heap.kept.push(*value),
            Err(Thrown::Stop(_)) => {}
        }
        result
    }

    #[expect(clippy::too_many_lines)]
    fn go(&mut self, here: &mut Here, floor: usize) -> Done<Outcome> {
        loop {
            let op = here.code.ops[here.at];
            here.at += 1;
            match op {
                Op::Local(slot) => self.push(self.stack[here.base + slot as usize]),
                Op::SetLocal(slot) => {
                    let value = self.pop();
                    self.stack[here.base + slot as usize] = value;
                }
                Op::Captured(slot) => {
                    let cell = self.frames[self.frames.len() - 1].captures[slot as usize];
                    let value = self.heap.in_cell(cell);
                    if value == Value::Hole {
                        return Err(self.too_early(here));
                    }
                    self.push(value);
                }
                Op::Cell(slot) => {
                    let value = self.cell_value(here.base + slot as usize);
                    self.push(value);
                }
                Op::Get(site) => self.get_here(here, site)?,
                Op::GetKeep(site) => {
                    self.push(self.top());
                    self.get_here(here, site)?;
                }
                Op::GetItem => self.get_item(here)?,
                Op::Int(value) => self.push(Value::Number(value.into())),
                Op::Text(name) => {
                    let text = self.heap.atom_text(name);
                    self.push(text);
                }
                Op::Pop => {
                    self.stack.pop();
                }
                Op::Swap => {
                    let count = self.stack.len();
                    self.stack.swap(count - 1, count - 2);
                }
                Op::Jump(target) => here.at = target as usize,
                Op::JumpBack(target) => {
                    here.at = target as usize;
                    self.tick(here)?;
                }
                Op::JumpIf(target) => {
                    let value = self.pop();
                    if self.is_true(value) {
                        here.at = target as usize;
                    }
                }
                Op::JumpUnless(target) => {
                    let value = self.pop();
                    if !self.is_true(value) {
                        here.at = target as usize;
                    }
                }
                Op::Add
                | Op::Subtract
                | Op::Multiply
                | Op::Divide
                | Op::Less
                | Op::More
                | Op::LessOrEqual
                | Op::MoreOrEqual
                | Op::Same
                | Op::NotSame => self.quick(here, op)?,
                Op::StepLocal(slot, is_up) => {
                    let place = here.base + slot as usize;
                    if let Value::Number(number) = self.stack[place] {
                        let step = if is_up { 1.0 } else { -1.0 };
                        self.stack[place] = Value::Number(number + step);
                    } else {
                        self.save(here);
                        self.stack[place] = self.step_value(self.stack[place], is_up)?;
                    }
                }
                Op::Call(count) => {
                    self.save(here);
                    self.tick(here)?;
                    self.call_here(count as usize, here)?;
                }
                Op::Return => {
                    let value = self.pop();
                    if let Some(value) = self.leave(value, floor) {
                        return Ok(Outcome::Finished(value));
                    }
                    *here = self.here(here.kept);
                }
                Op::ReturnFromChild => {
                    self.save(here);
                    let value = self.child_result()?;
                    if let Some(value) = self.leave(value, floor) {
                        return Ok(Outcome::Finished(value));
                    }
                    *here = self.here(here.kept);
                }
                Op::Begin => {
                    self.save(here);
                    return Ok(Outcome::Yielded(Value::Undefined));
                }
                Op::Yield => {
                    self.save(here);
                    return Ok(Outcome::Yielded(self.pop()));
                }
                Op::Await => {
                    self.save(here);
                    return Ok(Outcome::Waiting(self.pop()));
                }
                Op::Delegate(slot) => {
                    self.save(here);
                    if let Some(outcome) = self.delegate(here, slot)? {
                        return Ok(outcome);
                    }
                }
                _ => {
                    self.save(here);
                    self.less_common(here, op)?;
                }
            }
        }
    }

    fn tick(&mut self, here: &Here) -> Done<()> {
        self.steps = self.steps.wrapping_sub(1);
        if self.steps == 0 {
            return Err(Thrown::Stop(Stop::TooSlow));
        }
        if self.heap.wants_sweep() {
            return self.safe_point(here.kept);
        }
        self.heap.kept.truncate(here.kept);
        Ok(())
    }

    fn cell_value(&self, place: usize) -> Value {
        match self.stack[place] {
            Value::Cell(cell) => self.heap.in_cell(cell),
            value => value,
        }
    }

    fn get_here(&mut self, here: &Here, site: u32) -> Done<()> {
        let site = &here.code.sites[site as usize];
        let count = self.stack.len();
        let holder = self.stack[count - 1];
        if let Value::Object(object) = holder {
            let object = self.heap.object(object);
            match site.cache.get() {
                Cache::Own { shape, slot, sweep }
                    if shape == object.shape && sweep == self.heap.shapes.sweeps =>
                {
                    self.stack[count - 1] = object.slots[slot as usize];
                    return Ok(());
                }
                Cache::Inherited {
                    shape,
                    holder,
                    slot,
                    epoch,
                } if shape == object.shape && epoch == self.heap.shapes.epoch => {
                    self.stack[count - 1] = self.heap.object(holder).slots[slot as usize];
                    return Ok(());
                }
                _ => {}
            }
        }
        self.save(here);
        let value = self.get_slowly(holder, site)?;
        self.stack[count - 1] = value;
        Ok(())
    }

    fn get_item(&mut self, here: &Here) -> Done<()> {
        let count = self.stack.len();
        let (holder, key) = (self.stack[count - 2], self.stack[count - 1]);
        if let (Value::Object(object), Value::Number(number)) = (holder, key)
            && let Some(index) = numbers::to_index(number)
            && let Some(value) = self.heap.object(object).elements.get(index as usize)
            && *value != Value::Hole
        {
            let value = *value;
            self.stack.pop();
            self.stack[count - 2] = value;
            return Ok(());
        }
        self.save(here);
        let value = self.item(holder, key)?;
        self.stack.truncate(count - 2);
        self.stack.push(value);
        Ok(())
    }

    fn quick(&mut self, here: &Here, op: Op) -> Done<()> {
        let count = self.stack.len();
        let (one, two) = (self.stack[count - 2], self.stack[count - 1]);
        let value = if let (Value::Number(one), Value::Number(two)) = (one, two) {
            match op {
                Op::Add => Value::Number(one + two),
                Op::Subtract => Value::Number(one - two),
                Op::Multiply => Value::Number(one * two),
                Op::Divide => Value::Number(one / two),
                Op::Less => Value::Bool(one < two),
                Op::More => Value::Bool(one > two),
                Op::LessOrEqual => Value::Bool(one <= two),
                Op::MoreOrEqual => Value::Bool(one >= two),
                Op::Same => Value::Bool(are_equal(one, two)),
                _ => Value::Bool(!are_equal(one, two)),
            }
        } else {
            self.save(here);
            match op {
                Op::Same => Value::Bool(self.are_same(one, two)),
                Op::NotSame => Value::Bool(!self.are_same(one, two)),
                Op::Add => self.add(one, two)?,
                Op::Less => Value::Bool(self.compare(one, two, true)? == Some(true)),
                Op::More => Value::Bool(self.compare(two, one, false)? == Some(true)),
                Op::LessOrEqual => Value::Bool(self.compare(two, one, false)? == Some(false)),
                Op::MoreOrEqual => Value::Bool(self.compare(one, two, true)? == Some(false)),
                _ => self.calculate(op, one, two)?,
            }
        };
        self.stack.truncate(count - 1);
        self.stack[count - 2] = value;
        Ok(())
    }

    pub(crate) fn unwind(&mut self, thrown: Thrown, floor: usize) -> Done<()> {
        let (value, is_return) = match thrown {
            Thrown::Value(value) => (value, false),
            Thrown::Return(value) => (value, true),
            Thrown::Stop(_) => {
                while self.frames.len() > floor {
                    self.drop_frame();
                }
                return Err(thrown);
            }
        };
        while self.frames.len() > floor {
            let count = self.frames.len();
            let frame = &mut self.frames[count - 1];
            let at = frame.at.saturating_sub(1);
            let handler = frame.code.handlers.iter().find(|handler| {
                (handler.start as usize..handler.end as usize).contains(&at)
                    && (handler.is_final || !is_return)
            });
            if let Some(handler) = handler {
                let height = frame.base + (frame.code.locals + handler.height) as usize;
                frame.at = handler.target as usize;
                self.stack.truncate(height);
                self.stack.push(value);
                self.stack.push(Value::Bool(is_return));
                return Ok(());
            }
            self.drop_frame();
            if is_return {
                break;
            }
        }
        Err(thrown)
    }

    pub(crate) fn drop_frame(&mut self) {
        if let Some(frame) = self.frames.pop() {
            self.stack.truncate(frame.base - frame.below);
        }
    }

    fn leave(&mut self, value: Value, floor: usize) -> Option<Value> {
        let frame = self.frames.pop()?;
        self.stack.truncate(frame.base - frame.below);
        let value = match value {
            Value::Object(_) => value,
            _ if frame.new_target.is_some() && !frame.code.traits.is_generator => {
                match frame.this {
                    Value::Hole => value,
                    this => this,
                }
            }
            _ => value,
        };
        if self.frames.len() == floor {
            return Some(value);
        }
        self.stack.push(value);
        None
    }
}

#[expect(clippy::float_cmp)]
pub(super) const fn are_equal(one: f64, two: f64) -> bool {
    one == two
}
