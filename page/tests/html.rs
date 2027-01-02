mod outline;

use choscormobile_page::dom::{Content, Document, Element, Quirks, Space};
use choscormobile_page::html::{Parser, Progress, parse, parse_fragment};
use outline::{outline, parse_by_letter};

fn body_of(text: &str) -> String {
    let found = outline(&parse(text, true), Document::ROOT);
    let body = found.split_once("|   <body>\n").map(|(_, body)| body);
    body.unwrap_or_default()
        .lines()
        .map(|line| line.strip_prefix("|     ").unwrap_or(line))
        .collect::<Vec<_>>()
        .join("\n")
}

fn fragment_of(name: &str, text: &str) -> String {
    let mut document = Document::new();
    let name = document.name(name);
    let context = document.create(Content::Element(Element {
        space: Space::Html,
        name,
        attributes: Vec::new(),
        contents: None,
        shadow: None,
    }));
    let (document, fragment) = parse_fragment(document, context, text, (true, false));
    outline(&document, fragment)
}

#[test]
fn missing_parts_are_filled_in() {
    let found = outline(&parse("<p>Xin chào<p>bạn", true), Document::ROOT);
    let wanted = "| <html>\n|   <head>\n|   <body>\n|     <p>\n|       \"Xin chào\"\n|     <p>\n|       \"bạn\"\n";
    assert_eq!(found, wanted);
}

#[test]
fn badly_nested_pages_become_the_tree_that_browsers_agree_on() {
    for (text, wanted) in [
        (
            "<b>1<p>2</b>3</p>",
            "<b>\n  \"1\"\n<p>\n  <b>\n    \"2\"\n  \"3\"",
        ),
        (
            "<table>1<tr><td>2",
            "\"1\"\n<table>\n  <tbody>\n    <tr>\n      <td>\n        \"2\"",
        ),
        (
            "<ul><li>1<li>2",
            "<ul>\n  <li>\n    \"1\"\n  <li>\n    \"2\"",
        ),
        ("<h1>1<h2>2", "<h1>\n  \"1\"\n<h2>\n  \"2\""),
        (
            "<select><option>1<option>2",
            "<select>\n  <option>\n    \"1\"\n  <option>\n    \"2\"",
        ),
        (
            "<svg><foreignobject><p>1",
            "<svg svg>\n  <svg foreignObject>\n    <p>\n      \"1\"",
        ),
        (
            "<a href=1>x<a href=2>y",
            "<a>\n  href=\"1\"\n  \"x\"\n<a>\n  href=\"2\"\n  \"y\"",
        ),
    ] {
        assert_eq!(body_of(text), wanted, "{text}");
    }
}

#[test]
fn letters_written_as_names_or_numbers_are_read() {
    for (text, wanted) in [
        ("&amp;&lt;&notit;&notin;", "\"&<¬it;∉\""),
        (
            "&#x1EBF;&#7871&#0;&#x80;&#x110000;",
            "\"ếế\u{FFFD}€\u{FFFD}\"",
        ),
        ("x&NewLine;.&unknown;&", "\"x\n.&unknown;&\""),
        ("<a b='&copy=1&copy;&copy'>", "<a>\n  b=\"&copy=1©©\""),
    ] {
        assert_eq!(body_of(text), wanted, "{text}");
    }
}

#[test]
fn scripts_end_only_at_their_own_end() {
    for (text, wanted) in [
        (
            "<div><script>a<b</script>c",
            "<div>\n  <script>\n    \"a<b\"\n  \"c\"",
        ),
        (
            "<div><script><!--<script></script>--></script>c",
            "<div>\n  <script>\n    \"<!--<script></script>-->\"\n  \"c\"",
        ),
    ] {
        assert_eq!(body_of(text), wanted, "{text}");
    }
}

#[test]
fn old_pages_are_noticed() {
    let public = "<!DOCTYPE html PUBLIC \"-//W3C//DTD XHTML 1.0 Transitional//EN\" \"x\">";
    for (text, wanted) in [
        ("<!doctype html>", Quirks::None),
        (public, Quirks::Limited),
        ("<p>", Quirks::Full),
    ] {
        assert_eq!(parse(text, true).quirks, wanted, "{text}");
    }
}

#[test]
fn a_part_of_a_page_is_read_as_if_inside_its_element() {
    assert_eq!(fragment_of("tr", "<td>1"), "| <td>\n|   \"1\"\n");
    assert_eq!(fragment_of("div", "<td>1"), "| \"1\"\n");
    assert_eq!(fragment_of("textarea", "<b>"), "| \"<b>\"\n");
}

#[test]
fn a_script_can_write_into_the_page_where_it_stands() {
    let mut parser = Parser::new(true);
    parser.feed("<p>1<script>x</script>4");
    parser.complete();
    assert!(matches!(parser.advance(), Progress::Script(_)));
    parser.write("2<b>");
    assert_eq!(parser.advance(), Progress::NeedsMore);
    parser.write("3</b>");
    assert_eq!(parser.advance(), Progress::NeedsMore);
    parser.finish_writing();
    assert_eq!(parser.advance(), Progress::Finished);
    let found = outline(&parser.document, Document::ROOT);
    assert!(
        found.ends_with("\"2\"\n|       <b>\n|         \"3\"\n|       \"4\"\n"),
        "{found}"
    );
}

#[test]
fn nesting_has_an_end() {
    let text = "<div>".repeat(100_000);
    let document = parse(&text, true);
    let depth = |node| core::iter::successors(Some(node), |node| document.parent(*node)).count();
    let deepest = document.descendants(Document::ROOT).map(depth).max();
    assert!(deepest.is_some_and(|deepest| deepest <= 513), "{deepest:?}");
}

#[test]
fn random_pages_end_and_do_not_depend_on_how_they_arrive() {
    const PIECES: [&str; 48] = [
        "<",
        ">",
        "/",
        "!",
        "-",
        "--",
        "<!--",
        "-->",
        "&",
        "&am",
        "p;",
        "&#",
        "x41",
        ";",
        "'",
        "\"",
        "=",
        " ",
        "\n",
        "\r",
        "\0",
        "a",
        "<a ",
        "</a>",
        "<p>",
        "</p>",
        "<table>",
        "</table>",
        "<tr>",
        "<td>",
        "<b>",
        "</b>",
        "<svg>",
        "</svg>",
        "<math>",
        "<mi>",
        "<script>",
        "</script>",
        "<template>",
        "</template>",
        "<select>",
        "<option>",
        "<![CDATA[",
        "]]>",
        "<!doctype ",
        "<title>",
        "</title>",
        "ế",
    ];
    let mut state = 7_u32;
    let mut pick = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        PIECES[(state >> 16) as usize % PIECES.len()]
    };
    for _ in 0..3000 {
        let text: String = (0..40).map(|_| pick()).collect();
        let whole = outline(&parse(&text, true), Document::ROOT);
        let slow = outline(&parse_by_letter(&text, true), Document::ROOT);
        assert_eq!(whole, slow, "{text:?}");
    }
}
