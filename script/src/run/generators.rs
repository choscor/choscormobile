use super::steps::Here;
use super::{Done, Engine, Known, Mistake, Outcome, Thrown};
use crate::code::Op;
use crate::heap::{ObjectRef, Value};
use crate::names;
use crate::object::{Generator, Kind, Reaction, Step, Way};
use alloc::boxed::Box;
use alloc::vec::Vec;

impl Engine {
    fn generator(&mut self, object: ObjectRef) -> Option<&mut Generator> {
        match &mut self.heap.object_mut(object).kind {
            Kind::Generator(generator) => Some(generator),
            _ => None,
        }
    }

    fn suspend(&mut self, object: ObjectRef, step: Step) {
        let Some(frame) = self.frames.pop() else {
            return;
        };
        let stack = self.stack.split_off(frame.base);
        self.stack.truncate(frame.base - frame.below);
        self.heap.count(stack.len() * size_of::<Value>());
        if let Some(generator) = self.generator(object) {
            generator.frame = Some(Box::new(frame));
            generator.stack = stack;
            generator.step = step;
        }
    }

    pub(crate) fn start_generator(&mut self, function: ObjectRef) -> Done<Value> {
        let floor = self.frames.len() - 1;
        let traits = &self.frames[floor].code.traits;
        let (is_generator, is_async) = (traits.is_generator, traits.is_async);
        let fresh = |promise| {
            Kind::Generator(Box::new(Generator {
                step: Step::Running,
                frame: None,
                stack: Vec::new(),
                is_async,
                promise,
                queue: Vec::new(),
            }))
        };
        if is_generator {
            self.run(floor)?;
            let known = if is_async {
                Known::AsyncGenerator
            } else {
                Known::Generator
            };
            let prototype = self.prototype_of(function, known)?;
            let object = self.heap.plain(Some(prototype), fresh(None));
            self.suspend(object, Step::Fresh);
            return Ok(Value::Object(object));
        }
        let promise = self.new_promise();
        let object = self.heap.plain(None, fresh(Some(promise)));
        if self.frames[floor].code.kind == crate::code::Kind::Module {
            self.run(floor)?;
            self.suspend(object, Step::Fresh);
            return Ok(Value::Object(object));
        }
        let result = self.run(floor);
        self.after_async(object, result)?;
        Ok(Value::Object(promise))
    }

    fn resume(&mut self, object: ObjectRef, way: Way, value: Value) -> Done<Outcome> {
        let Some(generator) = self.generator(object) else {
            return Ok(Outcome::Finished(Value::Undefined));
        };
        let is_fresh = generator.step == Step::Fresh;
        let Some(mut frame) = generator.frame.take() else {
            return Ok(Outcome::Finished(Value::Undefined));
        };
        let stack = core::mem::take(&mut generator.stack);
        generator.step = Step::Running;
        let floor = self.frames.len();
        frame.base = self.stack.len();
        frame.below = 0;
        let is_delegate = matches!(frame.code.ops.get(frame.at), Some(Op::Delegate(_)));
        self.stack.extend(stack);
        self.frames.push(*frame);
        self.stack.push(Value::Object(object));
        self.stack.pop();
        if is_delegate {
            self.way = way;
            self.stack.push(value);
        } else if way == Way::Next {
            if !is_fresh {
                self.stack.push(value);
            }
        } else {
            let thrown = if way == Way::Throw {
                Thrown::Value(value)
            } else {
                Thrown::Return(value)
            };
            if let Err(thrown) = self.unwind(thrown, floor) {
                return match thrown {
                    Thrown::Return(value) => Ok(Outcome::Finished(value)),
                    _ => Err(thrown),
                };
            }
        }
        match self.run(floor) {
            Err(Thrown::Return(value)) => Ok(Outcome::Finished(value)),
            result => result,
        }
    }

    pub fn generator_step(&mut self, object: ObjectRef, way: Way, value: Value) -> Done<Value> {
        let Some(generator) = self.generator(object) else {
            return Err(self.mistake(Mistake::Type, "This is not a generator"));
        };
        match generator.step {
            Step::Running => {
                return Err(self.mistake(Mistake::Type, "Generator is already running"));
            }
            Step::Finished | Step::Fresh
                if generator.step == Step::Finished || way != Way::Next =>
            {
                generator.step = Step::Finished;
                generator.frame = None;
                generator.stack = Vec::new();
                return match way {
                    Way::Next => Ok(self.result(Value::Undefined, true)),
                    Way::Throw => Err(Thrown::Value(value)),
                    Way::Return => Ok(self.result(value, true)),
                };
            }
            _ => {}
        }
        match self.resume(object, way, value) {
            Ok(Outcome::Yielded(value)) => {
                self.suspend(object, Step::Paused);
                Ok(self.result(value, false))
            }
            Ok(Outcome::Finished(value) | Outcome::Waiting(value)) => {
                self.finish_generator(object);
                Ok(self.result(value, true))
            }
            Err(thrown) => {
                self.finish_generator(object);
                Err(thrown)
            }
        }
    }

    pub(crate) fn run_async(&mut self, object: ObjectRef) -> Done<ObjectRef> {
        let promise = self
            .generator(object)
            .and_then(|generator| generator.promise);
        self.drive(object, Way::Next, Value::Undefined)?;
        Ok(promise.unwrap_or(object))
    }

    fn finish_generator(&mut self, object: ObjectRef) {
        if let Some(generator) = self.generator(object) {
            generator.step = Step::Finished;
        }
    }

    pub(crate) fn wait_for(
        &mut self,
        object: ObjectRef,
        value: Value,
        reaction: Reaction,
    ) -> Done<()> {
        match self.promise_for(value) {
            Ok(promise) => {
                self.react(promise, reaction);
                Ok(())
            }
            Err(Thrown::Value(error)) => self.drive(object, Way::Throw, error),
            Err(thrown) => Err(thrown),
        }
    }

    pub(crate) fn drive(&mut self, object: ObjectRef, way: Way, value: Value) -> Done<()> {
        let result = self.resume(object, way, value);
        self.after_async(object, result)
    }

    #[expect(clippy::needless_pass_by_value)]
    fn after_async(&mut self, object: ObjectRef, result: Done<Outcome>) -> Done<()> {
        if let Err(thrown @ Thrown::Stop(_)) = result {
            return Err(thrown);
        }
        if let Ok(Outcome::Waiting(value)) = result {
            self.suspend(object, Step::Paused);
            if let Some(generator) = self.generator(object) {
                generator.step = Step::Running;
            }
            return self.wait_for(object, value, Reaction::Resume(object));
        }
        let Some(generator) = self.generator(object) else {
            return Ok(());
        };
        if let Some(promise) = generator.promise {
            generator.step = Step::Finished;
            return match result {
                Ok(
                    Outcome::Finished(value) | Outcome::Yielded(value) | Outcome::Waiting(value),
                ) => self.resolve(promise, value),
                Err(Thrown::Value(value) | Thrown::Return(value)) => {
                    self.reject(promise, value);
                    Ok(())
                }
                Err(thrown) => Err(thrown),
            };
        }
        match result {
            Ok(Outcome::Yielded(value)) => {
                self.suspend(object, Step::Paused);
                self.answer_first(object, Ok((value, false)))?;
            }
            Ok(Outcome::Finished(value) | Outcome::Waiting(value)) => {
                self.finish_generator(object);
                self.answer_first(object, Ok((value, true)))?;
            }
            Err(Thrown::Value(value) | Thrown::Return(value)) => {
                self.finish_generator(object);
                self.answer_first(object, Err(value))?;
            }
            Err(thrown) => return Err(thrown),
        }
        self.pump(object)
    }

    fn answer_first(
        &mut self,
        object: ObjectRef,
        answer: Result<(Value, bool), Value>,
    ) -> Done<()> {
        let Some(generator) = self.generator(object) else {
            return Ok(());
        };
        if generator.queue.is_empty() {
            return Ok(());
        }
        let (_, _, promise) = generator.queue.remove(0);
        match answer {
            Ok((value, is_done)) => {
                let result = self.result(value, is_done);
                self.resolve(promise, result)
            }
            Err(value) => {
                self.reject(promise, value);
                Ok(())
            }
        }
    }

    pub fn ask_async(&mut self, object: Value, way: Way, value: Value) -> Done<Value> {
        let promise = self.new_promise();
        let generator = match object {
            Value::Object(object) => self
                .generator(object)
                .filter(|generator| generator.is_async && generator.promise.is_none())
                .map(|generator| {
                    generator.queue.push((way, value, promise));
                    object
                }),
            _ => None,
        };
        let Some(object) = generator else {
            if let Thrown::Value(error) =
                self.mistake(Mistake::Type, "This is not an async generator")
            {
                self.reject(promise, error);
            }
            return Ok(Value::Object(promise));
        };
        self.pump(object)?;
        Ok(Value::Object(promise))
    }

    fn pump(&mut self, object: ObjectRef) -> Done<()> {
        loop {
            let Some(generator) = self.generator(object) else {
                return Ok(());
            };
            let Some((way, value, _)) = generator.queue.first().copied() else {
                return Ok(());
            };
            let is_delegate = generator
                .frame
                .as_ref()
                .is_some_and(|frame| matches!(frame.code.ops.get(frame.at), Some(Op::Delegate(_))));
            match generator.step {
                Step::Running => return Ok(()),
                Step::Paused if way == Way::Return && !is_delegate => {
                    generator.step = Step::Running;
                    return self.wait_for(object, value, Reaction::ReturnInto(object));
                }
                Step::Paused => return self.drive(object, way, value),
                Step::Fresh if way == Way::Next => return self.drive(object, way, value),
                Step::Fresh | Step::Finished => {
                    generator.step = Step::Finished;
                    generator.frame = None;
                    match way {
                        Way::Next => self.answer_first(object, Ok((Value::Undefined, true)))?,
                        Way::Throw => self.answer_first(object, Err(value))?,
                        Way::Return => {
                            generator.step = Step::Running;
                            match self.promise_for(value) {
                                Ok(promise) => {
                                    self.react(promise, Reaction::Finish(object));
                                    return Ok(());
                                }
                                Err(Thrown::Value(error)) => {
                                    self.finish_generator(object);
                                    self.answer_first(object, Err(error))?;
                                }
                                Err(thrown) => return Err(thrown),
                            }
                        }
                    }
                }
            }
        }
    }

    pub(crate) fn finish_return(
        &mut self,
        object: ObjectRef,
        answer: Result<(Value, bool), Value>,
    ) -> Done<()> {
        self.finish_generator(object);
        self.answer_first(object, answer)?;
        self.pump(object)
    }

    pub(crate) fn delegate(&mut self, here: &mut Here, slot: u32) -> Done<Option<Outcome>> {
        let slot = here.base + slot as usize;
        let received = self.top();
        let mut way = core::mem::replace(&mut self.way, Way::Next);
        let (iterator, next) = (self.stack[slot], self.stack[slot + 1]);
        let is_async = here.code.traits.is_async;
        let result = if let Value::Number(asked) = self.stack[slot + 2] {
            self.stack[slot + 2] = Value::Bool(false);
            if way == Way::Throw {
                return Err(Thrown::Value(received));
            }
            way = if asked == 1.0 { Way::Return } else { Way::Next };
            received
        } else {
            let method = match way {
                Way::Next => next,
                Way::Throw => self.get(iterator, names::THROW)?,
                Way::Return => self.get(iterator, names::RETURN)?,
            };
            if method.is_nothing() && way == Way::Return {
                return Err(Thrown::Return(received));
            }
            if method.is_nothing() {
                self.close_iterator(iterator)?;
                let text = "The iterator does not provide a 'throw' method";
                return Err(self.mistake(Mistake::Type, text));
            }
            let result = self.call(method, iterator, &[received])?;
            if is_async {
                let asked = if way == Way::Return { 1.0 } else { 0.0 };
                self.stack[slot + 2] = Value::Number(asked);
                self.pop();
                here.at -= 1;
                self.save(here);
                return Ok(Some(Outcome::Waiting(result)));
            }
            result
        };
        if !matches!(result, Value::Object(_)) {
            return Err(self.mistake(Mistake::Type, "Iterator result is not an object"));
        }
        let done = self.get(result, names::DONE)?;
        let is_done = self.is_true(done);
        let value = self.get(result, names::VALUE)?;
        if is_done {
            if way == Way::Return {
                return Err(Thrown::Return(value));
            }
            self.replace(1, value);
            return Ok(None);
        }
        self.pop();
        here.at -= 1;
        self.save(here);
        Ok(Some(Outcome::Yielded(value)))
    }
}
