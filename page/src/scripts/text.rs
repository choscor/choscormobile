use alloc::string::String;
use alloc::vec::Vec;

use choscormobile_script::heap::Value;
use choscormobile_script::letters::Letters;
use choscormobile_script::{Call, Done, Engine, Native, method};

use super::{
    create, document, fail, nodes, observers, string, text_argument, text_of, this_node, wrap,
};
use crate::dom::{Content, Document, NodeId};

pub static DATA: &[Native] = &[
    method("get data", 0, |e, c| {
        let id = this_node(e, c)?;
        let text = String::from(data_of(document(e), id).unwrap_or_default());
        Ok(string(e, &text))
    }),
    method("set data", 1, |e, c| {
        let id = this_node(e, c)?;
        let value = e.argument(c, 0);
        let text = if value == Value::Null {
            String::new()
        } else {
            text_of(e, value)?
        };
        replace(e, id, &text);
        Ok(Value::Undefined)
    }),
    method("get length", 0, |e, c| {
        let id = this_node(e, c)?;
        let units = letters(e, id).len();
        Ok(super::count(units))
    }),
    method("substringData", 2, |e, c| {
        let (id, range) = range(e, c, true)?;
        let part = letters(e, id).part(range);
        Ok(e.heap.text(part))
    }),
    method("appendData", 1, |e, c| {
        let id = this_node(e, c)?;
        let more = text_argument(e, c, 0)?;
        let text = letters(e, id).text() + &more;
        replace(e, id, &text);
        Ok(Value::Undefined)
    }),
    method("insertData", 2, |e, c| {
        let (id, range) = range(e, c, false)?;
        let more = text_argument(e, c, 1)?;
        splice(e, id, range.start..range.start, &more);
        Ok(Value::Undefined)
    }),
    method("deleteData", 2, |e, c| {
        let (id, range) = range(e, c, true)?;
        splice(e, id, range, "");
        Ok(Value::Undefined)
    }),
    method("replaceData", 3, |e, c| {
        let (id, range) = range(e, c, true)?;
        let more = text_argument(e, c, 2)?;
        splice(e, id, range, &more);
        Ok(Value::Undefined)
    }),
];

pub static TEXT: &[Native] = &[
    method("splitText", 1, |e, c| {
        let (id, range) = range(e, c, false)?;
        let whole = letters(e, id);
        let rest = whole.part(range.start..whole.len()).text();
        let new = create(e, Content::Text(rest));
        let node = document(e).node(id);
        if let (Some(parent), next) = (node.parent, node.next) {
            nodes::put(e, parent, new, next)?;
        }
        replace(e, id, &whole.part(0..range.start).text());
        Ok(wrap(e, new))
    }),
    method("get wholeText", 0, |e, c| {
        let id = this_node(e, c)?;
        let document = document(e);
        let text = |id: NodeId| match &document.node(id).content {
            Content::Text(text) => Some(text.as_str()),
            _ => None,
        };
        let mut first = id;
        while let Some(previous) = document.node(first).previous
            && text(previous).is_some()
        {
            first = previous;
        }
        let run = core::iter::successors(Some(first), |at| document.node(*at).next);
        let whole: Vec<&str> = run.map_while(text).collect();
        let whole = whole.concat();
        Ok(string(e, &whole))
    }),
];

pub static INSTRUCTION: &[Native] = &[method("get target", 0, |e, c| {
    let id = this_node(e, c)?;
    let name = nodes::name_of(document(e), id);
    Ok(string(e, &name))
})];

pub fn data_of(document: &Document, id: NodeId) -> Option<&str> {
    match &document.node(id).content {
        Content::Text(text) | Content::Comment(text) => Some(text),
        Content::Instruction { data, .. } => Some(data),
        _ => None,
    }
}

fn letters(engine: &mut Engine, id: NodeId) -> Letters {
    Letters::of(data_of(document(engine), id).unwrap_or_default())
}

pub fn replace(engine: &mut Engine, id: NodeId, new: &str) {
    let old = data_of(document(engine), id).map(String::from);
    let Some(old) = old else {
        return;
    };
    engine.heap.count(new.len());
    match document(engine).content_mut(id) {
        Content::Text(text) | Content::Comment(text) => *text = new.into(),
        Content::Instruction { data, .. } => *data = new.into(),
        _ => {}
    }
    observers::data(engine, id, &old);
}

fn splice(engine: &mut Engine, id: NodeId, range: core::ops::Range<usize>, new: &str) {
    let whole = letters(engine, id);
    let before = whole.part(0..range.start).text();
    let after = whole.part(range.end..whole.len()).text();
    replace(engine, id, &(before + new + &after));
}

fn range(
    engine: &mut Engine,
    call: &Call,
    has_length: bool,
) -> Done<(NodeId, core::ops::Range<usize>)> {
    let id = this_node(engine, call)?;
    if call.count <= usize::from(has_length) {
        return Err(engine.wrong("More arguments are required"));
    }
    let mut whole = |place: usize| {
        let value = engine.argument(call, place);
        let value = engine.to_number(value)?;
        Ok(choscormobile_script::numbers::to_u32(value) as usize)
    };
    let start = whole(0)?;
    let length = if has_length { whole(1)? } else { 0 };
    let most = letters(engine, id).len();
    if start > most {
        return Err(fail(engine, "IndexSizeError", "The offset is past the end"));
    }
    Ok((id, start..start.saturating_add(length).min(most)))
}
