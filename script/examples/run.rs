use choscormobile_script::heap::Value;
use choscormobile_script::{Engine, Native};
use std::{env, fs};

static PRINT: Native = Native {
    name: "print",
    length: 1,
    call: |engine, call| {
        let mut parts = Vec::new();
        for value in engine.arguments(call, 0) {
            parts.push(engine.describe(value));
        }
        println!("{}", parts.join(" "));
        Ok(Value::Undefined)
    },
    makes: false,
};

fn main() {
    for path in env::args().skip(1) {
        let source = if fs::exists(&path).unwrap_or(false) {
            fs::read_to_string(&path).unwrap_or_default()
        } else {
            path.clone()
        };
        let mut engine = Engine::new(512 << 20);
        let print = Value::Object(engine.native(&PRINT, &[]));
        engine.add_global("print", print);
        let result = engine.script(&path, &source);
        let result = result.and_then(|value| engine.run_jobs().map(|()| value));
        match result {
            Ok(value) => println!("{}", engine.describe(value)),
            Err(thrown) => println!("{}", engine.explain(thrown)),
        }
    }
}
