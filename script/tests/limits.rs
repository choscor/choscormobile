use choscormobile_script::{Engine, Stop, Thrown};

const MOST_BYTES: usize = 8 << 20;
const MOST_STEPS: u64 = 3_000_000;

fn run(source: &str) -> Result<String, Thrown> {
    let mut engine = Engine::new(MOST_BYTES);
    engine.allow(MOST_STEPS);
    let value = engine.script("test", source)?;
    engine.run_jobs()?;
    Ok(engine.describe(value))
}

#[test]
fn endless_work_is_stopped_everywhere() {
    for source in [
        "for (;;);",
        "const f = () => Promise.resolve().then(f); f()",
        "try { for (;;); } catch { } for (;;);",
        "function* g() { for (;;) yield 1 } for (const x of g());",
        "new Array(1e9).fill(0)",
        "Array.prototype.indexOf.call({ length: 2 ** 53 - 1 }, 1)",
        "[].concat.call({ length: 2 ** 52, [Symbol.isConcatSpreadable]: true })",
        "/(x+x+)+y/.test('x'.repeat(60))",
        "'a'.repeat(4e5).split('').sort(() => 1).sort(() => -1)",
        "JSON.stringify(Array(1e6).fill(Array(1e6)))",
        "[1].sort.call(new Proxy([], { get: (_, k) => k === 'length' ? 2 ** 40 : 1, has: () => true }))",
    ] {
        let result = run(source);
        assert!(
            matches!(result, Err(Thrown::Stop(_))),
            "{source}: {:?}",
            result.ok()
        );
    }
}

#[test]
fn memory_cannot_grow_past_its_limit() {
    for source in [
        "const all = []; for (;;) all.push({ a: [1, 2, 3] })",
        "const all = new Map(); for (let i = 0; ; i++) all.set(i, 'v' + i)",
        "const o = {}; for (let i = 0; ; i++) o['k' + i] = i",
        "const all = []; for (;;) all.push(() => all)",
    ] {
        let result = run(source);
        assert!(
            matches!(result, Err(Thrown::Stop(Stop::TooBig | Stop::TooSlow))),
            "{source}: {:?}",
            result.ok()
        );
    }
}

#[test]
fn a_text_or_number_that_would_be_huge_is_refused() {
    for source in [
        "let n = 3n; for (;;) n *= n",
        "1n << 10000000000n",
        "let text = 'x'; for (;;) text += text + 'y'",
        "const all = []; for (;;) all.push(new Uint8Array(1e5))",
        "'ab'.repeat(2 ** 31)",
        "'x'.padEnd(2 ** 40)",
    ] {
        let refused = format!("try {{ {source} }} catch (e) {{ e.name }}");
        assert_eq!(
            run(&refused).ok().as_deref(),
            Some("RangeError"),
            "{source}"
        );
    }
}

#[test]
fn unused_memory_is_given_back() {
    let source = "let kept = []; for (let i = 0; i < 60000; i++) { kept[i % 10] = { i, text: 'n' + i, list: [i, i] }; } kept.map(k => k.text + k.list.length).join()";
    let expected = (59990..60000).map(|i| format!("n{i}2"));
    let expected = expected.collect::<Vec<_>>().join(",");
    assert_eq!(run(source).ok(), Some(expected));
}

#[test]
fn deep_nesting_is_an_error_and_not_a_crash() {
    for (open, middle, close) in [
        ("(", "1", ")"),
        ("[", "", "]"),
        ("{", "", "}"),
        ("-", "1", ""),
        ("a=>", "1", ""),
        ("`${", "1", "}`"),
        ("1+", "1", ""),
        ("a.b(", "", ")"),
        ("if(1)", ";", ""),
        ("class A{x=", "1", "}"),
    ] {
        let source = open.repeat(20_000) + middle + &close.repeat(20_000);
        run(&source).ok();
        let pattern = format!("new RegExp('('.repeat(20000) + ')'.repeat(20000)); {open:?}");
        run(&pattern).ok();
    }
    for source in [
        "(function f() { f() })()",
        "const o = {}; o.toString = () => '' + o; '' + o",
        "let a = []; for (let i = 0; i < 1e5; i++) a = [a]; try { a.flat(Infinity) } catch {} JSON.stringify(a)",
        "JSON.parse('['.repeat(1e5))",
        "let p = {}; for (let i = 0; i < 1e5; i++) p = new Proxy(p, {}); p.x",
        "let f = () => 1; for (let i = 0; i < 1e5; i++) f = f.bind(null); f()",
        "class A { get x() { return this.x } } new A().x",
        "[1].map(function f() { return [1].map(f) })",
        "let g = function* () { yield* g() }; g().next()",
    ] {
        assert!(run(source).is_err(), "{source}");
    }
}
