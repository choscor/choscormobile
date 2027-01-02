use choscormobile_script::Engine;
use std::thread;

const PARTS: &[&str] = &[
    "x",
    "y",
    "0",
    "1",
    "-1",
    "2**32",
    "NaN",
    "1n",
    "'text'",
    "'\\ud800'",
    "null",
    "undefined",
    "[]",
    "[1,,3]",
    "{}",
    "({a:1,get b(){return x}})",
    "(",
    ")",
    "{",
    "}",
    "[",
    "]",
    ";",
    ",",
    "=",
    "=>",
    "...",
    "?.",
    "??",
    ".",
    "+",
    "-",
    "*",
    "**",
    "<<",
    ">>>",
    "in",
    "of",
    "instanceof",
    "new ",
    "delete ",
    "typeof ",
    "void ",
    "await ",
    "yield ",
    "async ",
    "function f(x,...y)",
    "function*g()",
    "class A extends Array",
    "super",
    "this",
    "let ",
    "const ",
    "var ",
    "for(",
    "while(0)",
    "if(1)",
    "else ",
    "try{",
    "}catch(x){",
    "}finally{",
    "return ",
    "throw ",
    "break;",
    "continue;",
    "switch(x){case 1:",
    "`a${",
    "}b`",
    "/a(b|c)*?/gu",
    ".length=",
    ".map(",
    ".splice(0,1,",
    ".sort(",
    "Symbol.iterator",
    "[Symbol.toPrimitive]",
    "new Proxy([],{})",
    "new Uint8Array(8)",
    ".buffer.transfer()",
    "new DataView(new ArrayBuffer(8))",
    ".fill(",
    ".set(",
    ".slice(",
    ".constructor",
    ".prototype",
    "__proto__:",
    "Reflect.construct(",
    "Object.defineProperty(",
    "eval(",
    "Function(",
    "arguments",
    "\n",
    "//",
    "/*",
    "*/",
    "#a",
    "static ",
    "import(",
    "export ",
    "\\u0061",
    "\u{2028}",
    "ệ",
];

const WHOLE: &[&str] = &[
    "const a = [1, 2, 3]; a.sort(() => { a.length = 0; return 1 }); a.map(x => x + 1).join()",
    "const u = new Uint8Array(16); u.set({ length: 4, get 0() { u.buffer.transfer(); return 1 } }); u[3] = 1",
    "class A { #x = 1; static has(o) { return #x in o } } A.has(new A()); new (class extends A { constructor() { super() } })",
    "function* g() { try { yield 1 } finally { yield 2 } } for (const x of g()) break; [...g()]",
    "const m = new Map([[1, 2]]); m.forEach((v, k) => { m.delete(k); if (k < 50) m.set(k + 1, v) })",
    "'aXbX'.replace(/(x)|(b)/gi, (all, ...rest) => rest.length); /(?<n>a)\\k<n>/.exec('aa').groups.n",
    "JSON.stringify({ toJSON() { return [new Date(5), { a: 1n < 2 }] } }, null, 2); JSON.parse('[1,{}]', function () { return this })",
    "async function f() { for await (const x of [Promise.resolve(1)]) await x; throw 1 } f().catch(() => 2)",
];

struct Dice(u64);

impl Dice {
    fn roll(&mut self, most: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 >> 11).unwrap() % most
    }
}

fn run(source: &str) {
    let mut engine = Engine::new(4 << 20);
    engine.allow(50_000);
    engine.script("test", source).ok();
    engine.run_jobs().ok();
}

fn mixed(dice: &mut Dice) -> String {
    (0..=dice.roll(24))
        .map(|_| PARTS[dice.roll(PARTS.len())])
        .collect()
}

fn damaged(dice: &mut Dice) -> String {
    let mut letters: Vec<char> = WHOLE[dice.roll(WHOLE.len())].chars().collect();
    for _ in 0..=dice.roll(3) {
        let at = dice.roll(letters.len());
        let part = PARTS[dice.roll(PARTS.len())];
        let end = (at + dice.roll(6)).min(letters.len());
        letters.splice(at..end, part.chars());
    }
    letters.into_iter().collect()
}

#[test]
fn random_programs_never_crash_the_engine() {
    let workers: Vec<_> = (1..=4)
        .map(|seed| {
            thread::spawn(move || {
                let mut dice = Dice(0x9E37_79B9_7F4A_7C15 + seed);
                for _ in 0..1500 {
                    let source = mixed(&mut dice);
                    run(&source);
                    let source = damaged(&mut dice);
                    run(&source);
                }
            })
        })
        .collect();
    for worker in workers {
        assert!(worker.join().is_ok());
    }
}
