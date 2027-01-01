use choscormobile_luau::{Engine, Limits};

const LIMITS: Limits = Limits {
    memory: 8 << 20,
    steps: 1_000_000,
};

fn run(body: &str) -> Result<String, String> {
    let mut engine = Engine::new(LIMITS).map_err(|error| error.to_string())?;
    let source = format!("return {{ go = function(argument) {body} end }}");
    engine
        .add("main", &source)
        .map_err(|error| error.to_string())?;
    let bytes = engine
        .call("main", "go", b"21")
        .map_err(|error| error.to_string())?;
    String::from_utf8(bytes).map_err(|error| error.to_string())
}

fn refusal(body: &str) -> String {
    run(body).expect_err("the engine should refuse this")
}

#[test]
fn runs_code() {
    assert_eq!(run("return `{argument * 2}`"), Ok("42".into()));
}

#[test]
fn stops_endless_loops() {
    for body in [
        "while true do end",
        "while true do pcall(function() while true do end end) end",
        "coroutine.wrap(function() while true do end end)()",
        "return string.find(string.rep('a', 50000), string.rep('a*', 50) .. 'b')",
    ] {
        assert!(refusal(body).contains("busy for too long"), "{body}");
    }
}

#[test]
fn stops_endless_recursion() {
    let message = refusal("local function again() return again() end again()");
    assert!(message.contains("stack overflow"), "{message}");
}

#[test]
fn stops_memory_hogs() {
    for body in [
        "local all = {} while true do table.insert(all, string.rep('x', 10000) .. #all) end",
        "return string.rep('x', 100000000)",
        "buffer.create(1000000000)",
        "table.create(10000000, 0)",
    ] {
        assert!(refusal(body).contains("not enough memory"), "{body}");
    }
}

#[test]
fn survives_a_stopped_call() {
    let mut engine = Engine::new(LIMITS).expect("engine");
    engine
        .add(
            "main",
            "return { bad = function() while true do end end, good = function() return 'ok' end }",
        )
        .expect("module");
    assert!(engine.call("main", "bad", b"").is_err());
    assert_eq!(engine.call("main", "good", b""), Ok(b"ok".to_vec()));
}

#[test]
fn refuses_to_start_without_memory() {
    for memory in (0..400_000).step_by(1_000) {
        drop(Engine::new(Limits { memory, steps: 1 }));
    }
    assert!(
        Engine::new(Limits {
            memory: 1_000,
            steps: 1
        })
        .is_err()
    );
}

#[test]
fn hides_what_apps_must_not_reach() {
    for name in [
        "getfenv",
        "setfenv",
        "loadstring",
        "io",
        "collectgarbage",
        "newproxy",
    ] {
        let body = format!("return type(({name} :: any))");
        assert_eq!(run(&body), Ok("nil".into()), "{name}");
    }
    assert!(refusal("string.rep = nil return ''").contains("readonly"));
    assert!(refusal("getmetatable('').__index = nil return ''").contains("readonly"));
}

#[test]
fn modules_do_not_share_globals() {
    let mut engine = Engine::new(LIMITS).expect("engine");
    engine
        .add("first", "secret = 'leak' return {}")
        .expect("module");
    engine
        .add(
            "main",
            "require('first') return { go = function() return type(secret) end }",
        )
        .expect("module");
    assert_eq!(engine.call("main", "go", b""), Ok(b"nil".to_vec()));
}

#[test]
fn explains_mistakes() {
    let mut engine = Engine::new(LIMITS).expect("engine");
    let mistake = engine.add("app", "local = 1").expect_err("syntax");
    assert!(mistake.to_string().starts_with("app:1:"), "{mistake}");
    assert!(refusal("error('no')").starts_with("main:1: no"));
    assert!(refusal("return require('missing')").contains("no module 'missing'"));
    engine
        .add("loop", "return require('loop')")
        .expect("module");
    let mistake = engine.call("loop", "go", b"").expect_err("cycle");
    assert!(mistake.to_string().contains("needs itself"), "{mistake}");
}

#[test]
fn keeps_what_apps_print() {
    let mut engine = Engine::new(LIMITS).expect("engine");
    engine
        .add(
            "main",
            "return { go = function() print('hi', 3, nil) return '' end }",
        )
        .expect("module");
    engine.call("main", "go", b"").expect("call");
    assert_eq!(engine.take_log(), "hi 3 nil\n");
    assert_eq!(engine.take_log(), "");
}

#[test]
fn modules_are_found_beside_the_one_that_asks() {
    let mut engine = Engine::new(LIMITS).expect("engine");
    let add = |engine: &mut Engine, name: &str, source: &str| {
        engine.add(name, source).expect("module");
    };
    add(
        &mut engine,
        "app",
        "return { run = function() return require('./parts/row').name end }",
    );
    add(
        &mut engine,
        "app/parts/row",
        "return { name = require('./cell').name .. require('../words').name }",
    );
    add(&mut engine, "app/parts/cell", "return { name = 'cell ' }");
    add(&mut engine, "app/words", "return { name = 'words' }");
    assert_eq!(engine.call("app", "run", b"").expect("run"), b"cell words");
    for (name, problem) in [
        ("../../secret", "outside the app"),
        ("./missing", "there is no module 'bad/missing'"),
    ] {
        let source = format!("return {{ run = function() return require('{name}') end }}");
        let mut engine = Engine::new(LIMITS).expect("engine");
        add(&mut engine, "bad", &source);
        let error = engine
            .call("bad", "run", b"")
            .expect_err("refused")
            .to_string();
        assert!(error.contains(problem), "{error}");
    }
}
