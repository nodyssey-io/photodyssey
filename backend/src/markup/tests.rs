use proptest::prelude::*;

use super::*;
use crate::domain::{Segment, ref_name, ref_type_name};

fn segment(ref_type: &str, name: &str) -> Segment {
    Segment {
        ref_type: ref_type.to_owned(),
        name: name.to_owned(),
    }
}

type Pairs = Vec<(String, String)>;

fn paths(raw: &str) -> Vec<(Form, Option<Pairs>)> {
    parse(raw)
        .references
        .into_iter()
        .map(|reference| {
            let segments = reference.segments.map(|segments| {
                segments
                    .into_iter()
                    .map(|segment| (segment.ref_type, segment.name))
                    .collect()
            });
            (reference.form, segments)
        })
        .collect()
}

fn one(ref_type: &str, name: &str) -> Pairs {
    vec![(ref_type.to_owned(), name.to_owned())]
}

/// Every reference is a link to a ref named by its own path.
fn content(raw: &str) -> Vec<ContentNode<String>> {
    let document = parse(raw);
    render(raw, &document, |index| {
        match &document.references[index].segments {
            Some(segments) => Shown::Ref(write_path(segments)),
            None => Shown::Literal,
        }
    })
}

fn text(text: &str) -> ContentNode<String> {
    ContentNode::Text(text.to_owned())
}

#[test]
fn the_forms_of_the_syntax_are_read() {
    assert_eq!(
        paths("[[City/Paris]] [[Person/Alice|my sister]] #City/Paris, #[[Album/Japan 2026]]."),
        [
            (Form::Link, Some(one("City", "Paris"))),
            (Form::Link, Some(one("Person", "Alice"))),
            (Form::Tag, Some(one("City", "Paris"))),
            (Form::Tag, Some(one("Album", "Japan 2026"))),
        ]
    );
    assert_eq!(
        paths("#Lens/EF\\/24-70\\|x (#Person/Zoé).\n**#Person/Bob?!**"),
        [
            (Form::Tag, Some(one("Lens", "EF/24-70|x"))),
            (Form::Tag, Some(one("Person", "Zoé"))),
            (Form::Tag, Some(one("Person", "Bob"))),
        ]
    );
    assert_eq!(
        paths("[[Person]] [[Person/]] #a/b/c #[[sunset]]"),
        [
            (Form::Link, None),
            (Form::Link, None),
            (Form::Tag, None),
            (Form::Tag, None),
        ]
    );
}

#[test]
fn some_places_hold_no_ref() {
    for raw in [
        "`[[City/Paris]]` and ``#City/Paris``",
        "http://example.org/#City/Paris",
        "[see [[City/Paris]]](https://example.org/a)",
        "<https://example.org/[[City/Paris]]>",
        "#sunset C#/x a#b/c \\[[City/Paris]] \\#City/Paris [[unclosed",
    ] {
        assert_eq!(paths(raw), [], "{raw}");
    }
}

#[test]
fn light_markdown_becomes_a_tree() {
    assert_eq!(
        content("A *b* **c _d_** ***e***\nf <b>g</b>\n\n# h\n\n- i\n- [j](https://x.org)\n1. k"),
        [
            ContentNode::Paragraph(vec![
                text("A "),
                ContentNode::Emphasis(vec![text("b")]),
                text(" "),
                ContentNode::Strong(vec![text("c "), ContentNode::Emphasis(vec![text("d")])]),
                text(" "),
                ContentNode::Strong(vec![ContentNode::Emphasis(vec![text("e")])]),
                ContentNode::LineBreak,
                text("f <b>g</b>"),
            ]),
            ContentNode::Paragraph(vec![text("# h")]),
            ContentNode::List {
                ordered: false,
                items: vec![
                    vec![text("i")],
                    vec![ContentNode::WebLink {
                        address: "https://x.org".to_owned(),
                        children: vec![text("j")],
                    }],
                ],
            },
            ContentNode::List {
                ordered: true,
                items: vec![vec![text("k")]],
            },
        ]
    );
    assert_eq!(
        content("[x](javascript:alert(1)) 2 * 3 a_b_c"),
        [ContentNode::Paragraph(vec![text(
            "[x](javascript:alert(1)) 2 * 3 a_b_c"
        )])]
    );
}

#[test]
fn tags_leave_no_trace_in_the_content() {
    assert_eq!(
        content("A #Person/Bob day\n#City/Paris\n\n#City/Oslo"),
        [ContentNode::Paragraph(vec![text("A day")])]
    );
    assert_eq!(
        content("[[Person/Al|x\\]y]]"),
        [ContentNode::Paragraph(vec![ContentNode::RefLink {
            ref_node: "Person/Al".to_owned(),
            label: Some("x]y".to_owned()),
        }])]
    );
}

#[test]
fn rewriting_keeps_every_other_byte() {
    let raw = "é  [[ville/paris|la *ville*]] !\r\n\t#[[City/Old]]x";
    let document = parse(raw);
    let new = [segment("City", "New York")];
    let edits: Vec<_> = document
        .references
        .iter()
        .map(|reference| match reference.form {
            Form::Link => (reference.path.clone(), write_path(&new)),
            Form::Tag => (
                reference.span.clone(),
                tag_text(
                    &new,
                    &raw[..reference.span.start],
                    &raw[reference.span.end..],
                ),
            ),
        })
        .collect();
    assert_eq!(
        rewrite(raw, &edits),
        "é  [[City/New York|la *ville*]] !\r\n\t#[[City/New York]]x"
    );
}

#[test]
fn offsets_are_in_utf16_units() {
    assert_eq!(utf16_offset("é𝄞[[", "é𝄞".len()), 3);
}

fn any_name() -> impl Strategy<Value = String> {
    "\\PC{1,24}".prop_filter_map("a ref name", |name| ref_name(&name))
}

fn any_segments() -> impl Strategy<Value = Vec<Segment>> {
    let pair = (
        "[A-Za-zé ]{1,10}".prop_filter_map("a type name", |name| ref_type_name(&name)),
        any_name(),
    )
        .prop_map(|(ref_type, name)| Segment { ref_type, name });
    proptest::collection::vec(pair, 1..3)
}

proptest! {
    #[test]
    fn a_written_link_reads_back(segments in any_segments()) {
        let raw = format!("a {} b", link_text(&segments));
        let references = parse(&raw).references;
        prop_assert_eq!(references.len(), 1, "{}", raw);
        prop_assert_eq!(references[0].segments.as_ref(), Some(&segments), "{}", raw);
    }

    #[test]
    fn a_written_tag_reads_back(
        segments in any_segments(),
        before in "( |\\(|a|)",
        after in "( |\\.|\\. x|x|,|\\)|)",
    ) {
        let tag = tag_text(&segments, &before, &after);
        let raw = format!("{before}{tag}{after}");
        let references = parse(&raw).references;
        prop_assert_eq!(references.len(), 1, "{}", raw);
        prop_assert_eq!(references[0].segments.as_ref(), Some(&segments), "{}", raw);
        prop_assert_eq!(&raw[references[0].span.clone()], tag.as_str());
    }

    #[test]
    fn any_text_can_be_read(raw in "(\\PC|\\n|\\[\\[|\\]\\]|#|/|\\\\|\\*|_|`|\\||- |\\]\\(|http://){0,60}") {
        let document = parse(&raw);
        let mut end = 0;
        for reference in &document.references {
            prop_assert!(reference.span.start >= end);
            end = reference.span.end;
            let _ = utf16_offset(&raw, end);
        }
        let _ = render(&raw, &document, |_| Shown::<()>::Literal);
    }
}
