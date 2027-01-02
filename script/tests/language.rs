use choscormobile_script::{Engine, Stop, Thrown};

fn value_of(source: &str) -> String {
    let mut engine = Engine::new(64 << 20);
    engine.allow(50_000_000);
    let result = engine.script("test", source);
    let result = result.and_then(|value| engine.run_jobs().map(|()| value));
    match result {
        Ok(value) => engine.describe(value),
        Err(thrown) => engine.explain(thrown),
    }
}

fn check(cases: &[(&str, &str)]) {
    for (source, expected) in cases {
        let found = value_of(source);
        let first = found.lines().next().unwrap_or("");
        assert_eq!(first, *expected, "{source}");
    }
}

#[test]
fn with_statements_look_inside_their_object_first() {
    check(&[
        (
            "var o = {a: 1}; var a = 5; with (o) { a = 2; a++; a += 3 } o.a + ':' + a",
            "6:5",
        ),
        (
            "var n = 1; with ({m: 2}) { n = m; var v = 3; typeof nothing } n + v",
            "5",
        ),
        ("with ({f() { return this.k }, k: 7}) f()", "7"),
        (
            "var o = {x: 1}; var f; with (o) { f = (y) => x + y } o.x = 4; f(1)",
            "5",
        ),
        ("with ({a: 1, b: 1}) with ({a: 2}) a + b", "3"),
        ("var o = {a: 1}; with (o) delete a; 'a' in o", "false"),
        ("with ([1]) typeof values", "undefined"),
        (
            "with ({l: [1, 2]}) l.map(function (i) { let l = 9; return i + l }).join()",
            "10,11",
        ),
        (
            "var o = {a: 1, b: 0}; with (o) [a, b] = [3, 4]; o.a + o.b",
            "7",
        ),
        (
            "var o = {i: 0}, t = ''; with (o) for (i in {p: 1, q: 2}) t += i; t + o.i",
            "pqq",
        ),
        (
            "new Function('with (this) { return q + 1 }').call({q: 2})",
            "3",
        ),
        (
            "function* g() { with ({a: 1}) { yield a; a = yield a + 1; yield a } } var s = g(); s.next(); s.next(); s.next(8).value",
            "8",
        ),
        (
            "with (null) 1",
            "TypeError: Cannot convert undefined or null to object",
        ),
        (
            "'use strict'; with ({}) 1",
            "SyntaxError: 'with' statements are not allowed in strict mode",
        ),
    ]);
}

#[test]
fn numbers_and_texts_work_like_on_the_web() {
    check(&[
        ("0.1 + 0.2", "0.30000000000000004"),
        ("1 / 3 + ''", "0.3333333333333333"),
        ("-7 % 3", "-1"),
        ("1e21 + 1 + ''", "1e+21"),
        ("(25).toString(2)", "11001"),
        ("(1.005).toFixed(2)", "1.00"),
        ("-1 >>> 28", "15"),
        ("2n ** 100n + ''", "1267650600228229401496703205376"),
        ("'Xin chào Việt Nam'.toUpperCase()", "XIN CHÀO VIỆT NAM"),
        ("'e\\u0302\\u0323'.normalize('NFC')", "ệ"),
        ("[...'a😀b'].length", "3"),
        ("'a-b-c'.replaceAll('-', '+')", "a+b+c"),
        ("`${1 + 1} and ${'x'.padStart(3, '.')}`", "2 and ..x"),
        ("parseInt('0x1f') + parseFloat('2.5e1abc')", "56"),
    ]);
}

#[test]
fn functions_classes_and_closures_work() {
    check(&[
        (
            "const add = []; for (let i = 0; i < 3; i++) add.push(() => i); add.map(f => f()).join()",
            "0,1,2",
        ),
        (
            "function f(a, b = a + 1, ...rest) { return [a, b, rest.length].join() } f(1, undefined, 3, 4)",
            "1,2,2",
        ),
        (
            "class A { #x = 1; static y = 5; get x() { return this.#x } }
             class B extends A { get x() { return super.x + B.y } } new B().x",
            "6",
        ),
        (
            "const { a: [, second], ...rest } = { a: [1, 2], b: 3, c: 4 }; second + Object.keys(rest).join('')",
            "2bc",
        ),
        (
            "(function () { return typeof hoisted; function hoisted() {} })()",
            "function",
        ),
        ("let o = { a: null }; o.a?.b.c ?? 'nothing'", "nothing"),
        (
            "try { early; let early } catch (e) { e.name }",
            "ReferenceError",
        ),
        (
            "outer: for (let i = 0; ; i++) for (;;) { if (i > 4) break outer; continue outer }; 'left'",
            "left",
        ),
        (
            "(() => { try { return 'try' } finally { globalThis.ran = 1 } })() + ran",
            "try1",
        ),
    ]);
}

#[test]
fn generators_and_promises_keep_their_order() {
    check(&[
        (
            "function* count() { let got = yield 1; yield got * 2 } const c = count(); c.next(); c.next(21).value",
            "42",
        ),
        (
            "[...new Set([3, 1, 3])].concat([...new Map([[1, 2]])]).join('|')",
            "3|1|1,2",
        ),
        (
            "Iterator.from([1, 2, 3, 4]).filter(x => x % 2).map(x => x * x).toArray().join()",
            "1,9",
        ),
    ]);
    let mut engine = Engine::new(64 << 20);
    let source = "globalThis.seen = [];
        (async () => { seen.push(1); await null; seen.push(4); for await (const x of [5, 6]) seen.push(x) })();
        Promise.resolve().then(() => seen.push(3));
        Promise.reject(new Error('no')).catch(e => seen.push(e.message));
        seen.push(2)";
    assert!(engine.script("test", source).is_ok());
    assert!(engine.run_jobs().is_ok());
    let seen = engine.script("test", "seen.join()").ok().unwrap();
    assert_eq!(engine.describe(seen), "1,2,4,3,no,5,6");
}

#[test]
fn the_library_covers_everyday_pages() {
    check(&[
        (
            "[5, 1, 10].sort().join() + [5, 1, 10].toSorted((a, b) => a - b).join()",
            "1,10,51,5,10",
        ),
        (
            "JSON.stringify({ a: [1, 'x', null, undefined], b: undefined, c: new Date(0) })",
            r#"{"a":[1,"x",null,null],"c":"1970-01-01T00:00:00.000Z"}"#,
        ),
        ("JSON.parse('{\"a\":[1,{\"b\":2}]}').a[1].b", "2"),
        (
            "Object.entries(Object.groupBy([1, 2, 3], x => x % 2 ? 'odd' : 'even')).join(';')",
            "odd,1,3;even,2",
        ),
        (
            "new Date(Date.UTC(2024, 1, 29)).toISOString()",
            "2024-02-29T00:00:00.000Z",
        ),
        (
            "new Uint8Array([1, 2, 300]).join() + new Uint8Array([255, 1]).toHex()",
            "1,2,44ff01",
        ),
        (
            "new Proxy({}, { get: (_, name) => name + '!' }).hello",
            "hello!",
        ),
        (
            "Reflect.ownKeys({ b: 1, 2: 1, a: 1, 1: 1 }).join()",
            "1,2,b,a",
        ),
        (
            "structuredClone",
            "ReferenceError: structuredClone is not defined",
        ),
    ]);
}

#[test]
fn patterns_match_like_on_the_web() {
    check(&[
        (
            "'2024-05-06'.replace(/(?<y>\\d+)-(?<m>\\d+)-(?<d>\\d+)/, '$<d>/$<m>/$<y>')",
            "06/05/2024",
        ),
        ("/(?<=\\$)\\d+(?!\\d|\\.)/.exec('a $42')[0]", "42"),
        ("'aBc'.match(/b/i).index", "1"),
        ("[...'a1b22'.matchAll(/\\d+/g)].join()", "1,22"),
        ("/^\\p{Lu}\\p{Ll}+$/u.test('Đường')", "true"),
        ("/^[\\p{L}--[a-z]]$/v.test('a')", "false"),
        (
            "/(a+)+$/.test('aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaab')",
            "TooSlow",
        ),
    ]);
}

#[test]
fn mistakes_are_reported_with_their_place() {
    let text = value_of("function f() {\n  return null.x;\n}\nf()");
    assert!(text.contains("TypeError"), "{text}");
    assert!(text.contains("at f (test:2:"), "{text}");
    assert!(value_of("let a; let a").contains("SyntaxError"));
    assert!(value_of("a b").contains("SyntaxError"));
}

#[test]
fn modules_share_live_names() {
    let mut engine = Engine::new(64 << 20);
    engine.load_module = Some(|_, asked, _| {
        let source = "export let count = 0; export const add = () => { count++ }";
        (asked == "./count.js").then(|| ("count.js".into(), source.into()))
    });
    let source = "import { count, add } from './count.js'; add(); add(); globalThis.found = count";
    let place = engine.add_module("main.js", source).ok().unwrap();
    assert!(engine.run_module(place).is_ok());
    assert!(engine.run_jobs().is_ok());
    let found = engine.script("test", "found").ok().unwrap();
    assert_eq!(engine.describe(found), "2");
}

#[test]
fn a_module_that_cannot_be_loaded_breaks_no_other() {
    let mut engine = Engine::new(64 << 20);
    engine.load_module = Some(|_, asked, _| {
        let source = match asked {
            "b" => "import 'c'; import 'missing'",
            "c" => "import { b } from 'd'",
            "d" => "export * from 'b'; export const b = 1",
            _ => return None,
        };
        Some((asked.into(), source.into()))
    });
    for (name, source) in [
        ("one", "import 'b'"),
        ("two", "import 'c'"),
        ("three", "import 'd'"),
    ] {
        let place = engine.add_module(name, source).ok().unwrap();
        assert!(engine.run_module(place).is_err(), "{name}");
    }
}

#[test]
fn a_page_cannot_see_the_clock_or_the_host_unless_it_is_given_one() {
    check(&[
        ("Date.now()", "0"),
        (
            "typeof require + typeof process + typeof window + typeof SharedArrayBuffer",
            "undefinedundefinedundefinedundefined",
        ),
    ]);
    let mut engine = Engine::new(64 << 20);
    engine.allow(1000);
    let stopped = engine.script(
        "test",
        "try { for (;;); } catch { 'caught' } finally { 'kept' }",
    );
    assert!(matches!(stopped, Err(Thrown::Stop(Stop::TooSlow))));
}

#[test]
fn numbers_and_dates_are_written_like_in_each_language() {
    check(&[
        ("(1234567.891).toLocaleString('vi')", "1.234.567,891"),
        (
            "new Intl.NumberFormat('vi', { style: 'currency', currency: 'VND' }).format(1250000)",
            "1.250.000\u{a0}₫",
        ),
        (
            "new Intl.NumberFormat('en-US', { style: 'currency', currency: 'USD' }).format(-0.5)",
            "-$0.50",
        ),
        (
            "new Intl.NumberFormat('en', { notation: 'compact' }).format(1234567)",
            "1.2M",
        ),
        ("(123456789012345678901n).toLocaleString('de')", "123.456.789.012.345.678.901"),
        (
            "const zone = { timeZone: 'Asia/Ho_Chi_Minh' };
             new Date(Date.UTC(2026, 11, 31, 17, 5)).toLocaleDateString('vi', { ...zone, dateStyle: 'full' })",
            "Thứ Sáu, 1 tháng 1, 2027",
        ),
        (
            "[6, 0].map(month => new Date(Date.UTC(2026, month, 1)).toLocaleTimeString('en-US', { timeZone: 'America/New_York', timeStyle: 'short' })) + ''",
            "8:00 PM,7:00 PM",
        ),
        ("new Date(0).toLocaleDateString('de', { timeZone: 'UTC' })", "1.1.1970"),
        ("new Date(NaN).toLocaleString()", "Invalid Date"),
        (
            "new Intl.NumberFormat('en', { minimumFractionDigits: 2, maximumFractionDigits: 2, roundingIncrement: 5 }).format(1.275) + [0.5, 2].toLocaleString('de')",
            "1.300,5,2",
        ),
    ]);
}

#[test]
fn words_are_chosen_ordered_and_cut_like_in_each_language() {
    check(&[
        (
            "['đ', 'z', 'á', 'a', 'e', 'd'].sort(new Intl.Collator('vi').compare).join('')",
            "aádđez",
        ),
        (
            "['a10', 'a9'].sort(new Intl.Collator('en', { numeric: true }).compare) + ''",
            "a9,a10",
        ),
        ("'a'.localeCompare('A', 'en', { sensitivity: 'base' })", "0"),
        (
            "new Intl.PluralRules('en', { type: 'ordinal' }).select(22)",
            "two",
        ),
        ("new Intl.PluralRules('vi').select(1)", "other"),
        (
            "new Intl.RelativeTimeFormat('vi', { numeric: 'auto' }).format(-1, 'day')",
            "hôm qua",
        ),
        (
            "new Intl.RelativeTimeFormat('en').format(-1, 'day')",
            "1 day ago",
        ),
        (
            "new Intl.ListFormat('vi').format(['a', 'b', 'c'])",
            "a, b và c",
        ),
        (
            "[...new Intl.Segmenter().segment('e\\u0301👨‍👩‍👧🇻🇳')].length",
            "3",
        ),
        (
            "[...new Intl.Segmenter('en', { granularity: 'word' }).segment('Hi, you')].filter(cut => cut.isWordLike).length",
            "2",
        ),
        ("new Intl.Locale('vi').maximize().toString()", "vi-Latn-VN"),
        ("Intl.getCanonicalLocales('EN-us') + ''", "en-US"),
    ]);
}

#[test]
fn wrong_choices_for_a_language_are_refused() {
    for source in [
        "'a'.toLocaleUpperCase && new Intl.NumberFormat('e')",
        "new Intl.DateTimeFormat('en', { timeZone: 'Mars/Base' })",
        "new Intl.DateTimeFormat('en', { timeZone: '+aéb' })",
        "new Intl.DateTimeFormat('en', { timeZone: '+é12' })",
        "new Intl.NumberFormat('en', { maximumFractionDigits: 101 })",
        "new Intl.NumberFormat('en', { style: 'currency', currency: 'dong' })",
        "new Intl.DateTimeFormat('en').format(NaN)",
        "new Intl.PluralRules('en', { type: 'many' })",
    ] {
        let caught = format!("try {{ {source}; 'none' }} catch (error) {{ error.name }}");
        assert_eq!(value_of(&caught), "RangeError", "{source}");
    }
}
