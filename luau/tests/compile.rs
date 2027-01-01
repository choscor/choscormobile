use choscormobile_luau::compile;
use std::thread;
use std::time::{Duration, Instant};

const PHONE_STACK: usize = 128 * 4096;
const LARGEST_SOURCE: usize = 256 * 1024;
const DEEP: [(&str, &str, &str, &str); 14] = [
    ("return ", "(", "1", ")"),
    ("return ", "{", "1", "}"),
    ("return ", "{a=", "1", "}"),
    ("return ", "f(", "1", ")"),
    ("return ", "a[", "1", "]"),
    ("return ", "`{", "1", "}`"),
    ("return ", "function() return ", "1", " end"),
    ("return ", "if a then b else ", "1", ""),
    ("return ", "2^", "1", ""),
    ("return ", "a..", "a", ""),
    ("", "function f() ", "", "end "),
    ("", "for i = 1, 2 do ", "", "end "),
    ("type A = ", "{", "number", "}"),
    ("type A = ", "B<", "number", ">"),
];

fn mistake(source: &str) -> String {
    match compile(source) {
        Err(error) => error.to_string(),
        Ok(bytecode) => {
            assert_eq!(bytecode.first(), Some(&0), "this should not compile");
            String::from_utf8_lossy(&bytecode).into_owned()
        }
    }
}

fn on_the_phones_stack(work: impl FnOnce() + Send + 'static) {
    let worker = thread::Builder::new().stack_size(PHONE_STACK).spawn(work);
    worker
        .expect("a thread")
        .join()
        .expect("the compiler must not stop the thread");
}

#[test]
fn refuses_deep_nesting_before_the_stack_is_full() {
    on_the_phones_stack(|| {
        for (start, open, middle, close) in DEEP {
            for depth in [200, 249, 1_000, 10_000] {
                let source = [start, &open.repeat(depth), middle, &close.repeat(depth)].concat();
                let made = compile(&source).expect("an answer");
                if depth >= 1_000 {
                    assert_eq!(made.first(), Some(&0), "{depth} times {open}");
                }
            }
        }
    });
}

#[test]
fn says_where_a_mistake_is() {
    assert!(mistake("local a = 1\nlocal = 2").contains(":2: Expected identifier"));
    assert!(mistake(&"(".repeat(10_000)).contains("recursion depth"));
    let many = (0..300).map(|name| format!("a{name}")).collect::<Vec<_>>();
    assert!(mistake(&format!("local {} = f()", many.join(","))).contains("registers"));
    assert!(mistake("return 1e").contains("Malformed number"));
}

#[test]
fn refuses_sources_that_take_too_much() {
    assert!(mistake(&" ".repeat(LARGEST_SOURCE + 1)).contains("too long"));
    for line in ["function f() end\n", "x = y + 1 ", "a.b.c += 1 "] {
        let source = line.repeat(LARGEST_SOURCE / line.len());
        let started = Instant::now();
        assert!(mistake(&source).contains("takes too much"), "{line}");
        assert!(started.elapsed() < Duration::from_secs(4), "{line}");
    }
    assert!(compile("return 1").is_ok_and(|made| made.first() != Some(&0)));
}

#[test]
fn survives_damaged_sources() {
    let source = include_str!("../../sdk/rich.luau");
    let pieces = [
        "(", "end", "\"", "[[", "`{", "\0", "1e999", "0x", "::", "--[[",
    ];
    let places = source.char_indices().step_by(source.len() / 400);
    for ((place, _), piece) in places.zip(pieces.iter().cycle()) {
        let (before, after) = source.split_at(place);
        for damaged in [
            [before, piece, after].concat(),
            before.to_owned(),
            after.to_owned(),
        ] {
            assert!(compile(&damaged).is_ok_and(|made| !made.is_empty()));
        }
    }
}

#[test]
fn compiles_the_same_every_time_and_on_every_thread() {
    let source = include_str!("../../sdk/controls.luau");
    let first = compile(source).expect("bytecode");
    let workers: Vec<_> = (0..4)
        .map(|_| thread::spawn(move || compile(source).expect("bytecode")))
        .collect();
    for worker in workers {
        assert_eq!(worker.join().expect("a result"), first);
    }
}
