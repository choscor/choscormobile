use super::{Call, Done, Engine, Job, Known, Mistake, Native, Thrown};
use crate::heap::{ObjectRef, Value};
use crate::names;
use crate::object::{Kind, Promise, Reaction, State, Way};
use alloc::boxed::Box;
use alloc::vec::Vec;

#[derive(Clone, Copy)]
pub struct Capability {
    pub promise: Value,
    pub resolve: Value,
    pub reject: Value,
}

static RESOLVE: Native = Native {
    name: "",
    length: 1,
    call: |engine, call| settle(engine, call, true),
    makes: false,
};

static REJECT: Native = Native {
    name: "",
    length: 1,
    call: |engine, call| settle(engine, call, false),
    makes: false,
};

static TAKE: Native = Native {
    name: "",
    length: 2,
    call: |engine, call| {
        for place in 0..2 {
            let cell = engine.data(call, place);
            let Value::Cell(cell) = cell else { continue };
            if engine.heap.in_cell(cell) != Value::Undefined {
                let text = "Promise executor has already been invoked";
                return Err(engine.mistake(Mistake::Type, text));
            }
            let value = engine.argument(call, place);
            engine.heap.set_cell(cell, value);
        }
        Ok(Value::Undefined)
    },
    makes: false,
};

static FROM_SYNC: Native = Native {
    name: "",
    length: 1,
    call: |engine, call| {
        let value = engine.argument(call, 0);
        let is_done = engine.data(call, 0) == Value::Bool(true);
        Ok(engine.result(value, is_done))
    },
    makes: false,
};

static CLOSE_SYNC: Native = Native {
    name: "",
    length: 1,
    call: |engine, call| {
        let iterator = engine.data(call, 0);
        let error = Thrown::Value(engine.argument(call, 0));
        Err(engine.close_after(iterator, error))
    },
    makes: false,
};

fn settle(engine: &mut Engine, call: &Call, is_kept: bool) -> Done<Value> {
    let (promise, used) = (engine.data(call, 0), engine.data(call, 1));
    let (Value::Object(promise), Value::Cell(used)) = (promise, used) else {
        return Ok(Value::Undefined);
    };
    if engine.heap.in_cell(used) == Value::Bool(true) {
        return Ok(Value::Undefined);
    }
    engine.heap.set_cell(used, Value::Bool(true));
    let value = engine.argument(call, 0);
    if is_kept {
        engine.resolve(promise, value)?;
    } else {
        engine.reject(promise, value);
    }
    Ok(Value::Undefined)
}

impl Engine {
    #[must_use]
    pub fn data(&self, call: &Call, place: usize) -> Value {
        match &self.heap.object(call.function).kind {
            Kind::Native(_, values) => values.get(place).copied().unwrap_or_default(),
            _ => Value::Undefined,
        }
    }

    pub fn new_promise(&mut self) -> ObjectRef {
        let prototype = self.known(Known::Promise);
        self.promise_with(prototype)
    }

    pub fn promise_with(&mut self, prototype: ObjectRef) -> ObjectRef {
        let promise = Promise {
            state: State::Waiting,
            value: Value::Undefined,
            waiting: Vec::new(),
            is_handled: false,
        };
        self.heap
            .plain(Some(prototype), Kind::Promise(Box::new(promise)))
    }

    pub fn promise(&mut self, object: ObjectRef) -> Option<&mut Promise> {
        match &mut self.heap.object_mut(object).kind {
            Kind::Promise(promise) => Some(promise),
            _ => None,
        }
    }

    pub fn broken_reason(&mut self, object: ObjectRef) -> Option<Value> {
        let promise = self.promise(object)?;
        (promise.state == State::Broken).then_some(promise.value)
    }

    fn finish_promise(&mut self, object: ObjectRef, state: State, value: Value) {
        let Some(promise) = self.promise(object) else {
            return;
        };
        if promise.state != State::Waiting {
            return;
        }
        promise.state = state;
        promise.value = value;
        let waiting = core::mem::take(&mut promise.waiting);
        if state == State::Broken && !promise.is_handled {
            self.unhandled.push(object);
        }
        for reaction in waiting {
            self.jobs.push_back(Job::React {
                reaction,
                state,
                value,
            });
        }
    }

    pub fn reject(&mut self, promise: ObjectRef, value: Value) {
        self.finish_promise(promise, State::Broken, value);
    }

    pub fn resolve(&mut self, promise: ObjectRef, value: Value) -> Done<()> {
        if value == Value::Object(promise) {
            let text = "Chaining cycle detected for promise";
            if let Thrown::Value(error) = self.mistake(Mistake::Type, text) {
                self.reject(promise, error);
            }
            return Ok(());
        }
        if !matches!(value, Value::Object(_)) {
            self.finish_promise(promise, State::Kept, value);
            return Ok(());
        }
        match self.get(value, names::THEN) {
            Ok(then) if self.is_callable(then) => {
                self.jobs.push_back(Job::Follow {
                    promise,
                    thenable: value,
                    then,
                });
            }
            Ok(_) => self.finish_promise(promise, State::Kept, value),
            Err(Thrown::Value(error)) => self.reject(promise, error),
            Err(thrown) => return Err(thrown),
        }
        Ok(())
    }

    pub fn react(&mut self, object: ObjectRef, reaction: Reaction) {
        let Some(promise) = self.promise(object) else {
            return;
        };
        promise.is_handled = true;
        let (state, value) = (promise.state, promise.value);
        if state == State::Waiting {
            promise.waiting.push(reaction);
            return;
        }
        if state == State::Broken {
            self.unhandled.retain(|known| *known != object);
        }
        self.jobs.push_back(Job::React {
            reaction,
            state,
            value,
        });
    }

    pub fn promise_for(&mut self, value: Value) -> Done<ObjectRef> {
        if let Value::Object(object) = value
            && let Kind::Promise(_) = self.heap.object(object).kind
        {
            let class = self.get(value, names::CONSTRUCTOR)?;
            if class == Value::Object(self.known(Known::PromiseClass)) {
                return Ok(object);
            }
        }
        let promise = self.new_promise();
        self.resolve(promise, value)?;
        Ok(promise)
    }

    pub fn resolvers(&mut self, promise: ObjectRef) -> (Value, Value) {
        let used = Value::Cell(self.heap.cell(Value::Bool(false)));
        let data = [Value::Object(promise), used];
        let resolve = self.native(&RESOLVE, &data);
        let reject = self.native(&REJECT, &data);
        (Value::Object(resolve), Value::Object(reject))
    }

    pub fn capability(&mut self, class: Value) -> Done<Capability> {
        let Value::Object(object) = class else {
            return Err(self.not_a_constructor(class));
        };
        if !self.is_constructor(class) {
            return Err(self.not_a_constructor(class));
        }
        if object == self.known(Known::PromiseClass) {
            let promise = self.new_promise();
            let (resolve, reject) = self.resolvers(promise);
            return Ok(Capability {
                promise: Value::Object(promise),
                resolve,
                reject,
            });
        }
        let resolve = self.heap.cell(Value::Undefined);
        let reject = self.heap.cell(Value::Undefined);
        let data = [Value::Cell(resolve), Value::Cell(reject)];
        let take = Value::Object(self.native(&TAKE, &data));
        let promise = self.construct(object, object, &[take])?;
        let (resolve, reject) = (self.heap.in_cell(resolve), self.heap.in_cell(reject));
        if !self.is_callable(resolve) || !self.is_callable(reject) {
            let text = "Promise resolve or reject function is not callable";
            return Err(self.mistake(Mistake::Type, text));
        }
        Ok(Capability {
            promise,
            resolve,
            reject,
        })
    }

    #[expect(clippy::needless_pass_by_value)]
    pub(crate) fn run_job(&mut self, job: Job) -> Done<()> {
        match job {
            Job::Follow {
                promise,
                thenable,
                then,
            } => {
                self.heap
                    .kept
                    .extend([Value::Object(promise), thenable, then]);
                let (resolve, reject) = self.resolvers(promise);
                match self.call(then, thenable, &[resolve, reject]) {
                    Ok(_) => Ok(()),
                    Err(Thrown::Value(error)) => {
                        self.call(reject, Value::Undefined, &[error])?;
                        Ok(())
                    }
                    Err(thrown) => Err(thrown),
                }
            }
            Job::React {
                reaction,
                state,
                value,
            } => {
                self.heap.kept.push(value);
                self.run_reaction(reaction, state, value)
            }
        }
    }

    fn run_reaction(&mut self, reaction: Reaction, state: State, value: Value) -> Done<()> {
        let is_kept = state == State::Kept;
        let way = if is_kept { Way::Next } else { Way::Throw };
        match reaction {
            Reaction::Resume(object) => {
                self.heap.kept.push(Value::Object(object));
                self.drive(object, way, value)
            }
            Reaction::ReturnInto(object) => {
                self.heap.kept.push(Value::Object(object));
                let way = if is_kept { Way::Return } else { Way::Throw };
                self.drive(object, way, value)
            }
            Reaction::Finish(object) => {
                self.heap.kept.push(Value::Object(object));
                let answer = if is_kept {
                    Ok((value, true))
                } else {
                    Err(value)
                };
                self.finish_return(object, answer)
            }
            Reaction::Proceed(place) => self.proceed(place, is_kept, value),
            Reaction::Call {
                kept,
                broken,
                promise,
                resolve,
                reject,
            } => {
                let objects = promise.map(Value::Object);
                self.heap.kept.extend(objects);
                self.heap.kept.extend([kept, broken, resolve, reject]);
                let handler = if is_kept { kept } else { broken };
                let result = if self.is_callable(handler) {
                    self.call(handler, Value::Undefined, &[value])
                } else if is_kept {
                    Ok(value)
                } else {
                    Err(Thrown::Value(value))
                };
                match (result, promise) {
                    (Ok(value), Some(promise)) => self.resolve(promise, value),
                    (Err(Thrown::Value(error)), Some(promise)) => {
                        self.reject(promise, error);
                        Ok(())
                    }
                    (Ok(value), None) if resolve != Value::Undefined => {
                        self.call(resolve, Value::Undefined, &[value]).map(|_| ())
                    }
                    (Err(Thrown::Value(error)), None) if reject != Value::Undefined => {
                        self.call(reject, Value::Undefined, &[error]).map(|_| ())
                    }
                    (Err(Thrown::Stop(stop)), _) => Err(Thrown::Stop(stop)),
                    _ => Ok(()),
                }
            }
        }
    }

    pub fn then(&mut self, promise: ObjectRef, kept: Value, broken: Value) -> ObjectRef {
        let next = self.new_promise();
        self.react(
            promise,
            Reaction::Call {
                kept,
                broken,
                promise: Some(next),
                resolve: Value::Undefined,
                reject: Value::Undefined,
            },
        );
        next
    }

    pub(crate) fn async_iterator(&mut self, value: Value) -> Done<(Value, Value)> {
        let method = self.get(value, names::ASYNC_ITERATOR)?;
        if !method.is_nothing() {
            return self.iterator_by(value, method);
        }
        let (iterator, next) = self.iterator_of(value)?;
        let prototype = self.known(Known::AsyncFromSync);
        let object = self.heap.plain(Some(prototype), Kind::Plain);
        self.heap.object_mut(object).elements = Vec::from([iterator, next]);
        let wrapped = Value::Object(object);
        let next = self.get(wrapped, names::NEXT)?;
        Ok((wrapped, next))
    }

    pub fn continue_sync(
        &mut self,
        result: Done<Value>,
        iterator: Value,
        closes: bool,
    ) -> Done<Value> {
        let promise = self.new_promise();
        let parts = result.and_then(|result| {
            if !matches!(result, Value::Object(_)) {
                return Err(self.mistake(Mistake::Type, "Iterator result is not an object"));
            }
            let done = self.get(result, names::DONE)?;
            let is_done = self.is_true(done);
            let value = self.get(result, names::VALUE)?;
            let inner = match self.promise_for(value) {
                Err(thrown) if !is_done && closes => {
                    return Err(self.close_after(iterator, thrown));
                }
                inner => inner?,
            };
            Ok((is_done, inner))
        });
        match parts {
            Ok((is_done, inner)) => {
                let kept = Value::Object(self.native(&FROM_SYNC, &[Value::Bool(is_done)]));
                let broken = if is_done || !closes {
                    Value::Undefined
                } else {
                    Value::Object(self.native(&CLOSE_SYNC, &[iterator]))
                };
                self.react(
                    inner,
                    Reaction::Call {
                        kept,
                        broken,
                        promise: Some(promise),
                        resolve: Value::Undefined,
                        reject: Value::Undefined,
                    },
                );
            }
            Err(Thrown::Value(error)) => self.reject(promise, error),
            Err(thrown) => return Err(thrown),
        }
        Ok(Value::Object(promise))
    }
}
