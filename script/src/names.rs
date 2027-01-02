use crate::atoms::{Atom, Atoms};

macro_rules! names {
    ($($name:ident $text:literal,)*) => {
        #[expect(
            non_camel_case_types,
            clippy::upper_case_acronyms)]
        #[derive(Clone, Copy)]
        enum Place { $($name,)* }

        $(pub const $name: Atom = Atom::fixed(Place::$name as u32);)*

        const TEXTS: &[&str] = &[$($text,)*];
    };
}

names! {
    EMPTY "",
    THIS "this",
    ARGUMENTS "arguments",
    NEW_TARGET "new.target",
    HOME "super",
    OWN_FUNCTION "own function",
    ASYNC "async",
    AWAIT "await",
    YIELD "yield",
    LET "let",
    STATIC "static",
    OF "of",
    GET "get",
    SET "set",
    AS "as",
    FROM "from",
    EVAL "eval",
    CONSTRUCTOR "constructor",
    PRIVATE_CONSTRUCTOR "#constructor",
    PROTOTYPE "prototype",
    OWN_PROTO "__proto__",
    NAME "name",
    LENGTH "length",
    TARGET "target",
    META "meta",
    DEFAULT "default",
    USE_STRICT "use strict",
    UNDEFINED "undefined",
    NULL "null",
    TRUE "true",
    FALSE "false",
    NAN "NaN",
    INFINITY "Infinity",
    MINUS_INFINITY "-Infinity",
    MINUS_ZERO "-0",
    CALLEE "callee",
    CALLER "caller",
    MESSAGE "message",
    STACK "stack",
    CAUSE "cause",
    ERRORS "errors",
    VALUE "value",
    DONE "done",
    NEXT "next",
    RETURN "return",
    THROW "throw",
    THEN "then",
    RESOLVE "resolve",
    WRITABLE "writable",
    ENUMERABLE "enumerable",
    CONFIGURABLE "configurable",
    TO_STRING "toString",
    VALUE_OF "valueOf",
    TO_JSON "toJSON",
    INDEX "index",
    INPUT "input",
    GROUPS "groups",
    INDICES "indices",
    LAST_INDEX "lastIndex",
    RAW "raw",
    EXEC "exec",
    FLAGS "flags",
    SOURCE "source",
    GLOBAL_THIS "globalThis",
    OBJECT "object",
    FUNCTION "function",
    STRING "string",
    NUMBER "number",
    BOOLEAN "boolean",
    SYMBOL "symbol",
    BIGINT "bigint",
    ANONYMOUS "anonymous",
    HAS "has",
    ADD "add",
    KEYS "keys",
    SIZE "size",
    JOIN "join",
    PROXY "proxy",
    REVOKE "revoke",
    PROMISE "promise",
    REJECT "reject",
    STATUS "status",
    REASON "reason",
    APPLY "apply",
    CONSTRUCT "construct",
    DEFINE_PROPERTY "defineProperty",
    DELETE_PROPERTY "deleteProperty",
    GET_OWN "getOwnPropertyDescriptor",
    GET_PROTOTYPE "getPrototypeOf",
    SET_PROTOTYPE "setPrototypeOf",
    IS_EXTENSIBLE "isExtensible",
    PREVENT_EXTENSIONS "preventExtensions",
    OWN_KEYS "ownKeys",
    IMPLEMENTS "implements",
    INTERFACE "interface",
    PACKAGE "package",
    PRIVATE "private",
    PROTECTED "protected",
    PUBLIC "public",
    ENUM "enum",
    FIELDS " fields",
    STATICS " statics",
    DOT " ",
    MODULE_DEFAULT "*default*",
    STAR "*",
    ITERATOR_NAME "Symbol.iterator",
    WITH "with",
    TYPE "type",
}

const SYMBOLS: [&str; 13] = [
    "Symbol.iterator",
    "Symbol.asyncIterator",
    "Symbol.hasInstance",
    "Symbol.isConcatSpreadable",
    "Symbol.match",
    "Symbol.matchAll",
    "Symbol.replace",
    "Symbol.search",
    "Symbol.species",
    "Symbol.split",
    "Symbol.toPrimitive",
    "Symbol.toStringTag",
    "Symbol.unscopables",
];

#[expect(clippy::cast_possible_truncation)]
const FIRST_SYMBOL: u32 = TEXTS.len() as u32;

pub const ITERATOR: Atom = Atom::fixed(FIRST_SYMBOL);
pub const ASYNC_ITERATOR: Atom = Atom::fixed(FIRST_SYMBOL + 1);
pub const HAS_INSTANCE: Atom = Atom::fixed(FIRST_SYMBOL + 2);
pub const IS_SPREADABLE: Atom = Atom::fixed(FIRST_SYMBOL + 3);
pub const MATCH: Atom = Atom::fixed(FIRST_SYMBOL + 4);
pub const MATCH_ALL: Atom = Atom::fixed(FIRST_SYMBOL + 5);
pub const REPLACE: Atom = Atom::fixed(FIRST_SYMBOL + 6);
pub const SEARCH: Atom = Atom::fixed(FIRST_SYMBOL + 7);
pub const SPECIES: Atom = Atom::fixed(FIRST_SYMBOL + 8);
pub const SPLIT: Atom = Atom::fixed(FIRST_SYMBOL + 9);
pub const TO_PRIMITIVE: Atom = Atom::fixed(FIRST_SYMBOL + 10);
pub const TO_STRING_TAG: Atom = Atom::fixed(FIRST_SYMBOL + 11);
pub const UNSCOPABLES: Atom = Atom::fixed(FIRST_SYMBOL + 12);

pub fn prepare(atoms: &mut Atoms) {
    for text in TEXTS {
        atoms.intern(text);
    }
    for text in SYMBOLS {
        atoms.symbol(crate::letters::Letters::of(text), false);
    }
}

pub fn well_known() -> impl Iterator<Item = (&'static str, Atom)> {
    let names = SYMBOLS
        .iter()
        .filter_map(|name| name.strip_prefix("Symbol."));
    names.zip((FIRST_SYMBOL..).map(Atom::fixed))
}
