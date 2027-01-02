use alloc::string::String;
use alloc::vec::Vec;

use choscormobile_script::heap::{ObjectRef, Value};
use choscormobile_script::{Call, Done, Engine, Native, method};

use super::classes::Sort;
use super::collections::{self, Filter};
use super::{
    Key, bool_argument, create, customs, document, fail, inside, maybe_string, maybe_wrap,
    node_argument, node_or_null, observers, option, same_object, set_inside, shadows, stage,
    string, text_argument, text_of, this_held, this_node, world, wrap, wrapped,
};
use crate::dom::{Content, Document, NodeId};

pub static NODE: &[Native] = &[
    method("get nodeType", 0, |e, c| {
        let id = this_node(e, c)?;
        Ok(Value::Number(kind_of(document(e), id).into()))
    }),
    method("get nodeName", 0, |e, c| {
        let id = this_node(e, c)?;
        let name = name_of(document(e), id);
        Ok(string(e, &name))
    }),
    method("get nodeValue", 0, |e, c| {
        let id = this_node(e, c)?;
        let text = super::text::data_of(document(e), id).map(String::from);
        Ok(maybe_string(e, text.as_deref()))
    }),
    method("set nodeValue", 1, |e, c| {
        let id = this_node(e, c)?;
        let value = e.argument(c, 0);
        let text = if value.is_nothing() {
            String::new()
        } else {
            text_of(e, value)?
        };
        super::text::replace(e, id, &text);
        Ok(Value::Undefined)
    }),
    method("get textContent", 0, |e, c| {
        let id = this_node(e, c)?;
        let document = document(e);
        let text = match document.node(id).content {
            Content::Document | Content::Doctype { .. } => return Ok(Value::Null),
            Content::Element(_) | Content::Fragment => document.text(id),
            _ => String::from(super::text::data_of(document, id).unwrap_or_default()),
        };
        Ok(string(e, &text))
    }),
    method("set textContent", 1, |e, c| {
        let id = this_node(e, c)?;
        let value = e.argument(c, 0);
        let text = if value.is_nothing() {
            String::new()
        } else {
            text_of(e, value)?
        };
        match document(e).node(id).content {
            Content::Document | Content::Doctype { .. } => {}
            Content::Element(_) | Content::Fragment => replace_with_text(e, id, &text)?,
            _ => super::text::replace(e, id, &text),
        }
        Ok(Value::Undefined)
    }),
    method("get parentNode", 0, |e, c| {
        let id = this_node(e, c)?;
        let parent = document(e).parent(id);
        Ok(maybe_wrap(e, parent))
    }),
    method("get parentElement", 0, |e, c| {
        let id = this_node(e, c)?;
        let document = document(e);
        let parent = document
            .parent(id)
            .filter(|parent| document.element(*parent).is_some());
        Ok(maybe_wrap(e, parent))
    }),
    method("get firstChild", 0, |e, c| {
        near(e, c, |d, id| d.node(id).first)
    }),
    method("get lastChild", 0, |e, c| {
        near(e, c, |d, id| d.node(id).last)
    }),
    method("get nextSibling", 0, |e, c| {
        near(e, c, |d, id| d.node(id).next)
    }),
    method("get previousSibling", 0, |e, c| {
        near(e, c, |d, id| d.node(id).previous)
    }),
    method("get childNodes", 0, |e, c| {
        let id = this_node(e, c)?;
        let Value::Object(own) = c.this else {
            return Ok(Value::Null);
        };
        Ok(same_object(e, own, Key::ChildNodes, |e| {
            collections::live(e, Sort::NodeList, id, Filter::Nodes, "")
        }))
    }),
    method("get isConnected", 0, |e, c| {
        let id = this_node(e, c)?;
        Ok(Value::Bool(is_connected(document(e), id)))
    }),
    method("get ownerDocument", 0, |e, c| {
        let id = this_node(e, c)?;
        let root = document_of(document(e), id);
        Ok(if root == id {
            Value::Null
        } else {
            wrap(e, root)
        })
    }),
    method("get baseURI", 0, |e, c| {
        this_node(e, c)?;
        let address = super::page(e).address.clone();
        Ok(string(e, &address))
    }),
    method("getRootNode", 0, |e, c| {
        let id = this_node(e, c)?;
        let options = e.argument(c, 0);
        let is_deep = option(e, options, "composed")?;
        let root = if e.is_true(is_deep) {
            document(e).top_of(id)
        } else {
            document(e).root_of(id)
        };
        Ok(wrap(e, root))
    }),
    method("hasChildNodes", 0, |e, c| {
        let id = this_node(e, c)?;
        Ok(Value::Bool(document(e).node(id).first.is_some()))
    }),
    method("appendChild", 1, |e, c| {
        let (parent, child) = (this_node(e, c)?, node_argument(e, c, 0)?);
        add(e, parent, child, None)?;
        Ok(e.argument(c, 0))
    }),
    method("insertBefore", 2, |e, c| {
        let (parent, child) = (this_node(e, c)?, node_argument(e, c, 0)?);
        if c.count < 2 {
            return Err(e.wrong("2 arguments required, but only 1 present"));
        }
        let before = node_or_null(e, c, 1)?;
        add(e, parent, child, before)?;
        Ok(e.argument(c, 0))
    }),
    method("removeChild", 1, |e, c| {
        let (parent, child) = (this_node(e, c)?, node_argument(e, c, 0)?);
        if document(e).parent(child) != Some(parent) {
            return Err(fail(
                e,
                "NotFoundError",
                "The node is not a child of this node",
            ));
        }
        remove(e, child);
        Ok(e.argument(c, 0))
    }),
    method("replaceChild", 2, |e, c| {
        let (parent, new) = (this_node(e, c)?, node_argument(e, c, 0)?);
        let old = node_argument(e, c, 1)?;
        replace(e, parent, new, old)?;
        Ok(e.argument(c, 1))
    }),
    method("cloneNode", 0, |e, c| {
        let id = this_node(e, c)?;
        let held = document(e);
        let root = held.root_of(id);
        if held.shadows.contains_key(&id) {
            let text = "A shadow root can't be copied";
            return Err(fail(e, "NotSupportedError", text));
        }
        let is_asleep = root != Document::ROOT && held.is_contents(root);
        world(e).customs.is_asleep = is_asleep;
        let copy = copy(e, id, bool_argument(e, c, 0));
        world(e).customs.is_asleep = false;
        Ok(wrap(e, copy))
    }),
    method("contains", 1, |e, c| {
        let (id, other) = (this_node(e, c)?, node_or_null(e, c, 0)?);
        let is_within = other.is_some_and(|other| document(e).is_within(other, id));
        Ok(Value::Bool(is_within))
    }),
    method("isSameNode", 1, |e, c| {
        Ok(Value::Bool(e.argument(c, 0) == c.this))
    }),
    method("isEqualNode", 1, |e, c| {
        let (id, other) = (this_node(e, c)?, node_or_null(e, c, 0)?);
        let is_equal = other.is_some_and(|other| are_equal(document(e), id, other));
        Ok(Value::Bool(is_equal))
    }),
    method("compareDocumentPosition", 1, |e, c| {
        let (id, other) = (this_node(e, c)?, node_argument(e, c, 0)?);
        Ok(Value::Number(position(document(e), id, other).into()))
    }),
    method("normalize", 0, |e, c| {
        let id = this_node(e, c)?;
        normalize(e, id);
        Ok(Value::Undefined)
    }),
    method("lookupNamespaceURI", 1, |e, c| {
        let id = this_node(e, c)?;
        let prefix = e.argument(c, 0);
        let space = if prefix.is_nothing() || prefix == string(e, "") {
            space_of(document(e), id)
        } else {
            None
        };
        Ok(maybe_string(e, space))
    }),
    method("isDefaultNamespace", 1, |e, c| {
        let id = this_node(e, c)?;
        let given = e.argument(c, 0);
        let given = if given.is_nothing() {
            None
        } else {
            Some(text_of(e, given)?).filter(|text| !text.is_empty())
        };
        Ok(Value::Bool(space_of(document(e), id) == given.as_deref()))
    }),
    method("lookupPrefix", 1, |_, _| Ok(Value::Null)),
];

pub static PARENT: &[Native] = &[
    method("get children", 0, |e, c| {
        let id = this_node(e, c)?;
        let Value::Object(own) = c.this else {
            return Ok(Value::Null);
        };
        Ok(same_object(e, own, Key::Children, |e| {
            collections::live(e, Sort::HTMLCollection, id, Filter::Children, "")
        }))
    }),
    method("get firstElementChild", 0, |e, c| {
        near(e, c, |d, id| {
            d.children(id).find(|child| d.element(*child).is_some())
        })
    }),
    method("get lastElementChild", 0, |e, c| {
        near(e, c, |d, id| {
            core::iter::successors(d.node(id).last, |at| d.node(*at).previous)
                .find(|child| d.element(*child).is_some())
        })
    }),
    method("get childElementCount", 0, |e, c| {
        let id = this_node(e, c)?;
        let document = document(e);
        let children = document.children(id);
        let found = children.filter(|child| document.element(*child).is_some());
        Ok(super::count(found.count()))
    }),
    method("append", 0, |e, c| {
        let id = this_node(e, c)?;
        let node = from_arguments(e, c)?;
        add(e, id, node, None)?;
        Ok(Value::Undefined)
    }),
    method("prepend", 0, |e, c| {
        let id = this_node(e, c)?;
        let node = from_arguments(e, c)?;
        let first = document(e).node(id).first;
        add(e, id, node, first)?;
        Ok(Value::Undefined)
    }),
    method("replaceChildren", 0, |e, c| {
        let id = this_node(e, c)?;
        let node = from_arguments(e, c)?;
        check(e, id, node, None)?;
        clear(e, id);
        add(e, id, node, None)?;
        Ok(Value::Undefined)
    }),
    method("querySelector", 1, |e, c| {
        let id = this_node(e, c)?;
        let text = text_argument(e, c, 0)?;
        let found = super::elements::select(e, id, &text, true)?;
        Ok(maybe_wrap(e, found.first().copied()))
    }),
    method("querySelectorAll", 1, |e, c| {
        let id = this_node(e, c)?;
        let text = text_argument(e, c, 0)?;
        let found = super::elements::select(e, id, &text, false)?;
        Ok(collections::fixed(e, &found))
    }),
];

pub static CHILD: &[Native] = &[
    method("remove", 0, |e, c| {
        let id = this_node(e, c)?;
        remove(e, id);
        Ok(Value::Undefined)
    }),
    method("before", 0, |e, c| beside(e, c, true)),
    method("after", 0, |e, c| beside(e, c, false)),
    method("replaceWith", 0, |e, c| {
        let id = this_node(e, c)?;
        let Some(parent) = document(e).parent(id) else {
            return Ok(Value::Undefined);
        };
        let next = free_neighbor(e, c, id, false);
        let node = from_arguments(e, c)?;
        if document(e).parent(id) == Some(parent) {
            replace(e, parent, node, id)?;
        } else {
            add(e, parent, node, next)?;
        }
        Ok(Value::Undefined)
    }),
    method("get nextElementSibling", 0, |e, c| {
        near(e, c, |d, id| {
            core::iter::successors(d.node(id).next, |at| d.node(*at).next)
                .find(|at| d.element(*at).is_some())
        })
    }),
    method("get previousElementSibling", 0, |e, c| {
        near(e, c, |d, id| {
            core::iter::successors(d.node(id).previous, |at| d.node(*at).previous)
                .find(|at| d.element(*at).is_some())
        })
    }),
];

pub static DOCTYPE: &[Native] = &[
    method("get name", 0, |e, c| doctype(e, c, 0)),
    method("get publicId", 0, |e, c| doctype(e, c, 1)),
    method("get systemId", 0, |e, c| doctype(e, c, 2)),
];

pub static ITERATOR: &[Native] = &[
    method("get root", 0, |e, c| walk_part(e, c, Sort::NodeIterator, 0)),
    method("get whatToShow", 0, |e, c| {
        walk_part(e, c, Sort::NodeIterator, 1)
    }),
    method("get filter", 0, |e, c| {
        walk_part(e, c, Sort::NodeIterator, 2)
    }),
    method("get referenceNode", 0, |e, c| {
        walk_part(e, c, Sort::NodeIterator, 3)
    }),
    method("get pointerBeforeReferenceNode", 0, |e, c| {
        walk_part(e, c, Sort::NodeIterator, 4)
    }),
    method("nextNode", 0, |e, c| iterate(e, c, true)),
    method("previousNode", 0, |e, c| iterate(e, c, false)),
    method("detach", 0, |_, _| Ok(Value::Undefined)),
];

pub static WALKER: &[Native] = &[
    method("get root", 0, |e, c| walk_part(e, c, Sort::TreeWalker, 0)),
    method("get whatToShow", 0, |e, c| {
        walk_part(e, c, Sort::TreeWalker, 1)
    }),
    method("get filter", 0, |e, c| walk_part(e, c, Sort::TreeWalker, 2)),
    method("get currentNode", 0, |e, c| {
        walk_part(e, c, Sort::TreeWalker, 3)
    }),
    method("set currentNode", 1, |e, c| {
        let walker = this_held(e, c, Sort::TreeWalker)?;
        node_argument(e, c, 0)?;
        let node = e.argument(c, 0);
        set_inside(e, walker, 3, node);
        Ok(Value::Undefined)
    }),
    method("parentNode", 0, |e, c| {
        let (walker, root, mut at) = walking(e, c)?;
        while at != root {
            let Some(parent) = document(e).parent(at) else {
                break;
            };
            at = parent;
            if judge(e, walker, at)? == ACCEPT {
                return stand(e, walker, at);
            }
        }
        Ok(Value::Null)
    }),
    method("firstChild", 0, |e, c| walk_children(e, c, true)),
    method("lastChild", 0, |e, c| walk_children(e, c, false)),
    method("nextSibling", 0, |e, c| walk_siblings(e, c, true)),
    method("previousSibling", 0, |e, c| walk_siblings(e, c, false)),
    method("nextNode", 0, |e, c| {
        let (walker, root, mut at) = walking(e, c)?;
        let mut verdict = ACCEPT;
        loop {
            e.count_step()?;
            let document = document(e);
            let inner = document.node(at).first.filter(|_| verdict != REJECT);
            let next = inner.or_else(|| {
                document
                    .up(at)
                    .take_while(|at| *at != root)
                    .find_map(|at| document.node(at).next)
            });
            let Some(next) = next else {
                return Ok(Value::Null);
            };
            at = next;
            verdict = judge(e, walker, at)?;
            if verdict == ACCEPT {
                return stand(e, walker, at);
            }
        }
    }),
    method("previousNode", 0, |e, c| {
        let (walker, root, mut at) = walking(e, c)?;
        while at != root {
            e.count_step()?;
            let mut sibling = document(e).node(at).previous;
            while let Some(found) = sibling {
                at = found;
                let mut verdict = judge(e, walker, at)?;
                while verdict != REJECT
                    && let Some(last) = document(e).node(at).last
                {
                    at = last;
                    verdict = judge(e, walker, at)?;
                }
                if verdict == ACCEPT {
                    return stand(e, walker, at);
                }
                sibling = document(e).node(at).previous;
            }
            let Some(parent) = document(e).parent(at) else {
                break;
            };
            at = parent;
            if judge(e, walker, at)? == ACCEPT {
                return stand(e, walker, at);
            }
        }
        Ok(Value::Null)
    }),
];

const DEEPEST: usize = 512;
const ACCEPT: u32 = 1;
const REJECT: u32 = 2;
const SKIP: u32 = 3;

fn walk_part(engine: &mut Engine, call: &Call, sort: Sort, place: usize) -> Done<Value> {
    let walker = this_held(engine, call, sort)?;
    Ok(inside(engine, walker, place))
}

fn walking(engine: &mut Engine, call: &Call) -> Done<(ObjectRef, NodeId, NodeId)> {
    let walker = this_held(engine, call, Sort::TreeWalker)?;
    let at =
        |place: usize| wrapped(engine, inside(engine, walker, place)).unwrap_or(Document::ROOT);
    Ok((walker, at(0), at(3)))
}

#[expect(clippy::unnecessary_wraps)]
fn stand(engine: &mut Engine, walker: ObjectRef, at: NodeId) -> Done<Value> {
    let node = wrap(engine, at);
    set_inside(engine, walker, 3, node);
    Ok(node)
}

fn judge(engine: &mut Engine, walker: ObjectRef, id: NodeId) -> Done<u32> {
    if inside(engine, walker, 5) == Value::Bool(true) {
        return Err(fail(
            engine,
            "InvalidStateError",
            "The filter is already running",
        ));
    }
    let shown = inside(engine, walker, 1);
    let shown = choscormobile_script::numbers::to_u32(engine.to_number(shown)?);
    if shown >> (kind_of(document(engine), id) - 1) & 1 == 0 {
        return Ok(SKIP);
    }
    let filter = inside(engine, walker, 2);
    if filter == Value::Null {
        return Ok(ACCEPT);
    }
    let node = wrap(engine, id);
    set_inside(engine, walker, 5, Value::Bool(true));
    let result = if engine.is_callable(filter) {
        engine.call(filter, Value::Undefined, &[node])
    } else {
        engine.invoke(filter, "acceptNode", &[node])
    };
    set_inside(engine, walker, 5, Value::Bool(false));
    let verdict = engine.to_number(result?)?;
    Ok(match choscormobile_script::numbers::to_u32(verdict) {
        verdict @ (ACCEPT | REJECT) => verdict,
        _ => SKIP,
    })
}

fn walk_children(engine: &mut Engine, call: &Call, is_first: bool) -> Done<Value> {
    let (walker, _, start) = walking(engine, call)?;
    let end = |document: &Document, id: NodeId| {
        let node = document.node(id);
        if is_first { node.first } else { node.last }
    };
    let side = |document: &Document, id: NodeId| {
        let node = document.node(id);
        if is_first { node.next } else { node.previous }
    };
    let mut next = end(document(engine), start);
    while let Some(at) = next {
        engine.count_step()?;
        let verdict = judge(engine, walker, at)?;
        if verdict == ACCEPT {
            return stand(engine, walker, at);
        }
        let document = document(engine);
        next = end(document, at).filter(|_| verdict == SKIP).or_else(|| {
            let mut up = document.up(at).take_while(|at| *at != start);
            up.find_map(|at| side(document, at))
        });
    }
    Ok(Value::Null)
}

fn walk_siblings(engine: &mut Engine, call: &Call, is_next: bool) -> Done<Value> {
    let (walker, root, mut at) = walking(engine, call)?;
    if at == root {
        return Ok(Value::Null);
    }
    loop {
        let side = |document: &Document, id: NodeId| {
            let node = document.node(id);
            if is_next { node.next } else { node.previous }
        };
        let mut sibling = side(document(engine), at);
        while let Some(found) = sibling {
            engine.count_step()?;
            at = found;
            let verdict = judge(engine, walker, at)?;
            if verdict == ACCEPT {
                return stand(engine, walker, at);
            }
            let node = document(engine).node(at);
            let inner = if is_next { node.first } else { node.last };
            sibling = inner
                .filter(|_| verdict != REJECT)
                .or_else(|| side(document(engine), at));
        }
        let Some(parent) = document(engine).parent(at).filter(|parent| *parent != root) else {
            return Ok(Value::Null);
        };
        at = parent;
        if judge(engine, walker, at)? == ACCEPT {
            return Ok(Value::Null);
        }
    }
}

fn iterate(engine: &mut Engine, call: &Call, is_next: bool) -> Done<Value> {
    let walker = this_held(engine, call, Sort::NodeIterator)?;
    let root = wrapped(engine, inside(engine, walker, 0)).unwrap_or(Document::ROOT);
    let mut at = wrapped(engine, inside(engine, walker, 3)).unwrap_or(root);
    let mut is_before = inside(engine, walker, 4) == Value::Bool(true);
    loop {
        engine.count_step()?;
        if is_before == is_next {
            is_before = !is_before;
        } else {
            let document = document(engine);
            let next = if is_next {
                document.following(at, root)
            } else if at == root {
                None
            } else {
                document.node(at).previous.map_or_else(
                    || document.parent(at),
                    |previous| {
                        core::iter::successors(Some(previous), |at| document.node(*at).last).last()
                    },
                )
            };
            let Some(next) = next else {
                return Ok(Value::Null);
            };
            at = next;
        }
        if judge(engine, walker, at)? == ACCEPT {
            let node = wrap(engine, at);
            set_inside(engine, walker, 3, node);
            set_inside(engine, walker, 4, Value::Bool(is_before));
            return Ok(node);
        }
    }
}

fn doctype(engine: &mut Engine, call: &Call, part: u8) -> Done<Value> {
    let id = this_node(engine, call)?;
    let text = match &document(engine).node(id).content {
        Content::Doctype {
            name,
            public,
            system,
        } => match part {
            0 => name.clone(),
            1 => public.clone(),
            _ => system.clone(),
        },
        _ => String::new(),
    };
    Ok(string(engine, &text))
}

pub fn near(
    engine: &mut Engine,
    call: &Call,
    find: impl FnOnce(&Document, NodeId) -> Option<NodeId>,
) -> Done<Value> {
    let id = this_node(engine, call)?;
    let found = find(document(engine), id);
    Ok(maybe_wrap(engine, found))
}

pub fn kind_of(document: &Document, id: NodeId) -> u32 {
    match document.node(id).content {
        Content::Element(_) => 1,
        Content::Text(_) => 3,
        Content::Instruction { .. } => 7,
        Content::Comment(_) => 8,
        Content::Document => 9,
        Content::Doctype { .. } => 10,
        Content::Fragment => 11,
    }
}

pub fn name_of(document: &Document, id: NodeId) -> String {
    use crate::dom::Space;
    match &document.node(id).content {
        Content::Element(element) if element.space == Space::Html => {
            element.name.to_ascii_uppercase()
        }
        Content::Element(element) => String::from(&*element.name),
        Content::Text(_) => "#text".into(),
        Content::Instruction { target, .. } => target.clone(),
        Content::Comment(_) => "#comment".into(),
        Content::Document => "#document".into(),
        Content::Doctype { name, .. } => name.clone(),
        Content::Fragment => "#document-fragment".into(),
    }
}

fn space_of(document: &Document, id: NodeId) -> Option<&'static str> {
    let element = match document.node(id).content {
        Content::Element(_) => Some(id),
        Content::Document => document
            .children(id)
            .find(|child| document.element(*child).is_some()),
        Content::Fragment | Content::Doctype { .. } => None,
        _ => document.parent(id),
    };
    Some(super::elements::address_of(
        document.element(element?)?.space,
    ))
}

fn base_moved(engine: &mut Engine, nodes: &[NodeId]) {
    let document = document(engine);
    let is_base = |id: &NodeId| document.element(*id).is_some_and(|it| it.is("base"));
    if nodes.iter().any(is_base) {
        super::page(engine).rebase();
    }
}

pub fn is_connected(document: &Document, id: NodeId) -> bool {
    document.top_of(id) == Document::ROOT
}

pub fn document_of(document: &Document, id: NodeId) -> NodeId {
    let root = document.top_of(id);
    if matches!(document.node(root).content, Content::Document) {
        root
    } else {
        Document::ROOT
    }
}

fn from_arguments(engine: &mut Engine, call: &Call) -> Done<NodeId> {
    let values = engine.arguments(call, 0);
    let mut nodes = Vec::new();
    for value in values {
        let id = if let Some(id) = wrapped(engine, value) {
            id
        } else {
            let text = text_of(engine, value)?;
            create(engine, Content::Text(text))
        };
        nodes.push(id);
    }
    if let [only] = nodes[..] {
        return Ok(only);
    }
    let fragment = create(engine, Content::Fragment);
    for id in nodes {
        add(engine, fragment, id, None)?;
    }
    Ok(fragment)
}

fn free_neighbor(engine: &mut Engine, call: &Call, id: NodeId, is_before: bool) -> Option<NodeId> {
    let given: Vec<NodeId> = engine
        .arguments(call, 0)
        .iter()
        .filter_map(|value| wrapped(engine, *value))
        .collect();
    let document = document(engine);
    let step = |id: NodeId| {
        let node = document.node(id);
        if is_before { node.previous } else { node.next }
    };
    core::iter::successors(step(id), |at| step(*at)).find(|at| !given.contains(at))
}

fn beside(engine: &mut Engine, call: &Call, is_before: bool) -> Done<Value> {
    let id = this_node(engine, call)?;
    let Some(parent) = document(engine).parent(id) else {
        return Ok(Value::Undefined);
    };
    let neighbor = free_neighbor(engine, call, id, is_before);
    let node = from_arguments(engine, call)?;
    let before = if is_before {
        let document = document(engine);
        neighbor.map_or_else(
            || document.node(parent).first,
            |neighbor| document.node(neighbor).next,
        )
    } else {
        neighbor
    };
    add(engine, parent, node, before)?;
    Ok(Value::Undefined)
}

pub fn check(
    engine: &mut Engine,
    parent: NodeId,
    child: NodeId,
    before: Option<NodeId>,
) -> Done<()> {
    let document = document(engine);
    let problem = |text: &str| Some(("HierarchyRequestError", String::from(text)));
    let node = document.node(child);
    let found = if !matches!(
        document.node(parent).content,
        Content::Document | Content::Fragment | Content::Element(_)
    ) || document.is_deep_within(parent, child)
    {
        problem("The new child contains the parent, or the parent can't have children")
    } else if before.is_some_and(|before| document.parent(before) != Some(parent)) {
        Some((
            "NotFoundError",
            "The node to insert before is not a child of this node".into(),
        ))
    } else {
        let is_document = matches!(document.node(parent).content, Content::Document);
        match &node.content {
            Content::Document => problem("A document can't be a child"),
            Content::Text(_) if is_document => problem("A document can't hold text"),
            Content::Doctype { .. } if !is_document => {
                problem("Only a document can hold a doctype")
            }
            _ if is_document => {
                let is_element = |id: &NodeId| document.element(*id).is_some();
                let new: Vec<NodeId> = match node.content {
                    Content::Fragment => document.children(child).collect(),
                    _ => Vec::from([child]),
                };
                let elements = new.iter().filter(|id| is_element(id)).count();
                let has_text = new
                    .iter()
                    .any(|id| matches!(document.node(*id).content, Content::Text(_)));
                let known = document
                    .children(parent)
                    .filter(|id| *id != child && is_element(id))
                    .count();
                let is_doctype = matches!(node.content, Content::Doctype { .. });
                let has_doctype = is_doctype
                    && document.children(parent).any(|id| {
                        id != child && matches!(document.node(id).content, Content::Doctype { .. })
                    });
                let is_late = is_doctype
                    && document
                        .children(parent)
                        .take_while(|id| Some(*id) != before)
                        .any(|id| is_element(&id));
                let is_early = elements > 0
                    && before.is_some_and(|before| {
                        core::iter::successors(Some(before), |at| document.node(*at).next)
                            .any(|id| matches!(document.node(id).content, Content::Doctype { .. }))
                    });
                if has_text
                    || elements + known > 1 && elements > 0
                    || has_doctype
                    || is_late
                    || is_early
                {
                    problem("The document can't hold this here")
                } else {
                    None
                }
            }
            _ => None,
        }
    };
    if let Some((name, text)) = found {
        return Err(fail(engine, name, &text));
    }
    let depth = document.up(parent).count() + height(document, child);
    if depth > DEEPEST {
        return Err(fail(
            engine,
            "HierarchyRequestError",
            "The tree is too deep",
        ));
    }
    Ok(())
}

fn height(document: &Document, id: NodeId) -> usize {
    let (mut at, mut depth, mut most) = (id, 1, 1);
    loop {
        let node = document.node(at);
        if let Some(first) = node.first {
            at = first;
            depth += 1;
            most = most.max(depth);
            continue;
        }
        loop {
            if at == id {
                return most;
            }
            let node = document.node(at);
            if let Some(next) = node.next {
                at = next;
                break;
            }
            let Some(parent) = node.parent else {
                return most;
            };
            at = parent;
            depth -= 1;
        }
    }
}

pub fn add(engine: &mut Engine, parent: NodeId, child: NodeId, before: Option<NodeId>) -> Done<()> {
    check(engine, parent, child, before)?;
    put(engine, parent, child, before)
}

pub fn put(engine: &mut Engine, parent: NodeId, child: NodeId, before: Option<NodeId>) -> Done<()> {
    let before = if before == Some(child) {
        document(engine).node(child).next
    } else {
        before
    };
    let homes = [child, parent].map(|id| document_of(document(engine), id));
    let is_fragment = matches!(document(engine).node(child).content, Content::Fragment);
    let new: Vec<NodeId> = if is_fragment {
        let children: Vec<NodeId> = document(engine).children(child).collect();
        if !children.is_empty() {
            observers::children(engine, child, &[], &children, (None, None));
        }
        children
    } else {
        remove(engine, child);
        Vec::from([child])
    };
    customs::adopted(engine, &new, homes);
    let document = document(engine);
    let previous = match before {
        Some(before) => document.node(before).previous,
        None => document.node(parent).last,
    };
    for id in &new {
        document.insert(parent, *id, before);
    }
    if new.is_empty() {
        return Ok(());
    }
    base_moved(engine, &new);
    shadows::shifted(engine, parent, &new);
    observers::children(engine, parent, &new, &[], (previous, before));
    stage::added(engine, parent, &new)
}

pub fn remove(engine: &mut Engine, id: NodeId) {
    let document = document(engine);
    let node = document.node(id);
    let (previous, next) = (node.previous, node.next);
    let Some(parent) = node.parent else {
        return;
    };
    let was_connected = is_connected(document, id);
    document.detach(id);
    if was_connected {
        customs::left(engine, &[id]);
    }
    base_moved(engine, &[id]);
    shadows::shifted(engine, parent, &[id]);
    observers::children(engine, parent, &[], &[id], (previous, next));
    let world = world(engine);
    let situation = &mut world.page.situation;
    if let Some(focused) = situation.focused
        && !is_connected(&world.page.document, focused)
    {
        situation.focused = None;
        world.actions.push(super::Action::Blur);
    }
}

pub fn clear(engine: &mut Engine, id: NodeId) {
    let children: Vec<NodeId> = document(engine).children(id).collect();
    if children.is_empty() {
        return;
    }
    let was_connected = is_connected(document(engine), id);
    for child in &children {
        document(engine).detach(*child);
    }
    if was_connected {
        customs::left(engine, &children);
    }
    base_moved(engine, &children);
    shadows::shifted(engine, id, &children);
    observers::children(engine, id, &[], &children, (None, None));
}

pub fn replace_with_text(engine: &mut Engine, id: NodeId, text: &str) -> Done<()> {
    clear(engine, id);
    if text.is_empty() {
        return Ok(());
    }
    let node = create(engine, Content::Text(text.into()));
    put(engine, id, node, None)
}

fn replace(engine: &mut Engine, parent: NodeId, new: NodeId, old: NodeId) -> Done<()> {
    let document = document(engine);
    if document.parent(old) != Some(parent) {
        let is_wrong = !matches!(
            document.node(parent).content,
            Content::Document | Content::Fragment | Content::Element(_)
        ) || document.is_deep_within(parent, new);
        let name = if is_wrong {
            "HierarchyRequestError"
        } else {
            "NotFoundError"
        };
        return Err(fail(
            engine,
            name,
            "The node to replace is not a child of this node",
        ));
    }
    let next = document.node(old).next;
    document.detach(old);
    let checked = check(engine, parent, new, next);
    super::document(engine).insert(parent, old, next);
    checked?;
    if new == old {
        return Ok(());
    }
    let next = if next == Some(new) {
        super::document(engine).node(new).next
    } else {
        next
    };
    remove(engine, old);
    put(engine, parent, new, next)
}

pub fn copy(engine: &mut Engine, id: NodeId, is_deep: bool) -> NodeId {
    let world = world(engine);
    let document = &mut world.page.document;
    let mut content = document.node(id).content.clone();
    let (contents, shadow) = match &mut content {
        Content::Element(element) => (element.contents.take(), element.shadow.take()),
        _ => (None, None),
    };
    let shadow = shadow.and_then(|root| {
        let shadow = document.shadows.get(&root);
        let shadow = shadow.filter(|shadow| shadow.is_clonable);
        Some((root, shadow?.clone()))
    });
    let new = create(engine, content);
    let world = super::world(engine);
    let situation = &mut world.page.situation;
    if let Some(value) = situation.values.get(&id).cloned() {
        situation.values.insert(new, value);
    }
    if let Some(is_checked) = situation.checked.get(&id).copied() {
        situation.checked.insert(new, is_checked);
    }
    if world.done_scripts.contains(&id) {
        world.done_scripts.insert(new);
    }
    if let Some(contents) = contents {
        let inner = if is_deep {
            copy(engine, contents, true)
        } else {
            create(engine, Content::Fragment)
        };
        if let Some(element) = super::document(engine).element_mut(new) {
            element.contents = Some(inner);
        }
    }
    if let Some((root, mut shadow)) = shadow {
        shadow.host = new;
        shadow.chosen.clear();
        if let Some(to) = super::document(engine).attach(shadow) {
            copy_children(engine, root, to);
        }
    }
    customs::copied(engine, id, new);
    if is_deep {
        copy_children(engine, id, new);
    }
    new
}

fn copy_children(engine: &mut Engine, from: NodeId, to: NodeId) {
    let children: Vec<NodeId> = document(engine).children(from).collect();
    for child in children {
        let child = copy(engine, child, true);
        document(engine).append(to, child);
    }
}

fn are_equal(document: &Document, one: NodeId, two: NodeId) -> bool {
    let is_same = match (&document.node(one).content, &document.node(two).content) {
        (Content::Element(one), Content::Element(two)) => {
            one.space == two.space
                && one.name == two.name
                && one.attributes.len() == two.attributes.len()
                && one
                    .attributes
                    .iter()
                    .all(|attribute| two.attributes.contains(attribute))
        }
        (Content::Text(one), Content::Text(two))
        | (Content::Comment(one), Content::Comment(two)) => one == two,
        (
            Content::Doctype {
                name,
                public,
                system,
            },
            Content::Doctype {
                name: other,
                public: other_public,
                system: other_system,
            },
        ) => name == other && public == other_public && system == other_system,
        (
            Content::Instruction { target, data },
            Content::Instruction {
                target: other,
                data: other_data,
            },
        ) => target == other && data == other_data,
        (Content::Document, Content::Document) | (Content::Fragment, Content::Fragment) => true,
        _ => false,
    };
    let (mut first, mut second) = (document.children(one), document.children(two));
    is_same
        && loop {
            match (first.next(), second.next()) {
                (None, None) => break true,
                (Some(one), Some(two)) if are_equal(document, one, two) => {}
                _ => break false,
            }
        }
}

pub fn order(document: &Document, one: NodeId, two: NodeId) -> core::cmp::Ordering {
    use core::cmp::Ordering;
    let chain = |id: NodeId| {
        let mut chain: Vec<NodeId> = document.up(id).collect();
        chain.reverse();
        chain
    };
    let (first, second) = (chain(one), chain(two));
    let shared = first
        .iter()
        .zip(&second)
        .take_while(|(one, two)| one == two)
        .count();
    match (first.get(shared), second.get(shared)) {
        (None, None) => Ordering::Equal,
        (None, _) => Ordering::Less,
        (_, None) => Ordering::Greater,
        (Some(one), Some(two)) => {
            let mut after = core::iter::successors(Some(*one), |at| document.node(*at).next);
            if after.any(|at| at == *two) {
                Ordering::Less
            } else {
                Ordering::Greater
            }
        }
    }
}

fn position(document: &Document, id: NodeId, other: NodeId) -> u32 {
    if id == other {
        return 0;
    }
    if document.root_of(id) != document.root_of(other) {
        return 1 | 32 | if id.number() < other.number() { 4 } else { 2 };
    }
    if document.is_within(id, other) {
        return 8 | 2;
    }
    if document.is_within(other, id) {
        return 16 | 4;
    }
    if order(document, id, other).is_lt() {
        4
    } else {
        2
    }
}

fn normalize(engine: &mut Engine, within: NodeId) {
    let ids: Vec<NodeId> = document(engine).descendants(within).collect();
    for id in ids {
        let document = document(engine);
        let Content::Text(text) = &document.node(id).content else {
            continue;
        };
        if document.parent(id).is_none() {
            continue;
        }
        if text.is_empty() {
            remove(engine, id);
            continue;
        }
        let mut whole = text.clone();
        let mut more = Vec::new();
        let mut next = document.node(id).next;
        while let Some(at) = next
            && let Content::Text(text) = &document.node(at).content
        {
            whole.push_str(text);
            more.push(at);
            next = document.node(at).next;
        }
        if more.is_empty() {
            continue;
        }
        super::text::replace(engine, id, &whole);
        for id in more {
            remove(engine, id);
        }
    }
}
