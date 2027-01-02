use std::fmt::Write as _;

use choscormobile_page::dom::{
    Attribute, AttributeSpace, Content, Document, Element, NodeId, Space,
};
use choscormobile_page::html::{Parser, Progress};

pub fn outline(document: &Document, node: NodeId) -> String {
    let mut found = String::new();
    describe(document, node, 0, &mut found);
    found
}

pub fn parse_by_letter(data: &str, has_scripts: bool) -> Document {
    let mut parser = Parser::new(has_scripts);
    for letter in data.chars() {
        parser.feed(letter.encode_utf8(&mut [0; 4]));
        while let Progress::Script(_) = parser.advance() {}
    }
    parser.complete();
    while parser.advance() != Progress::Finished {}
    parser.document
}

const fn prefix(space: Space) -> &'static str {
    match space {
        Space::Html => "",
        Space::Svg => "svg ",
        Space::MathMl => "math ",
    }
}

fn describe(document: &Document, node: NodeId, depth: usize, into: &mut String) {
    for child in document.children(node) {
        let indent = "  ".repeat(depth);
        let _ = write!(into, "| {indent}");
        let _ = match &document.node(child).content {
            Content::Doctype {
                name,
                public,
                system,
            } if public.is_empty() && system.is_empty() => writeln!(into, "<!DOCTYPE {name}>"),
            Content::Doctype {
                name,
                public,
                system,
            } => writeln!(into, "<!DOCTYPE {name} \"{public}\" \"{system}\">"),
            Content::Text(text) => writeln!(into, "\"{text}\""),
            Content::Comment(text) => writeln!(into, "<!-- {text} -->"),
            Content::Instruction { target, data } => writeln!(into, "<?{target} {data}?>"),
            Content::Element(element) => {
                let _ = writeln!(into, "<{}{}>", prefix(element.space), element.name);
                describe_attributes(element, &indent, into);
                if let Some(contents) = element.contents {
                    let _ = writeln!(into, "| {indent}  content");
                    describe(document, contents, depth + 2, into);
                }
                Ok(())
            }
            Content::Document | Content::Fragment => Ok(()),
        };
        describe(document, child, depth + 1, into);
    }
}

fn describe_attributes(element: &Element, indent: &str, into: &mut String) {
    let describe = |attribute: &Attribute| {
        let space = match attribute.space {
            AttributeSpace::None => "",
            AttributeSpace::XLink => "xlink ",
            AttributeSpace::Xml => "xml ",
            AttributeSpace::XmlNs => "xmlns ",
        };
        format!("{space}{}=\"{}\"", attribute.name, attribute.value)
    };
    let mut lines: Vec<String> = element.attributes.iter().map(describe).collect();
    lines.sort_by(|one, two| one.encode_utf16().cmp(two.encode_utf16()));
    for line in lines {
        let _ = writeln!(into, "| {indent}  {line}");
    }
}
