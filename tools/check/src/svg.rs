use crate::comments::{COMMENT, Found};

const SHAPES: [&str; 16] = [
    "svg",
    "g",
    "path",
    "rect",
    "circle",
    "ellipse",
    "line",
    "polyline",
    "polygon",
    "defs",
    "linearGradient",
    "radialGradient",
    "stop",
    "clipPath",
    "mask",
    "title",
];
const ORIGIN_LABEL_NAMESPACE: &str = " xmlns:c2pa=\"http://c2pa.org/manifest\"";
const ORIGIN_LABEL_START: &str = "<metadata><c2pa:manifest>";
const ORIGIN_LABEL_END: &str = "</c2pa:manifest></metadata>";
const NAMESPACE: &str = "xmlns=\"http://www.w3.org/2000/svg\"";

pub fn problems(text: &str) -> Vec<Found> {
    let mut found = Vec::new();
    let drawing = without_origin_label(text).replacen(NAMESPACE, "", 1);
    for (index, line) in drawing.lines().enumerate() {
        let mut report = |kind| {
            found.push(Found {
                line: index + 1,
                kind,
            });
        };
        if line.contains("<!--") {
            report(COMMENT);
        }
        if line.split('<').skip(1).any(|tag| !opens_shape(tag)) {
            report("picture element that is not a plain shape");
        }
        let lower = line.to_ascii_lowercase();
        if lower
            .split(|character: char| !character.is_ascii_alphanumeric())
            .any(|word| word.starts_with("on") && word.len() > 3)
        {
            report("script in a picture");
        }
        if lower.contains("//")
            || lower.contains("data:")
            || lower.contains("javascript:")
            || points_outside(&lower, "url(")
            || points_outside(&lower, "href")
        {
            report("link out of a picture");
        }
        if line.contains(['&', '\\']) {
            report("escaped text in a picture");
        }
    }
    found
}

fn without_origin_label(text: &str) -> String {
    text.split_once(ORIGIN_LABEL_START)
        .and_then(|(before, rest)| {
            let (label, after) = rest.split_once(ORIGIN_LABEL_END)?;
            is_base64(label)
                .then(|| format!("{before}{after}").replacen(ORIGIN_LABEL_NAMESPACE, "", 1))
        })
        .unwrap_or_else(|| text.to_owned())
}

fn is_base64(text: &str) -> bool {
    let digits = text.trim_end_matches('=');
    !digits.is_empty()
        && text.len().is_multiple_of(4)
        && text.len() - digits.len() <= 2
        && digits
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/'))
}

fn opens_shape(tag: &str) -> bool {
    let name = tag
        .trim_start_matches('/')
        .split(|character: char| !character.is_ascii_alphanumeric())
        .next()
        .unwrap_or_default();
    tag.starts_with("!--") || SHAPES.contains(&name)
}

fn points_outside(line: &str, reference: &str) -> bool {
    line.split(reference).skip(1).any(|target| {
        !target
            .trim_start_matches([' ', '=', '"', '\''])
            .starts_with('#')
    })
}

#[cfg(test)]
mod tests {
    use super::problems;

    const ICON: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 9 9\">\n<defs><linearGradient id=\"a\"><stop offset=\"0\" stop-color=\"#fff\"/></linearGradient></defs>\n<path fill=\"url(#a)\" d=\"M0 0h9v9z\"/>\n</svg>\n";

    #[test]
    fn accepts_plain_shapes() {
        assert_eq!(problems(ICON), []);
    }

    const LABEL: &str = "<metadata><c2pa:manifest>AA//AAA=</c2pa:manifest></metadata></svg>";

    fn labelled(label: &str) -> String {
        ICON.replacen(
            " viewBox",
            " xmlns:c2pa=\"http://c2pa.org/manifest\" viewBox",
            1,
        )
        .replace("</svg>", label)
    }

    #[test]
    fn accepts_one_origin_label() {
        assert_eq!(problems(&labelled(LABEL)), []);
    }

    #[test]
    fn rejects_any_other_metadata() {
        for (from, to) in [
            ("AA//AAA=", ""),
            ("AA//AAA=", "a note"),
            ("AA//AAA=", "AA//AAA"),
            ("AA//AAA=", "<script/>"),
            ("<metadata>", "<metadata>note"),
            ("<metadata>", "<metadata id=\"a\">"),
            ("</svg>", "<metadata/></svg>"),
            ("</svg>", LABEL),
            (LABEL, "</svg>"),
        ] {
            assert_ne!(problems(&labelled(&LABEL.replace(from, to))), [], "{to}");
        }
        for (from, to) in [
            ("c2pa.org/manifest", "c2pa.org/other"),
            ("xmlns:c2pa", "xmlns:other"),
        ] {
            assert_ne!(problems(&labelled(LABEL).replace(from, to)), [], "{to}");
        }
    }

    #[test]
    fn rejects_everything_else() {
        for planted in [
            "<!-- note -->",
            "<script>a()</script>",
            "<SCRIPT/>",
            "<style>a{}</style>",
            "<image width=\"1\"/>",
            "<foreignObject/>",
            "<use href=\"#a\"/>",
            "<?xml version=\"1.0\"?>",
            "<!DOCTYPE svg>",
            "<g onload=\"a()\"/>",
            "<g\nonclick = \"a()\"/>",
            "<g fill=\"url(https://a.b/c)\"/>",
            "<g fill=\"url('a.svg#b')\"/>",
            "<g style=\"mask:url(data:image/png;base64,a)\"/>",
            "<linearGradient xlink:href=\"b.svg#a\"/>",
            "<linearGradient href\n=\"b.svg\"/>",
            "<g style=\"fill:u\\72l(a)\"/>",
            "<g fill=\"&#117;rl(a)\"/>",
        ] {
            let icon = ICON.replace("</svg>", &format!("{planted}\n</svg>"));
            assert_ne!(problems(&icon), [], "{planted}");
        }
    }
}
